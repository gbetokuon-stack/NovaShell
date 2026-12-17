#![windows_subsystem = "windows"]
//! NovaLaunch — Spotlight-style launcher: apps, files, calculator, system commands, web search.
//! Stays resident; Alt+Space toggles it.

mod index;

use eframe::egui;
use index::{Entry, EntryKind, FileIndex};
use novashell_common::{
    AppConfig, Palette, apply_novashell_style, configure_fonts,
    config::tr,
    eval::{eval_expr, format_calc},
    icons::glyph,
    win32,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicIsize, Ordering},
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_NOREPEAT, RegisterHotKey, VK_SPACE};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetMessageW, MSG, SW_HIDE, ShowWindow, WM_HOTKEY,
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
    OpenFolder(String),
    Copy(String),
    Web(String),
    Lock,
    Command(&'static str, Option<&'static str>),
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
            (tr(l, "Khóa máy", "Lock PC").into(), glyph::LOCK, "lock khoa", Action::Lock),
            (tr(l, "NovaFiles — Quản lý tệp", "NovaFiles — File manager").into(), glyph::FOLDER, "files explorer tep", Action::Command("novafiles.exe", None)),
            (tr(l, "NovaTask — Quản lý tiến trình", "NovaTask — Task manager").into(), glyph::CHART, "task process tien trinh", Action::Command("novatask.exe", None)),
            (tr(l, "NovaClean — Dọn ổ đĩa", "NovaClean — Disk cleaner").into(), glyph::CLEAN, "clean disk don rac", Action::Command("novaclean.exe", None)),
            (tr(l, "NovaHub — Cài đặt", "NovaHub — Settings").into(), glyph::SETTINGS, "hub settings cai dat", Action::Command("novahub.exe", None)),
            (tr(l, "Terminal", "Terminal").into(), glyph::TERMINAL, "terminal cmd powershell wt", Action::Command("wt.exe", None)),
            (tr(l, "Khởi động lại", "Restart").into(), glyph::POWER, "restart reboot khoi dong", Action::Command("shutdown.exe", Some("/r /t 5"))),
            (tr(l, "Tắt máy", "Shut down").into(), glyph::POWER, "shutdown tat may", Action::Command("shutdown.exe", Some("/s /t 5"))),
            (tr(l, "Cài đặt Windows", "Windows Settings").into(), glyph::SETTINGS, "windows settings", Action::Launch("ms-settings:".into())),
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

        hits.sort_by(|a, b| b.score.cmp(&a.score));
        hits.truncate(MAX_RESULTS);
        self.hits = hits;
    }

    fn run(&mut self, idx: usize, ctx: &egui::Context, admin: bool) {
        let Some(hit) = self.hits.get(idx).cloned() else { return };
        let res = match &hit.action {
            Action::Launch(p) => win32::open_shell(p, None, admin),
            Action::OpenFolder(p) => win32::open_sib_exe("novafiles.exe", Some(&format!("\"{p}\""))),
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
        let (up, down, enter, esc, shift) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown) || (i.key_pressed(egui::Key::Tab) && !i.modifiers.shift),
                i.key_pressed(egui::Key::Enter),
                i.key_pressed(egui::Key::Escape),
                i.modifiers.ctrl && i.modifiers.shift,
            )
        });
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
                    .inner_margin(egui::Margin::same(14)),
            )
            .show(ctx, |ui| {
                // Search field
                egui::Frame::NONE
                    .fill(p.bg_input)
                    .stroke(egui::Stroke::new(1.5_f32, p.accent))
                    .corner_radius(p.radius_md as u8)
                    .inner_margin(egui::Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(glyph::SEARCH).size(20.0).color(p.accent));
                            let hint = tr(self.cfg.lang, "Tìm ứng dụng, tệp, lệnh, phép tính…", "Search apps, files, commands, math…");
                            let r = ui.add(
                                egui::TextEdit::singleline(&mut self.query)
                                    .hint_text(egui::RichText::new(hint).color(p.text_muted))
                                    .font(egui::FontId::proportional(20.0))
                                    .frame(false)
                                    .desired_width(f32::INFINITY),
                            );
                            if self.focus_input {
                                r.request_focus();
                                self.focus_input = false;
                            }
                            if !r.has_focus() && !ctx.input(|i| i.pointer.any_down()) {
                                r.request_focus();
                            }
                        });
                    });
                self.refresh();
                ui.add_space(8.0);

                if self.hits.is_empty() {
                    ui.add_space(40.0);
                    ui.vertical_centered(|ui| {
                        ui.label(egui::RichText::new(glyph::SPARKLE).size(40.0).color(p.accent));
                        ui.add_space(6.0);
                        let (n, ready) = self.index.stats();
                        let msg = if ready {
                            format!("{} {} {}", tr(self.cfg.lang, "Đã lập chỉ mục", "Indexed"), n, tr(self.cfg.lang, "mục", "items"))
                        } else {
                            format!("{} ({n})", tr(self.cfg.lang, "Đang lập chỉ mục…", "Indexing…"))
                        };
                        ui.label(egui::RichText::new(msg).color(p.text_secondary));
                        ui.label(egui::RichText::new(tr(self.cfg.lang, "↑↓ chọn · Enter mở · Ctrl+Shift+Enter quyền admin · Alt+1..9 mở nhanh · Esc ẩn", "↑↓ select · Enter open · Ctrl+Shift+Enter admin · Alt+1..9 quick · Esc hide")).size(12.0).color(p.text_muted));
                    });
                    return;
                }

                let mut clicked = None;
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for (i, hit) in self.hits.iter().enumerate() {
                        let sel = i == self.selected;
                        let fill = if sel { p.accent_soft } else { egui::Color32::TRANSPARENT };
                        let resp = egui::Frame::NONE
                            .fill(fill)
                            .stroke(if sel { egui::Stroke::new(1.0_f32, p.accent) } else { egui::Stroke::NONE })
                            .corner_radius(p.radius_md as u8)
                            .inner_margin(egui::Margin::symmetric(10, 7))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    egui::Frame::NONE.fill(p.bg_card).corner_radius(p.radius_sm as u8).inner_margin(egui::Margin::same(7)).show(ui, |ui| {
                                        ui.label(egui::RichText::new(hit.icon).size(18.0).color(if sel { p.accent } else { p.text_secondary }));
                                    });
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 1.0;
                                        ui.label(egui::RichText::new(&hit.title).size(15.0).color(p.text_primary).strong());
                                        ui.add(egui::Label::new(egui::RichText::new(&hit.subtitle).size(11.5).color(p.text_muted)).truncate());
                                    });
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if i < 9 {
                                            ui.label(egui::RichText::new(format!("Alt+{}", i + 1)).size(11.0).color(p.text_muted));
                                        }
                                        novashell_common::theme::pill_badge(ui, hit.badge, p.bg_card_hover, p.text_secondary);
                                    });
                                });
                            })
                            .response
                            .interact(egui::Sense::click());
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
                if let Some(i) = clicked {
                    self.run(i, ctx, false);
                }
            });

        // Hide when focus is lost (click elsewhere)
        if ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(false)))) {
            self.hide();
        }
    }
}

