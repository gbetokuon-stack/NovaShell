//! WinRust Setup UI — clean graphite wizard with subtle refinements,
//! sharing the exact PLUGINS table and install functions with cli.rs.

use crate::{PLUGINS, install, selection};
use eframe::egui;
use winrust_common::{
    AppConfig, Palette, apply_novashell_style, configure_fonts,
    config::{Lang, tr},
    icons::glyph,
    sys_defaults,
    theme::{accent_button, hairline, pill_badge, tile_color},
    win32,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Options,
    Components,
    Done,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Express,
    Custom,
    AutoDefaults,
}

struct InstallerUi {
    cfg: AppConfig,
    pal: Palette,
    page: Page,
    mode: Mode,
    wanted: Vec<bool>,
    hovered_plugin: Option<usize>,
    log: Vec<String>,
}

impl InstallerUi {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let cfg = AppConfig::load();
        let pal = Palette::from_config(&cfg);
        configure_fonts(&cc.egui_ctx);
        apply_novashell_style(&cc.egui_ctx, &pal);
        if let Some(h) = win32::extract_hwnd_from_cc(cc) {
            win32::apply_dwm_backdrop(h, !pal.is_light, cfg.enable_mica_backdrop);
        }
        let wanted = PLUGINS
            .iter()
            .map(|p| selection::express_pick(p.name, p.bulk, (p.installed)()))
            .collect();
        Self {
            cfg,
            pal,
            page: Page::Options,
            mode: Mode::Express,
            wanted,
            hovered_plugin: None,
            log: Vec::new(),
        }
    }

    fn sync_wanted_express(&mut self) {
        for (i, p) in PLUGINS.iter().enumerate() {
            self.wanted[i] = selection::express_pick(p.name, p.bulk, (p.installed)()) || (p.installed)();
        }
    }

    fn apply_plan(&mut self) {
        self.log.clear();
        let rows: Vec<usize> = (0..PLUGINS.len()).collect();
        let (remove, add) = selection::plan(&rows, |i| (PLUGINS[i].installed)(), |i| self.wanted[i]);
        for i in remove {
            match install::uninstall_plugin(i) {
                Ok(m) => self.log.push(format!("DEL {} — {m}", PLUGINS[i].name)),
                Err(e) => self.log.push(format!("ERR {} — {e}", PLUGINS[i].name)),
            }
        }
        for i in add {
            match install::install_plugin(i) {
                Ok(m) => self.log.push(format!("OK  {} — {m}", PLUGINS[i].name)),
                Err(e) => self.log.push(format!("ERR {} — {e}", PLUGINS[i].name)),
            }
        }
        if self.log.is_empty() {
            for (i, plugin) in PLUGINS.iter().enumerate() {
                if self.wanted[i] {
                    match install::install_plugin(i) {
                        Ok(m) => self.log.push(format!("UPD {} — {m}", plugin.name)),
                        Err(e) => self.log.push(format!("ERR {} — {e}", plugin.name)),
                    }
                }
            }
        }
        self.page = Page::Done;
    }

    fn apply_auto_all(&mut self) {
        self.log.clear();
        self.wanted.fill(true);
        for (i, plugin) in PLUGINS.iter().enumerate() {
            match install::install_plugin(i) {
                Ok(m) => self.log.push(format!("OK  {} — {m}", plugin.name)),
                Err(e) => self.log.push(format!("WARN {} — {e}", plugin.name)),
            }
        }
        let dir = install::install_dir();
        for line in sys_defaults::apply_user_defaults(&dir) {
            self.log.push(line);
        }
        let _ = win32::open_shell(&dir.join("topbar.exe").to_string_lossy(), None, false);
        let _ = win32::open_shell(&dir.join("rs-launcher.exe").to_string_lossy(), Some("--background"), false);
        self.page = Page::Done;
    }
}

