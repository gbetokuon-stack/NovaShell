#![windows_subsystem = "windows"]
//! NovaLaunch — Spotlight-style launcher: apps, files, calculator, system commands, web search.
//! Stays resident; Alt+Space toggles it.

mod index;

use eframe::egui;
use index::{Entry, EntryKind, FileIndex};
use winrust_common::{
    AppConfig, Palette, apply_novashell_style, configure_fonts,
    config::tr,
    eval::{eval_expr, format_calc},
    icons::glyph,
    sys_defaults, win32,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicIsize, Ordering},
};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{
    CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_NOREPEAT, RegisterHotKey, VK_SPACE};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT, SW_HIDE, ShowWindow,
    WM_HOTKEY, WM_QUIT,
};

const WIN_W: f32 = 720.0;
const WIN_H: f32 = 480.0;
const MAX_RESULTS: usize = 9;

static HWND: AtomicIsize = AtomicIsize::new(0);

fn show_hwnd(visible: bool) {
    let h = HWND.load(Ordering::Relaxed);
    if h == 0 {
        return;
    }
    if visible {
        win32::force_foreground(h);
    } else {
        unsafe { ShowWindow(h as _, SW_HIDE); }
    }
}

#[derive(Clone)]
enum Action {
    Launch(String),
    LaunchAdmin(String, Option<&'static str>),
    OpenFolder(String),
    Copy(String),
    Web(String),
    Lock,
    Command(&'static str, Option<&'static str>),
    ToggleAutoTheme,
    ToggleFilesDefault,
    ToggleTaskbarReplace,
    RestoreDefaults,
}

#[derive(Clone)]
struct Hit {
    title: String,
    subtitle: String,
    icon: &'static str,
    badge: &'static str,
    action: Action,
    score: i32,
}

struct Launcher {
    cfg: AppConfig,
    pal: Palette,
    query: String,
    hits: Vec<Hit>,
    selected: usize,
    index: Arc<FileIndex>,
    visible: Arc<AtomicBool>,
    focus_input: bool,
    last_query: String,
}

impl Launcher {
    fn new(cc: &eframe::CreationContext<'_>, visible: Arc<AtomicBool>) -> Self {
        let cfg = AppConfig::load();
        let pal = Palette::from_config(&cfg);
        configure_fonts(&cc.egui_ctx);
        apply_novashell_style(&cc.egui_ctx, &pal);
        if let Some(h) = win32::extract_hwnd_from_cc(cc) {
            HWND.store(h, Ordering::Relaxed);
            win32::apply_dwm_backdrop(h, !pal.is_light, cfg.enable_mica_backdrop);
        }
        let index = FileIndex::start(cfg.search_exclude.clone(), cc.egui_ctx.clone());
        let mut me = Self {
            cfg,
            pal,
            query: String::new(),
            hits: Vec::new(),
            selected: 0,
            index,
            visible,
            focus_input: true,
            last_query: "\u{0}".into(),
        };
        me.refresh();
        me
    }

