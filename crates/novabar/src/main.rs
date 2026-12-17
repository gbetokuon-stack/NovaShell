#![windows_subsystem = "windows"]
//! NovaBar — a modern taskbar / floating island dock with live window list, pinned apps, CPU/RAM pill and clock.

use eframe::egui;
use novashell_common::{
    AppConfig, DockPosition, Palette, apply_novashell_style, configure_fonts,
    config::tr,
    icons::glyph,
    native_icon::{self, IconCache},
    theme::format_bytes,
    win32::{self, WindowInfo},
};
use std::sync::{
    OnceLock,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};
use sysinfo::System;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_CREATE, EVENT_OBJECT_DESTROY, EVENT_OBJECT_NAMECHANGE, EVENT_SYSTEM_FOREGROUND,
    GetMessageW, MSG, SPI_GETWORKAREA, SPI_SETWORKAREA, SPIF_SENDCHANGE, SystemParametersInfoW,
    WINEVENT_OUTOFCONTEXT,
};

static WIN_DIRTY: AtomicBool = AtomicBool::new(true);
static BAR_CTX: OnceLock<egui::Context> = OnceLock::new();

unsafe extern "system" fn win_event_cb(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: windows_sys::Win32::Foundation::HWND,
    id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    // OBJID_WINDOW = 0
    if id_object == 0 {
        WIN_DIRTY.store(true, Ordering::Relaxed);
        if let Some(ctx) = BAR_CTX.get() {
            ctx.request_repaint();
        }
    }
}

fn spawn_win_event_hook(ctx: egui::Context) {
    let _ = BAR_CTX.set(ctx);
    std::thread::spawn(|| unsafe {
        for (min, max) in [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_OBJECT_CREATE, EVENT_OBJECT_DESTROY),
            (EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE),
        ] {
            SetWinEventHook(min, max, std::ptr::null_mut(), Some(win_event_cb), 0, 0, WINEVENT_OUTOFCONTEXT);
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {}
    });
}

const ISLAND_GAP: f32 = 10.0;

struct WorkAreaGuard(Option<RECT>);
impl Drop for WorkAreaGuard {
    fn drop(&mut self) {
        if let Some(mut r) = self.0.take() {
            unsafe { SystemParametersInfoW(SPI_SETWORKAREA, 0, &mut r as *mut _ as *mut _, SPIF_SENDCHANGE) };
        }
    }
}

fn reserve_work_area(pos: DockPosition, height: f32, hid_taskbar: bool) -> WorkAreaGuard {
    if pos == DockPosition::Island && !hid_taskbar {
        return WorkAreaGuard(None);
    }
    unsafe {
        let mut orig: RECT = std::mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut orig as *mut _ as *mut _, 0);
        let (sw, sh) = win32::screen_size();
        let mut r = RECT { left: 0, top: 0, right: sw as i32, bottom: sh as i32 };
        match pos {
            DockPosition::Top => r.top = height as i32,
            DockPosition::Bottom => r.bottom = sh as i32 - height as i32,
            DockPosition::Island => r.bottom = sh as i32 - (height + ISLAND_GAP) as i32,
        }
        SystemParametersInfoW(SPI_SETWORKAREA, 0, &mut r as *mut _ as *mut _, SPIF_SENDCHANGE);
        WorkAreaGuard(Some(orig))
    }
}

struct NovaBar {
    cfg: AppConfig,
    pal: Palette,
    windows: Vec<WindowInfo>,
    last_enum: Instant,
    sys: System,
    cpu: f32,
    ram: f32,
    last_sys: Instant,
    last_watchdog: Instant,
    icons: IconCache,
    last_size: egui::Vec2,
    _taskbar: win32::TaskbarGuard,
    _work: WorkAreaGuard,
    show_power_menu: bool,
}