impl eframe::App for InstallerUi {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let p = self.pal;
        let l = self.cfg.lang;
        let header_bg = if p.is_light { p.bg_window } else { egui::Color32::from_rgb(16, 16, 16) };
        let n_inst = PLUGINS.iter().filter(|pl| (pl.installed)()).count();

        // ---------- Header strip (WinRust Setup signature: dark bar + 2.5px accent line) ----------
        egui::TopBottomPanel::top("header")
            .frame(egui::Frame::NONE.fill(header_bg).inner_margin(egui::Margin::symmetric(20, 12)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (mark_rect, _) = ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::hover());
                    ui.painter().rect_filled(mark_rect, 3.0, p.accent);
                    ui.painter().text(
                        mark_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "W",
                        egui::FontId::proportional(15.0),
                        p.accent_text,
                    );
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("WinRust").size(18.0).strong().color(p.text_primary));
                    ui.label(egui::RichText::new(tr(l, "Cài đặt", "Setup")).size(15.0).color(p.text_muted));

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let next_lang = if l == Lang::Vi { "Tiếng Việt ▾" } else { "English ▾" };
                        if ui.button(next_lang).clicked() {
                            self.cfg.lang = if l == Lang::Vi { Lang::En } else { Lang::Vi };
                            let _ = self.cfg.save();
                        }
                        pill_badge(
                            ui,
                            if win32::is_elevated() { "Admin" } else { "User" },
                            p.bg_card,
                            p.text_secondary,
                        );
                    });
                });
                ui.add_space(8.0);
                let (bar_rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 2.5), egui::Sense::hover());
                ui.painter().rect_filled(bar_rect, 0.0, p.accent);
            });

        // ---------- Left Wizard Steps Sidebar ----------
        egui::SidePanel::left("steps")
            .resizable(false)
            .exact_width(196.0)
            .frame(egui::Frame::NONE.fill(p.bg_window).inner_margin(egui::Margin::symmetric(0, 18)))
            .show(ctx, |ui| {
                let steps = [
                    (Page::Options, "1", tr(l, "Tùy chọn", "Options")),
                    (Page::Components, "2", tr(l, "Thành phần", "Components")),
                    (Page::Done, "3", tr(l, "Hoàn tất", "Finish")),
                ];
                for (pg, num, title) in steps {
                    let cur = self.page == pg;
                    let done = (pg == Page::Options && self.page != Page::Options)
                        || (pg == Page::Components && self.page == Page::Done);
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 38.0), egui::Sense::click());
                    let painter = ui.painter();
                    if cur {
                        painter.rect_filled(
                            egui::Rect::from_min_max(rect.min + egui::vec2(4.0, 0.0), rect.max),
                            0.0,
                            p.bg_card_hover,
                        );
                        painter.rect_filled(
                            egui::Rect::from_min_size(rect.min, egui::vec2(3.5, rect.height())),
                            0.0,
                            p.accent,
                        );
                    } else if resp.hovered() {
                        painter.rect_filled(rect, 0.0, p.bg_card);
                    }
                    let c = egui::pos2(rect.left() + 30.0, rect.center().y);
                    if done {
                        painter.circle_filled(c, 10.0, p.accent);
                        painter.text(c, egui::Align2::CENTER_CENTER, glyph::CHECK, egui::FontId::proportional(10.0), p.accent_text);
                    } else {
                        painter.circle_stroke(c, 10.0, egui::Stroke::new(1.2_f32, if cur { p.accent } else { p.border_strong }));
                        painter.text(
                            c,
                            egui::Align2::CENTER_CENTER,
                            num,
                            egui::FontId::proportional(11.0),
                            if cur { p.text_primary } else { p.text_muted },
                        );
                    }
                    painter.text(
                        egui::pos2(rect.left() + 50.0, rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        title,
                        egui::FontId::proportional(13.5),
                        if cur { p.text_primary } else { p.text_muted },
                    );
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.page = pg;
                    }
                    ui.add_space(4.0);
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.add_space(16.0);
                        ui.label(egui::RichText::new("v0.1.0 · WinRust").size(11.5).color(p.text_muted));
                    });
                    ui.horizontal(|ui| {
                        ui.add_space(16.0);
                        ui.label(
                            egui::RichText::new(format!("{n_inst}/{} {}", PLUGINS.len(), tr(l, "đã cài", "installed")))
                                .size(11.5)
                                .color(p.accent),
                        );
                    });
                });
            });

        // ---------- Bottom Footer Bar ----------
        egui::TopBottomPanel::bottom("footer")
            .frame(egui::Frame::NONE.fill(p.bg_panel).inner_margin(egui::Margin::symmetric(24, 12)))
            .show(ctx, |ui| {
                hairline(ui, &p);
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if self.page == Page::Options {
                        if ui
                            .add(egui::Button::new(egui::RichText::new(tr(l, "Dùng thử 15 phút (không cài)", "Try for 15 minutes")).color(p.accent)).frame(false))
                            .clicked()
                        {
                            self.log = vec![match install::trial(15) {
                                Ok(m) => m,
                                Err(e) => format!("ERR {e}"),
                            }];
                            self.page = Page::Done;
                        }
                        if n_inst > 0
                            && ui
                                .add(egui::Button::new(egui::RichText::new(tr(l, "Gỡ WinRust", "Remove WinRust")).color(p.danger)).frame(false))
                                .clicked()
                        {
                            self.log = vec![match install::rollback_all() {
                                Ok(m) => m,
                                Err(e) => format!("ERR {e}"),
                            }];
                            self.wanted.fill(false);
                            self.page = Page::Done;
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        match self.page {
                            Page::Options => {
                                let primary = match self.mode {
                                    Mode::Custom => tr(l, "Tiếp theo", "Next"),
                                    Mode::AutoDefaults => tr(l, "Cài Full Auto", "Install Full Auto"),
                                    Mode::Express => {
                                        if n_inst > 0 {
                                            tr(l, "Cập nhật", "Update")
                                        } else {
                                            tr(l, "Cài đặt", "Install")
                                        }
                                    }
                                };
                                if accent_button(ui, &p, primary).clicked() {
                                    match self.mode {
                                        Mode::Custom => self.page = Page::Components,
                                        Mode::Express => {
                                            self.sync_wanted_express();
                                            self.apply_plan();
                                        }
                                        Mode::AutoDefaults => self.apply_auto_all(),
                                    }
                                }
                            }
                            Page::Components => {
                                if accent_button(ui, &p, tr(l, "Áp dụng thay đổi", "Apply changes")).clicked() {
                                    self.apply_plan();
                                }
                                if ui.button(tr(l, "Quay lại", "Back")).clicked() {
                                    self.page = Page::Options;
                                }
                            }
                            Page::Done => {
                                if accent_button(ui, &p, tr(l, "Mở Cài đặt", "Open Settings")).clicked() {
                                    let exe = install::install_dir().join("rust-settings.exe");
                                    let _ = win32::open_shell(&exe.to_string_lossy(), None, false);
                                }
                                if ui.button(tr(l, "Về trang chính", "Back to Options")).clicked() {
                                    self.page = Page::Options;
                                }
                            }
                        }
                    });
                });
            });

        // ---------- Main Content Page ----------
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(p.bg_panel).inner_margin(egui::Margin::symmetric(26, 20)))
            .show(ctx, |ui| match self.page {
                Page::Options => {
                    ui.label(egui::RichText::new(tr(l, "Tùy chọn cài đặt", "Installation options")).size(21.0).strong().color(p.text_primary));
                    ui.label(
                        egui::RichText::new(format!(
                            "{} · {}",
                            tr(l, "Thư mục cài:", "Install location:"),
                            install::install_dir().display()
                        ))
                        .size(12.0)
                        .color(p.text_muted),
                    );
                    ui.add_space(10.0);
                    let adm = win32::is_elevated();
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(if adm { glyph::CHECK } else { glyph::SHIELD }).color(if adm { p.success } else { p.warning }));
                        ui.label(
                            egui::RichText::new(if adm {
                                tr(l, "Đang chạy với quyền Administrator (hỗ trợ IFEO Task Manager)", "Running as administrator")
                            } else {
                                tr(l, "Quyền User (cài vào AppData; riêng thay thế Task Manager cần UAC)", "Standard user (HKCU install; IFEO Task Manager prompts UAC)")
                            })
                            .size(12.0)
                            .color(p.text_muted),
                        );
                    });
                    ui.add_space(14.0);

                    let cards = [
                        (
                            Mode::Express,
                            tr(l, "Nhanh (khuyên dùng)", "Express (recommended)"),
                            tr(
                                l,
                                "Cài Search (Alt+Space), Topbar, Task Manager và WinRust Settings. Giữ nguyên Explorer gốc.",
                                "Installs Search (Alt+Space), Topbar, Task Manager and WinRust Settings. Keeps stock Explorer.",
                            ),
                        ),
                        (
                            Mode::Custom,
                            tr(l, "Tùy chọn thành phần", "Custom (choose components)"),
                            tr(
                                l,
                                "Tự chọn từng plugin: thay thế Explorer mở thư mục/ổ đĩa, trình dọn đĩa rs-du hoặc gỡ bớt.",
                                "Pick components yourself including Rust Explorer folder/drive replacement, rs-du cleaner, or removal.",
                            ),
                        ),
                        (
                            Mode::AutoDefaults,
                            tr(l, "Tự động toàn bộ (Auto + Mặc định hệ thống)", "Full Auto (Install all + System defaults)"),
                            tr(
                                l,
                                "Cài cả 6 plugin, đặt Rust Explorer mở ổ đĩa/thư mục mặc định, bật Topbar + Search cùng Windows.",
                                "Installs all 6 plugins, sets Rust Explorer as folder/drive handler, and starts Topbar + Search at sign-in.",
                            ),
                        ),
                    ];

                    for (m, head, desc) in cards {
                        let sel = self.mode == m;
                        let r = egui::Frame::NONE
                            .fill(if sel { p.accent_soft } else { p.bg_card })
                            .stroke(egui::Stroke::new(1.0_f32, if sel { p.accent } else { p.border }))
                            .corner_radius(p.radius_sm as u8)
                            .inner_margin(egui::Margin::symmetric(14, 12))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    let (rc, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                                    ui.painter().circle_stroke(rc.center(), 7.5, egui::Stroke::new(1.5_f32, if sel { p.accent } else { p.border_strong }));
                                    if sel {
                                        ui.painter().circle_filled(rc.center(), 4.0, p.accent);
                                    }
                                    ui.add_space(6.0);
                                    ui.vertical(|ui| {
                                        ui.label(egui::RichText::new(head).size(14.5).strong().color(p.text_primary));
                                        ui.label(egui::RichText::new(desc).size(12.0).color(p.text_muted));
                                    });
                                });
                            })
                            .response
                            .interact(egui::Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        if r.clicked() {
                            self.mode = m;
                        }
                        ui.add_space(8.0);
                    }
                }
                Page::Components => {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(tr(l, "Chọn thành phần WinRust", "Custom installation")).size(21.0).strong().color(p.text_primary));
                            ui.label(egui::RichText::new(tr(l, "Tích để cài/giữ, bỏ tích thành phần đã cài để gỡ.", "Tick to install or keep; untick an installed item to remove it.")).size(12.0).color(p.text_muted));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let all_on = self.wanted.iter().all(|&x| x);
                            if ui
                                .add(egui::Button::new(egui::RichText::new(if all_on { tr(l, "Bỏ chọn hết", "Select none") } else { tr(l, "Chọn tất cả", "Select all") }).color(p.accent)).frame(false))
                                .clicked()
                            {
                                self.wanted.fill(!all_on);
                            }
                        });
                    });
                    ui.add_space(10.0);
                    self.hovered_plugin = None;

                    for (i, pl) in PLUGINS.iter().enumerate() {
                        let is_inst = (pl.installed)();
                        let will_add = !is_inst && self.wanted[i];
                        let will_rm = is_inst && !self.wanted[i];
                        let row = ui
                            .horizontal(|ui| {
                                ui.set_min_height(30.0);
                                let mut val = self.wanted[i];
                                if ui.checkbox(&mut val, "").changed() {
                                    self.wanted[i] = val;
                                    if let Some((dep, dep_val)) = selection::linked(pl.name, val)
                                        && let Some(di) = PLUGINS.iter().position(|x| x.name == dep)
                                    {
                                        self.wanted[di] = dep_val;
                                    }
                                }
                                ui.label(egui::RichText::new(pl.glyph).size(14.0).color(tile_color(pl.name)));
                                ui.add_sized([128.0, 22.0], egui::Label::new(egui::RichText::new(pl.name).strong().color(p.text_primary)).halign(egui::Align::Min));
                                let short = tr(l, pl.desc_vi, pl.desc_en);
                                ui.add(egui::Label::new(egui::RichText::new(short).size(11.5).color(p.text_muted)).truncate());
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if is_inst && pl.settings
                                        && ui.add(egui::Button::new(glyph::SETTINGS).frame(false)).clicked()
                                    {
                                        let exe = install::install_dir().join("rust-settings.exe");
                                        let _ = win32::open_shell(&exe.to_string_lossy(), None, false);
                                    }
                                    if will_rm {
                                        ui.label(egui::RichText::new(tr(l, "Sẽ gỡ", "Remove")).size(11.5).color(p.danger));
                                    } else if will_add {
                                        ui.label(egui::RichText::new(tr(l, "Sẽ cài", "Install")).size(11.5).color(p.accent));
                                    } else if is_inst {
                                        ui.label(egui::RichText::new(tr(l, "Đã cài", "Installed")).size(11.5).color(p.text_muted));
                                    }
                                });
                            })
                            .response;
                        if row.hovered() {
                            self.hovered_plugin = Some(i);
                        }
                        hairline(ui, &p);
                    }

                    ui.add_space(10.0);
                    let note = match self.hovered_plugin {
                        Some(i) => tr(l, PLUGINS[i].warn_vi, PLUGINS[i].warn_en),
                        None => tr(l, "Di chuột lên từng thành phần để xem tác động hệ thống.", "Hover any component to inspect its system changes."),
                    };
                    ui.label(egui::RichText::new(note).size(12.0).color(p.text_muted));
                }
                Page::Done => {
                    ui.label(egui::RichText::new(tr(l, "Kết quả thực thi", "Completed")).size(21.0).strong().color(p.text_primary));
                    ui.label(egui::RichText::new(tr(l, "Nhật ký thao tác và trạng thái cài đặt:", "Operation log and current status:")).size(12.0).color(p.text_muted));
                    ui.add_space(12.0);
                    egui::Frame::NONE
                        .fill(p.bg_card)
                        .stroke(egui::Stroke::new(1.0_f32, p.border))
                        .corner_radius(p.radius_sm as u8)
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                                if self.log.is_empty() {
                                    ui.label(egui::RichText::new(tr(l, "Chưa có thao tác nào.", "No operations run yet.")).color(p.text_muted));
                                }
                                for line in &self.log {
                                    let col = if line.starts_with("ERR") {
                                        p.danger
                                    } else if line.starts_with("WARN") {
                                        p.warning
                                    } else {
                                        p.success
                                    };
                                    ui.label(egui::RichText::new(line).monospace().size(12.0).color(col));
                                }
                            });
                        });
                }
            });
    }
}

pub(crate) fn run() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("WinRust Setup")
            .with_inner_size([800.0, 590.0])
            .with_min_inner_size([700.0, 500.0]),
        ..Default::default()
    };
    eframe::run_native("WinRust Setup", opts, Box::new(|cc| Ok(Box::new(InstallerUi::new(cc)))))
}