    fn builtin_commands(&self) -> Vec<(String, &'static str, &'static str, Action)> {
        let l = self.cfg.lang;
        vec![
            (tr(l, "Cài đặt hệ thống & Mặc định (NovaHub)", "System Settings & Defaults (NovaHub)").into(), glyph::SHIELD, "setting settings system defaults mac dinh he thong auto", Action::Command("rust-settings.exe", Some("--page defaults"))),
            (tr(l, "Cài đặt Giao diện & Theme (NovaHub)", "Appearance & Theme Settings (NovaHub)").into(), glyph::PICTURES, "settings appearance theme giao dien mau", Action::Command("rust-settings.exe", Some("--page appearance"))),
            (tr(l, "Cài đặt Thanh Dock & Auto-start (NovaHub)", "Dock & Autostart Settings (NovaHub)").into(), glyph::APPS, "settings dock bar autostart auto", Action::Command("rust-settings.exe", Some("--page dock"))),
            (tr(l, "Cài đặt Chỉ mục tìm kiếm (NovaHub)", "Search Index Settings (NovaHub)").into(), glyph::SEARCH, "settings search index loai tru", Action::Command("rust-settings.exe", Some("--page search"))),
            (tr(l, "Áp dụng toàn bộ mặc định NovaShell (UAC)", "Apply All NovaShell Defaults (UAC)").into(), glyph::SHIELD, "apply defaults auto set default mac dinh tat ca uac", Action::LaunchAdmin("plugin-launcher.exe".into(), Some("--set-defaults-admin"))),
            (tr(l, "Bật/Tắt NovaFiles mở thư mục mặc định", "Toggle NovaFiles Default Folder Handler").into(), glyph::FOLDER, "default folder explorer novafiles mac dinh thu muc", Action::ToggleFilesDefault),
            (tr(l, "Bật/Tắt NovaBar thay thế Taskbar Windows", "Toggle NovaBar Taskbar Replacement").into(), glyph::APPS, "taskbar novabar replace dock mac dinh", Action::ToggleTaskbarReplace),
            (tr(l, "Đặt NovaTask thay Task Manager (UAC)", "Set NovaTask as Task Manager (UAC)").into(), glyph::CHART, "taskmgr task manager ctrl shift esc novatask uac", Action::LaunchAdmin("plugin-launcher.exe".into(), Some("--set-taskmgr-admin"))),
            (tr(l, "Bật/Tắt Auto Theme theo Windows (Sáng/Tối)", "Toggle Auto-Follow Windows Light/Dark Theme").into(), glyph::SPARKLE, "auto theme dark light windows sang toi", Action::ToggleAutoTheme),
            (tr(l, "Khôi phục toàn bộ mặc định Windows", "Restore All Windows Defaults").into(), glyph::REFRESH, "restore rollback default windows khoi phuc", Action::RestoreDefaults),
            (tr(l, "Khóa máy", "Lock PC").into(), glyph::LOCK, "lock khoa", Action::Lock),
            (tr(l, "NovaFiles — Quản lý tệp", "NovaFiles — File manager").into(), glyph::FOLDER, "files explorer tep", Action::Command("rust-explorer.exe", None)),
            (tr(l, "NovaTask — Quản lý tiến trình", "NovaTask — Task manager").into(), glyph::CHART, "task process tien trinh", Action::Command("rtaskmgr-win32.exe", None)),
            (tr(l, "NovaClean — Dọn ổ đĩa", "NovaClean — Disk cleaner").into(), glyph::CLEAN, "clean disk don rac", Action::Command("rs-du.exe", None)),
            (tr(l, "Terminal", "Terminal").into(), glyph::TERMINAL, "terminal cmd powershell wt", Action::Command("wt.exe", None)),
            (tr(l, "Hệ thống Windows: Cài đặt (Settings)", "Windows System Settings").into(), glyph::SETTINGS, "windows system settings he thong cai dat", Action::Launch("ms-settings:".into())),
            (tr(l, "Hệ thống Windows: Màn hình (Display)", "Windows Display Settings").into(), glyph::DESKTOP, "windows display man hinh screen resolution", Action::Launch("ms-settings:display".into())),
            (tr(l, "Hệ thống Windows: Âm thanh (Sound)", "Windows Sound Settings").into(), glyph::VOLUME, "windows sound audio am thanh loa", Action::Launch("ms-settings:sound".into())),
            (tr(l, "Hệ thống Windows: Mạng & Wi-Fi", "Windows Network & Wi-Fi").into(), glyph::WIFI, "windows network wifi internet mang", Action::Launch("ms-settings:network-wifi".into())),
            (tr(l, "Hệ thống Windows: Bluetooth", "Windows Bluetooth Settings").into(), glyph::SETTINGS, "windows bluetooth thiet bi", Action::Launch("ms-settings:bluetooth".into())),
            (tr(l, "Hệ thống Windows: Ứng dụng (Apps)", "Windows Installed Apps").into(), glyph::APPS, "windows apps ung dung go cai dat", Action::Launch("ms-settings:appsfeatures".into())),
            (tr(l, "Hệ thống Windows: Lưu trữ (Storage)", "Windows Storage Settings").into(), glyph::DRIVE, "windows storage o dia luu tru", Action::Launch("ms-settings:storagesense".into())),
            (tr(l, "Hệ thống Windows: Windows Update", "Windows Update").into(), glyph::REFRESH, "windows update cap nhat", Action::Launch("ms-settings:windowsupdate".into())),
            (tr(l, "Device Manager (Trình quản lý thiết bị)", "Device Manager").into(), glyph::SETTINGS, "device manager devmgmt driver thiet bi", Action::Launch("devmgmt.msc".into())),
            (tr(l, "Disk Management (Quản lý phân vùng)", "Disk Management").into(), glyph::DRIVE, "disk management diskmgmt phan vung", Action::Launch("diskmgmt.msc".into())),
            (tr(l, "Registry Editor", "Registry Editor").into(), glyph::SHIELD, "regedit registry he thong", Action::Launch("regedit.exe".into())),
            (tr(l, "System Properties (Biến môi trường)", "System Properties & Env Vars").into(), glyph::SETTINGS, "sysdm env environment bien moi truong", Action::Launch("sysdm.cpl".into())),
            (tr(l, "Khởi động lại", "Restart").into(), glyph::POWER, "restart reboot khoi dong", Action::Command("shutdown.exe", Some("/r /t 5"))),
            (tr(l, "Tắt máy", "Shut down").into(), glyph::POWER, "shutdown tat may", Action::Command("shutdown.exe", Some("/s /t 5"))),
        ]
    }