fn hotkey_thread(visible: Arc<AtomicBool>, ctx_slot: Arc<std::sync::OnceLock<egui::Context>>) {
    std::thread::spawn(move || unsafe {
        if RegisterHotKey(std::ptr::null_mut(), 1, MOD_ALT | MOD_NOREPEAT, VK_SPACE as u32) == 0 {
            return; // another app owns Alt+Space; launcher still works when run directly
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if msg.message == WM_HOTKEY {
                let now = !visible.load(Ordering::Relaxed);
                visible.store(now, Ordering::Relaxed);
                show_hwnd(now);
                if let Some(c) = ctx_slot.get() {
                    c.request_repaint();
                }
            }
        }
    });
}

fn main() -> eframe::Result<()> {
    let background = std::env::args().any(|a| a == "--background");
    let visible = Arc::new(AtomicBool::new(!background));
    let ctx_slot: Arc<std::sync::OnceLock<egui::Context>> = Arc::default();
    hotkey_thread(visible.clone(), ctx_slot.clone());

    let (sw, sh) = win32::screen_size();
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("NovaLaunch")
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
        "NovaLaunch",
        opts,
        Box::new(move |cc| {
            let _ = ctx_slot.set(cc.egui_ctx.clone());
            Ok(Box::new(Launcher::new(cc, visible)))
        }),
    )
}

#[allow(dead_code)]
fn _assert_entry(_: Entry) {}