impl NovaBar {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let cfg = AppConfig::load();
        let pal = Palette::from_config(&cfg);
        configure_fonts(&cc.egui_ctx);
        apply_novashell_style(&cc.egui_ctx, &pal);
        if let Some(h) = win32::extract_hwnd_from_cc(cc) {
            win32::apply_dwm_backdrop(h, !pal.is_light, false);
        }
        if cfg.hide_windows_taskbar {
            win32::hide_windows_taskbar(true);
        }
        let work = reserve_work_area(cfg.dock_position, cfg.dock_height, cfg.hide_windows_taskbar);
        spawn_win_event_hook(cc.egui_ctx.clone());
        let mut sys = System::new();
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        Self {
            _taskbar: win32::TaskbarGuard { hid_taskbar: cfg.hide_windows_taskbar },
            _work: work,
            cfg,
            pal,
            windows: win32::enum_taskbar_windows(),
            last_enum: Instant::now(),
            sys,
            cpu: 0.0,
            ram: 0.0,
            last_sys: Instant::now() - Duration::from_secs(5),
            last_watchdog: Instant::now(),
            icons: IconCache::default(),
            last_size: egui::Vec2::ZERO,
            show_power_menu: false,
        }
    }

    fn geometry(&self, item_count: usize) -> (egui::Pos2, egui::Vec2) {
        let (sw, sh) = win32::screen_size();
        let h = self.cfg.dock_height;
        match self.cfg.dock_position {
            DockPosition::Bottom => (egui::pos2(0.0, sh - h), egui::vec2(sw, h)),
            DockPosition::Top => (egui::pos2(0.0, 0.0), egui::vec2(sw, h)),
            DockPosition::Island => {
                let w = (item_count as f32 * (h - 6.0) + 380.0).clamp(480.0, sw - 40.0);
                let bottom_margin = if self.cfg.hide_windows_taskbar { ISLAND_GAP } else { ISLAND_GAP + 40.0 };
                (egui::pos2((sw - w) / 2.0, sh - h - bottom_margin), egui::vec2(w, h))
            }
        }
    }

    fn app_button(&self, ui: &mut egui::Ui, tex: Option<egui::TextureHandle>, glyph_fallback: &str, active: bool, running: bool, tip: &str) -> egui::Response {
        let p = &self.pal;
        let s = self.cfg.dock_height - 10.0;
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(s, s), egui::Sense::click());
        let t = ui.ctx().animate_bool(resp.id, resp.hovered());
        let painter = ui.painter();
        let bg = if active { p.accent_soft } else { p.bg_card_hover.gamma_multiply(t) };
        painter.rect_filled(rect, p.radius_md, bg);
        let icon_size = s * 0.58 * (1.0 + 0.12 * t);
        let icon_rect = egui::Rect::from_center_size(rect.center() - egui::vec2(0.0, 2.0 * t), egui::vec2(icon_size, icon_size));
        match tex {
            Some(tex) => {
                painter.image(tex.id(), icon_rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
            }
            None => {
                painter.text(icon_rect.center(), egui::Align2::CENTER_CENTER, glyph_fallback, egui::FontId::proportional(icon_size * 0.85), p.text_primary);
            }
        }
        if running {
            let w = if active { s * 0.36 } else { 6.0 };
            let ind = egui::Rect::from_center_size(egui::pos2(rect.center().x, rect.bottom() - 2.0), egui::vec2(w, 3.0));
            painter.rect_filled(ind, 2.0, if active { p.accent } else { p.text_muted });
        }
        resp.on_hover_text(tip)
    }
}

impl eframe::App for NovaBar {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(c) = self.cfg.poll_reload() {
            self.pal = Palette::from_config(&c);
            apply_novashell_style(ctx, &self.pal);
            if c.hide_windows_taskbar != self.cfg.hide_windows_taskbar {
                win32::hide_windows_taskbar(c.hide_windows_taskbar);
                self._taskbar.hid_taskbar = c.hide_windows_taskbar;
            }
            if c.dock_position != self.cfg.dock_position || c.dock_height != self.cfg.dock_height || c.hide_windows_taskbar != self.cfg.hide_windows_taskbar {
                self._work = WorkAreaGuard(None);
                self._work = reserve_work_area(c.dock_position, c.dock_height, c.hide_windows_taskbar);
            }
            self.cfg = c;
            self.last_size = egui::Vec2::ZERO;
        }
        if WIN_DIRTY.swap(false, Ordering::Relaxed) || self.last_enum.elapsed() > Duration::from_secs(5) {
            self.windows = win32::enum_taskbar_windows();
            self.last_enum = Instant::now();
        }
        if self.last_sys.elapsed() > Duration::from_secs(2) {
            self.sys.refresh_cpu_usage();
            self.sys.refresh_memory();
            self.cpu = self.sys.global_cpu_usage();
            let total = self.sys.total_memory().max(1) as f32;
            self.ram = self.sys.used_memory() as f32 / total * 100.0;
            self.last_sys = Instant::now();
            if self.cfg.auto_follow_windows_theme {
                let np = Palette::from_config(&self.cfg);
                if np.is_light != self.pal.is_light {
                    self.pal = np;
                    apply_novashell_style(ctx, &self.pal);
                }
            }
        }
        if self.cfg.auto_keep_launcher_alive && self.last_watchdog.elapsed() > Duration::from_secs(6) {
            self.last_watchdog = Instant::now();
            if !win32::is_process_running("novalaunch.exe") {
                let _ = win32::open_sib_exe("novalaunch.exe", Some("--background"));
            }
        }
        ctx.request_repaint_after(Duration::from_secs(1));