    fn refresh(&mut self) {
        if self.query == self.last_query {
            return;
        }
        self.last_query = self.query.clone();
        self.selected = 0;
        let q = self.query.trim().to_lowercase();
        let l = self.cfg.lang;
        let mut hits: Vec<Hit> = Vec::new();

        if let Some(v) = eval_expr(&q) {
            let s = format_calc(v);
            hits.push(Hit {
                title: format!("= {s}"),
                subtitle: tr(l, "Enter để sao chép kết quả", "Enter copies the result").into(),
                icon: glyph::CALCULATOR,
                badge: "CALC",
                action: Action::Copy(s),
                score: 10_000,
            });
        }

        for (title, icon, keys, action) in self.builtin_commands() {
            let hay = format!("{} {}", title.to_lowercase(), keys);
            if let Some(sc) = fuzzy_score(&hay, &q) {
                hits.push(Hit { title, subtitle: tr(l, "Lệnh hệ thống", "System command").into(), icon, badge: "CMD", action, score: sc + 300 });
            }
        }

        if !q.is_empty() {
            for e in self.index.search(&q, 60) {
                let (icon, badge, bonus, action) = match e.kind {
                    EntryKind::App => (glyph::APPS, "APP", 600, Action::Launch(e.path.clone())),
                    EntryKind::Folder => (glyph::FOLDER, "DIR", 0, Action::OpenFolder(e.path.clone())),
                    EntryKind::File => (glyph::FILE, "FILE", 0, Action::Launch(e.path.clone())),
                };
                let score = fuzzy_score(&e.name.to_lowercase(), &q).unwrap_or(0) + bonus;
                hits.push(Hit { title: e.name.clone(), subtitle: e.path.clone(), icon, badge, action, score });
            }
            hits.push(Hit {
                title: format!("{} \"{}\"", tr(l, "Tìm trên web:", "Search the web:"), self.query.trim()),
                subtitle: "google.com".into(),
                icon: glyph::SEARCH,
                badge: "WEB",
                action: Action::Web(self.query.trim().to_string()),
                score: -1000,
            });
        }

        hits.sort_by_key(|a| std::cmp::Reverse(a.score));
        hits.truncate(MAX_RESULTS);
        self.hits = hits;
    }

    fn run(&mut self, idx: usize, ctx: &egui::Context, admin: bool) {
        let Some(hit) = self.hits.get(idx).cloned() else { return };
        let dir = sys_defaults::installed_exe_dir();
        let res = match &hit.action {
            Action::Launch(p) => win32::open_shell(p, None, admin),
            Action::LaunchAdmin(exe, args) => {
                let target = dir.join(exe);
                let path = if target.exists() { target.to_string_lossy().to_string() } else { exe.clone() };
                win32::open_shell(&path, *args, true)
            }
            Action::OpenFolder(p) => win32::open_sib_exe("rust-explorer.exe", Some(&format!("\"{p}\""))),
            Action::Copy(s) => {
                ctx.copy_text(s.clone());
                Ok(())
            }
            Action::Web(q) => {
                let enc: String = q.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
                win32::open_shell(&format!("https://www.google.com/search?q={enc}"), None, false)
            }
            Action::Lock => {
                win32::lock_workstation();
                Ok(())
            }
            Action::Command(exe, args) => win32::open_sib_exe(exe, *args),
            Action::ToggleAutoTheme => {
                self.cfg.auto_follow_windows_theme = !self.cfg.auto_follow_windows_theme;
                let _ = self.cfg.save();
                self.pal = Palette::from_config(&self.cfg);
                apply_novashell_style(ctx, &self.pal);
                Ok(())
            }
            Action::ToggleFilesDefault => {
                let st = sys_defaults::query_status();
                sys_defaults::set_files_default(&dir, !st.files_default)
            }
            Action::ToggleTaskbarReplace => {
                let st = sys_defaults::query_status();
                let _ = sys_defaults::set_autostart(&dir, !st.taskbar_replaced, true);
                let r = sys_defaults::set_taskbar_replacement(!st.taskbar_replaced);
                if !st.taskbar_replaced {
                    let _ = win32::open_sib_exe("topbar.exe", None);
                }
                r
            }
            Action::RestoreDefaults => {
                let _ = sys_defaults::restore_all_defaults();
                if !win32::is_elevated() && sys_defaults::query_status().taskmgr_default {
                    let _ = win32::open_shell(&dir.join("plugin-launcher.exe").to_string_lossy(), Some("--restore-defaults-admin"), true);
                }
                Ok(())
            }
        };
        if res.is_ok() {
            self.index.record_launch(&hit.title);
            self.hide();
        }
    }

    fn hide(&mut self) {
        self.visible.store(false, Ordering::Relaxed);
        self.query.clear();
        self.refresh();
        show_hwnd(false);
    }
}

/// Subsequence fuzzy match with bonuses for prefix/word-start/contiguous runs.
fn fuzzy_score(hay: &str, needle: &str) -> Option<i32> {
    if needle.is_empty() {
        return Some(0);
    }
    if let Some(pos) = hay.find(needle) {
        let word_start = pos == 0 || !hay.as_bytes()[pos - 1].is_ascii_alphanumeric();
        return Some(1000 - pos as i32 * 3 + if pos == 0 { 500 } else if word_start { 250 } else { 0 } - hay.len() as i32);
    }
    let mut score = 0i32;
    let mut hi = hay.chars().peekable();
    let mut prev_match = false;
    for nc in needle.chars() {
        let mut found = false;
        for hc in hi.by_ref() {
            if hc == nc {
                score += if prev_match { 15 } else { 5 };
                prev_match = true;
                found = true;
                break;
            }
            prev_match = false;
        }
        if !found {
            return None;
        }
    }
    Some(score - hay.len() as i32)
}

impl eframe::App for Launcher {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(c) = self.cfg.poll_reload() {
            self.pal = Palette::from_config(&c);
            apply_novashell_style(ctx, &self.pal);
            self.cfg = c;
        }
        if !self.visible.load(Ordering::Relaxed) {
            return;
        }
        let p = self.pal;