        // Pinned apps that are not running + running windows
        let pinned: Vec<_> = self.cfg.pinned_apps.clone();
        let item_count = pinned.len() + self.windows.len();
        let (pos, size) = self.geometry(item_count);
        if size != self.last_size {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
            self.last_size = size;
        }

        let p = self.pal;
        let island = self.cfg.dock_position == DockPosition::Island;
        let frame = egui::Frame::NONE
            .fill(p.bg_window)
            .stroke(egui::Stroke::new(1.0_f32, p.border_strong))
            .corner_radius(if island { 12 } else { 0 })
            .inner_margin(egui::Margin::symmetric(10, 4));

        let lang = self.cfg.lang;
        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                // Start / launcher
                if self.app_button(ui, None, glyph::APPS, false, false, "NovaLaunch (Alt+Space)").clicked() {
                    let _ = win32::open_sib_exe("novalaunch.exe", None);
                }
                ui.add(egui::Separator::default().vertical().spacing(8.0));

                // Pinned
                for app in &pinned {
                    let running = self.windows.iter().find(|w| w.exe_name.eq_ignore_ascii_case(&app.path));
                    let tex = self.icons.get(ctx, &format!("pin:{}", app.path), || native_icon::file_icon(&app.path, false));
                    let r = self.app_button(ui, tex, &app.icon_glyph, running.is_some_and(|w| w.active), running.is_some(), &app.name);
                    if r.clicked() {
                        match running {
                            Some(w) => win32::focus_or_toggle_window(w.hwnd, w.active),
                            None => {
                                let _ = win32::open_sib_exe(&app.path, None);
                            }
                        }
                    }
                }
                ui.add(egui::Separator::default().vertical().spacing(8.0));

                // Running windows (not pinned)
                let windows = self.windows.clone();
                for w in windows.iter().filter(|w| !pinned.iter().any(|a| a.path.eq_ignore_ascii_case(&w.exe_name))) {
                    let tex = self.icons.get(ctx, &format!("win:{}:{}", w.exe_name, w.hwnd), || native_icon::window_icon(w.hwnd));
                    let r = self.app_button(ui, tex, glyph::APPS, w.active, true, &w.title);
                    if r.clicked() {
                        win32::focus_or_toggle_window(w.hwnd, w.active);
                    }
                    if r.middle_clicked() {
                        win32::close_window(w.hwnd);
                    }
                    r.context_menu(|ui| {
                        ui.label(egui::RichText::new(&w.title).strong());
                        ui.separator();
                        if ui.button(format!("{}  {}", glyph::CLOSE, tr(lang, "Đóng cửa sổ", "Close window"))).clicked() {
                            win32::close_window(w.hwnd);
                            ui.close_menu();
                        }
                        if ui.button(format!("{}  {}", glyph::MINIMIZE, tr(lang, "Thu nhỏ / khôi phục", "Minimize / restore"))).clicked() {
                            win32::focus_or_toggle_window(w.hwnd, true);
                            ui.close_menu();
                        }
                    });
                }

                // Right side: stats, clock, settings, power
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let power = ui.add(egui::Button::new(egui::RichText::new(glyph::POWER).size(15.0)).frame(false));
                    if power.clicked() {
                        self.show_power_menu = !self.show_power_menu;
                    }
                    if ui.add(egui::Button::new(egui::RichText::new(glyph::SETTINGS).size(15.0)).frame(false)).on_hover_text("NovaHub").clicked() {
                        let _ = win32::open_sib_exe("novahub.exe", None);
                    }
                    let now = local_time();
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(egui::RichText::new(format!("{:02}:{:02}", now.0, now.1)).monospace().size(13.0).strong().color(p.text_primary));
                        ui.label(egui::RichText::new(format!("{:02}/{:02}", now.2, now.3)).monospace().size(10.0).color(p.text_muted));
                    });
                    if self.cfg.show_cpu_ram_pill {
                        let stats = egui::Frame::NONE
                            .fill(p.bg_card)
                            .stroke(egui::Stroke::new(1.0_f32, p.border))
                            .corner_radius(p.radius_sm as u8)
                            .inner_margin(egui::Margin::symmetric(8, 4))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    ui.label(egui::RichText::new(format!("CPU {:>2.0}%", self.cpu)).monospace().size(11.0).color(if self.cpu > 85.0 { p.danger } else { p.text_secondary }));
                                    ui.label(egui::RichText::new("·").size(11.0).color(p.text_muted));
                                    ui.label(egui::RichText::new(format!("RAM {:>2.0}%", self.ram)).monospace().size(11.0).color(if self.ram > 85.0 { p.warning } else { p.text_secondary }));
                                });
                            })
                            .response
                            .interact(egui::Sense::click());
                        if stats.on_hover_text(format!("CPU {:.0}% · RAM {:.0}% ({})", self.cpu, self.ram, format_bytes(self.sys.used_memory()))).clicked() {
                            let _ = win32::open_sib_exe("novatask.exe", None);
                        }
                    }
                    if self.show_power_menu {
                        egui::Area::new(egui::Id::new("power")).fixed_pos(power.rect.left_top() - egui::vec2(150.0, 4.0)).order(egui::Order::Foreground).show(ctx, |_ui| {});
                    }
                });
            });
        });

        if self.show_power_menu {
            // Inline power actions shown as a small popover over the bar
            let mut close = false;
            egui::Window::new("power_menu")
                .title_bar(false)
                .resizable(false)
                .anchor(egui::Align2::RIGHT_CENTER, [-60.0, 0.0])
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        if ui.button(format!("{} {}", glyph::LOCK, tr(lang, "Khóa", "Lock"))).clicked() {
                            win32::lock_workstation();
                            close = true;
                        }
                        if ui.button(format!("{} {}", glyph::REFRESH, tr(lang, "Khởi động lại", "Restart"))).clicked() {
                            let _ = win32::open_shell("shutdown.exe", Some("/r /t 3"), false);
                            close = true;
                        }
                        if ui.button(format!("{} {}", glyph::POWER, tr(lang, "Tắt máy", "Shut down"))).clicked() {
                            let _ = win32::open_shell("shutdown.exe", Some("/s /t 3"), false);
                            close = true;
                        }
                        if ui.button(glyph::CLOSE).clicked() {
                            close = true;
                        }
                    });
                });
            if close {
                self.show_power_menu = false;
            }
        }
    }
}

/// (hour, minute, day, month, year) in local time.
fn local_time() -> (u16, u16, u16, u16, u16) {
    unsafe {
        let mut st: windows_sys::Win32::Foundation::SYSTEMTIME = std::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut st);
        (st.wHour, st.wMinute, st.wDay, st.wMonth, st.wYear)
    }
}

fn main() -> eframe::Result<()> {
    if std::env::args().any(|a| a == "--restore") {
        win32::hide_windows_taskbar(false);
        return Ok(());
    }
    let cfg = AppConfig::load();
    let (sw, sh) = win32::screen_size();
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("NovaBar")
            .with_inner_size([sw, cfg.dock_height])
            .with_position([0.0, sh - cfg.dock_height])
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_always_on_top()
            .with_taskbar(false),
        ..Default::default()
    };
    eframe::run_native("NovaBar", opts, Box::new(|cc| Ok(Box::new(NovaBar::new(cc)))))
}