        // Keyboard
        let (up, down, enter, esc, shift, open_settings) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown) || (i.key_pressed(egui::Key::Tab) && !i.modifiers.shift),
                i.key_pressed(egui::Key::Enter),
                i.key_pressed(egui::Key::Escape),
                i.modifiers.ctrl && i.modifiers.shift,
                i.modifiers.ctrl && i.key_pressed(egui::Key::Comma),
            )
        });
        if open_settings {
            let _ = win32::open_sib_exe("rust-settings.exe", Some("--page defaults"));
            self.hide();
            return;
        }
        if esc {
            self.hide();
            return;
        }
        if down && !self.hits.is_empty() {
            self.selected = (self.selected + 1) % self.hits.len();
        }
        if up && !self.hits.is_empty() {
            self.selected = (self.selected + self.hits.len() - 1) % self.hits.len();
        }
        let quick = ctx.input(|i| {
            (1..=9).find(|n| {
                let key = egui::Key::from_name(&n.to_string()).unwrap();
                i.modifiers.alt && i.key_pressed(key)
            })
        });
        if let Some(n) = quick {
            self.run(n - 1, ctx, false);
            return;
        }
        if enter {
            self.run(self.selected, ctx, shift);
            return;
        }

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(p.bg_window)
                    .stroke(egui::Stroke::new(1.0_f32, p.border_strong))
                    .corner_radius(p.radius_lg as u8)
                    .inner_margin(egui::Margin::ZERO),
            )
            .show(ctx, |ui| {
                // Header: borderless Raycast-style search input
                egui::Frame::NONE
                    .inner_margin(egui::Margin::symmetric(16, 13))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(glyph::SEARCH).size(17.0).color(p.text_muted));
                            ui.add_space(4.0);
                            let hint = tr(self.cfg.lang, "Tìm ứng dụng, tệp, phép tính hoặc lệnh…", "Search apps, files, math, commands…");
                            let r = ui.add(
                                egui::TextEdit::singleline(&mut self.query)
                                    .hint_text(egui::RichText::new(hint).color(p.text_muted))
                                    .font(egui::FontId::proportional(18.0))
                                    .frame(false)
                                    .desired_width(ui.available_width() - 90.0),
                            );
                            if self.focus_input {
                                r.request_focus();
                                self.focus_input = false;
                            }
                            if !r.has_focus() && !ctx.input(|i| i.pointer.any_down()) {
                                r.request_focus();
                            }
                            let (n, ready) = self.index.stats();
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.add(egui::Button::new(egui::RichText::new(glyph::SETTINGS).size(15.0).color(p.text_secondary)).frame(false))
                                    .on_hover_text(tr(self.cfg.lang, "Mở thẳng Cài đặt hệ thống (Ctrl+,)", "Open System Settings (Ctrl+,)"))
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    let _ = win32::open_sib_exe("rust-settings.exe", Some("--page defaults"));
                                    self.hide();
                                }
                                let label = if ready {
                                    format!("{n}")
                                } else {
                                    format!("{n}…")
                                };
                                ui.label(egui::RichText::new(label).monospace().size(11.0).color(p.text_muted));
                            });
                        });
                    });
                winrust_common::theme::hairline(ui, &p);
                self.refresh();

                let body_h = (ui.available_height() - 32.0).max(120.0);
                let mut clicked = None;
                egui::Frame::NONE
                    .inner_margin(egui::Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.set_min_height(body_h - 12.0);
                        ui.set_max_height(body_h - 12.0);
                        if self.hits.is_empty() {
                            ui.add_space(76.0);
                            ui.vertical_centered(|ui| {
                                ui.label(egui::RichText::new(tr(self.cfg.lang, "Gõ tên ứng dụng, đường dẫn tệp hoặc phép tính (=2+2)", "Type an app name, file path, or expression (=2+2)")).size(13.5).color(p.text_secondary));
                                ui.add_space(4.0);
                                ui.label(egui::RichText::new("calc · files · task · clean · lock · terminal").monospace().size(11.5).color(p.text_muted));
                            });
                            return;
                        }

                        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            for (i, hit) in self.hits.iter().enumerate() {
                                let sel = i == self.selected;
                                let row_h = 42.0;
                                let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), row_h), egui::Sense::click());
                                let painter = ui.painter();
                                if sel {
                                    painter.rect_filled(rect, p.radius_sm, p.bg_card_hover);
                                    let bar = egui::Rect::from_min_size(
                                        egui::pos2(rect.left() + 2.0, rect.top() + 9.0),
                                        egui::vec2(2.5, row_h - 18.0),
                                    );
                                    painter.rect_filled(bar, 1.5, p.accent);
                                } else if resp.hovered() {
                                    painter.rect_filled(rect, p.radius_sm, p.bg_card);
                                }

                                painter.text(
                                    egui::pos2(rect.left() + 18.0, rect.center().y),
                                    egui::Align2::CENTER_CENTER,
                                    hit.icon,
                                    egui::FontId::proportional(15.0),
                                    if sel { p.accent } else { p.text_secondary },
                                );

                                let text_left = rect.left() + 36.0;
                                let right_reserve = 115.0;
                                let clip = egui::Rect::from_min_max(
                                    egui::pos2(text_left, rect.top()),
                                    egui::pos2((rect.right() - right_reserve).max(text_left + 40.0), rect.bottom()),
                                );
                                let cp = painter.with_clip_rect(clip);
                                cp.text(
                                    egui::pos2(text_left, rect.top() + 13.5),
                                    egui::Align2::LEFT_CENTER,
                                    &hit.title,
                                    egui::FontId::proportional(13.5),
                                    p.text_primary,
                                );
                                cp.text(
                                    egui::pos2(text_left, rect.top() + 29.5),
                                    egui::Align2::LEFT_CENTER,
                                    &hit.subtitle,
                                    egui::FontId::proportional(11.0),
                                    p.text_muted,
                                );

                                let kind_lbl = match hit.badge {
                                    "APP" => "App",
                                    "DIR" => "Folder",
                                    "FILE" => "File",
                                    "CALC" => "Calc",
                                    "CMD" => "Command",
                                    _ => "Web",
                                };
                                let hint_x = rect.right() - 12.0;
                                if i < 9 {
                                    painter.text(
                                        egui::pos2(hint_x, rect.center().y),
                                        egui::Align2::RIGHT_CENTER,
                                        format!("Alt+{}", i + 1),
                                        egui::FontId::monospace(10.5),
                                        p.text_muted,
                                    );
                                    painter.text(
                                        egui::pos2(hint_x - 44.0, rect.center().y),
                                        egui::Align2::RIGHT_CENTER,
                                        kind_lbl,
                                        egui::FontId::proportional(11.5),
                                        if sel { p.text_secondary } else { p.text_muted },
                                    );
                                }

                                if resp.hovered() && ctx.input(|i| i.pointer.delta().length_sq() > 0.0) {
                                    self.selected = i;
                                }
                                if resp.clicked() {
                                    clicked = Some(i);
                                }
                                if sel {
                                    resp.scroll_to_me(None);
                                }
                            }
                        });
                    });
                if let Some(i) = clicked {
                    self.run(i, ctx, false);
                }

                // Footer keyhints
                winrust_common::theme::hairline(ui, &p);
                egui::Frame::NONE
                    .fill(p.bg_panel)
                    .corner_radius(egui::CornerRadius { nw: 0, ne: 0, sw: p.radius_lg as u8, se: p.radius_lg as u8 })
                    .inner_margin(egui::Margin::symmetric(14, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(tr(self.cfg.lang, "↑↓ Chọn   ↵ Mở   Ctrl+, Cài đặt hệ thống   Esc Đóng", "↑↓ Navigate   ↵ Open   Ctrl+, System Settings   Esc Close")).size(11.0).color(p.text_muted));
                        });
                    });
            });

        // Hide when focus is lost (click elsewhere)
        if ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(false)))) {
            self.hide();
        }
    }
}

fn hotkey_thread(visible: Arc<AtomicBool>, ctx_slot: Arc<std::sync::OnceLock<egui::Context>>, show_event: isize) {
    std::thread::spawn(move || unsafe {
        let _hot_ok = RegisterHotKey(std::ptr::null_mut(), 1, MOD_ALT | MOD_NOREPEAT, VK_SPACE as u32) != 0;
        let ev = show_event as HANDLE;
        let mut msg: MSG = std::mem::zeroed();
        loop {
            let wait = if !ev.is_null() {
                MsgWaitForMultipleObjects(1, &ev, 0, INFINITE, QS_ALLINPUT)
            } else {
                MsgWaitForMultipleObjects(0, std::ptr::null(), 0, INFINITE, QS_ALLINPUT)
            };
            if !ev.is_null() && wait == WAIT_OBJECT_0 {
                visible.store(true, Ordering::Relaxed);
                show_hwnd(true);
                if let Some(c) = ctx_slot.get() {
                    c.request_repaint();
                }
            }
            while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    return;
                }
                if msg.message == WM_HOTKEY {
                    let now = !visible.load(Ordering::Relaxed);
                    visible.store(now, Ordering::Relaxed);
                    show_hwnd(now);
                    if let Some(c) = ctx_slot.get() {
                        c.request_repaint();
                    }
                }
            }
        }
    });
}

fn main() -> eframe::Result<()> {
    let background = std::env::args().any(|a| a == "--background");
    let ev_name = win32::to_wide("Local\\winrust-search-show");
    let existing = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, ev_name.as_ptr()) };
    if !existing.is_null() {
        if !background {
            unsafe { SetEvent(existing) };
        }
        unsafe { CloseHandle(existing) };
        return Ok(());
    }
    let show_event = unsafe { CreateEventW(std::ptr::null(), 0, 0, ev_name.as_ptr()) } as isize;

    let visible = Arc::new(AtomicBool::new(!background));
    let ctx_slot: Arc<std::sync::OnceLock<egui::Context>> = Arc::default();
    hotkey_thread(visible.clone(), ctx_slot.clone(), show_event);

    let (sw, sh) = win32::screen_size();
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("WinRust Search")
            .with_inner_size([WIN_W, WIN_H])
            .with_position([(sw - WIN_W) / 2.0, sh * 0.2])
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_visible(!background),
        ..Default::default()
    };
    eframe::run_native(
        "WinRust Search",
        opts,
        Box::new(move |cc| {
            let _ = ctx_slot.set(cc.egui_ctx.clone());
            Ok(Box::new(Launcher::new(cc, visible)))
        }),
    )
}

#[allow(dead_code)]
fn _assert_entry(_: Entry) {}
