#![windows_subsystem = "windows"]
//! NovaHub — Unified suite launcher, live theme studio, dock configurator, and integration hub.

use eframe::egui;
use winrust_common::{
    AppConfig, DockPosition, Lang, NovaTheme, PinnedApp, Palette, apply_novashell_style,
    configure_fonts,
    config::tr,
    icons::glyph,
    theme::{accent_button, card_frame, draw_progress_bar, format_bytes, group_frame, hairline, nav_item, pill_badge},
    sys_defaults, win32,
};
use std::time::{Duration, Instant};
use sysinfo::System;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Hub,
    Defaults,
    Appearance,
    Dock,
    Search,
}

struct NovaHub {
    cfg: AppConfig,
    pal: Palette,
    page: Page,
    sys: System,
    last_sys: Instant,
    drives: Vec<win32::DriveInfo>,
    status: Option<(String, Instant)>,
    new_excl: String,
    new_pin_name: String,
    new_pin_path: String,
    autostart_bar: bool,
    autostart_launch: bool,
    def_status: sys_defaults::DefaultsStatus,
}

impl NovaHub {
    fn new(cc: &eframe::CreationContext<'_>, page: Page) -> Self {
        let cfg = AppConfig::load();
        let pal = Palette::from_config(&cfg);
        configure_fonts(&cc.egui_ctx);
        apply_novashell_style(&cc.egui_ctx, &pal);
        if let Some(h) = win32::extract_hwnd_from_cc(cc) {
            win32::apply_dwm_backdrop(h, !pal.is_light, cfg.enable_mica_backdrop);
        }
        let mut sys = System::new();
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        let def_status = sys_defaults::query_status();
        Self {
            cfg,
            pal,
            page,
            sys,
            last_sys: Instant::now(),
            drives: win32::list_drives(),
            status: None,
            new_excl: String::new(),
            new_pin_name: String::new(),
            new_pin_path: String::new(),
            autostart_bar: def_status.bar_autostart,
            autostart_launch: def_status.launcher_autostart,
            def_status,
        }
    }

    fn save_cfg(&mut self, ctx: &egui::Context) {
        self.pal = Palette::from_config(&self.cfg);
        apply_novashell_style(ctx, &self.pal);
        if let Err(e) = self.cfg.save() {
            self.set_status(e);
        }
    }

    fn set_status(&mut self, msg: impl Into<String>) {
        self.status = Some((msg.into(), Instant::now()));
    }

    fn draw_hub(&mut self, ui: &mut egui::Ui) {
        let p = self.pal;
        let l = self.cfg.lang;
        let cpu = self.sys.global_cpu_usage();
        let ram_used = self.sys.used_memory();
        let ram_tot = self.sys.total_memory().max(1);
        let ram_pct = ram_used as f32 / ram_tot as f32 * 100.0;

        // Top Control Header
        group_frame(&p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("NovaShell").size(18.0).strong().color(p.text_primary));
                        pill_badge(
                            ui,
                            if win32::is_elevated() { "Admin · MFT" } else { "Standard User" },
                            p.bg_card_hover,
                            p.text_secondary,
                        );
                    });
                    ui.label(
                        egui::RichText::new(format!(
                            "CPU {:.0}%   ·   RAM {} / {}",
                            cpu,
                            format_bytes(ram_used),
                            format_bytes(ram_tot)
                        ))
                        .monospace()
                        .size(11.5)
                        .color(p.text_muted),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if accent_button(
                        ui,
                        &p,
                        &format!("{}  {}", glyph::PLAY, tr(l, "Chạy Dock + Alt+Space", "Start Dock + Alt+Space")),
                    )
                    .clicked()
                    {
                        let r1 = win32::open_sib_exe("topbar.exe", None);
                        let r2 = win32::open_sib_exe("rs-launcher.exe", Some("--background"));
                        match (r1, r2) {
                            (Ok(()), Ok(())) => self.set_status(tr(l, "Đã bật Topbar và WinRust Search nền (Alt+Space)", "Started Topbar & WinRust Search (Alt+Space)")),
                            (Err(e), _) | (_, Err(e)) => self.set_status(e),
                        }
                    }
                });
            });
        });

        ui.add_space(12.0);
        ui.label(egui::RichText::new(tr(l, "Ứng dụng", "Applications")).size(12.0).strong().color(p.text_secondary));
        ui.add_space(4.0);

        let modules = [
            ("WinRust Search", "rs-launcher.exe", None, glyph::SEARCH, tr(l, "Launcher & tìm kiếm tức thì (Alt+Space)", "Spotlight launcher & instant search (Alt+Space)")),
            ("Topbar", "topbar.exe", None, glyph::APPS, tr(l, "Thanh Dock / Taskbar nổi theo sự kiện", "Event-driven floating dock / taskbar")),
            ("Rust Explorer", "rust-explorer.exe", None, glyph::FOLDER, tr(l, "Quản lý tệp đa tab, xem trước & ZIP", "Tabbed file manager, preview & ZIP")),
            ("rtaskmgr-win32", "rtaskmgr-win32.exe", None, glyph::CHART, tr(l, "Tiến trình, biểu đồ hiệu năng & Startup", "Processes, live telemetry & Startup")),
            ("rs-du", "rs-du.exe", None, glyph::CLEAN, tr(l, "Bản đồ ổ đĩa Treemap & dọn cache", "Treemap storage analyzer & safe cleaner")),
        ];

        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            group_frame(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                for (idx, (name, exe, args, ic, desc)) in modules.iter().enumerate() {
                    if idx > 0 {
                        hairline(ui, &p);
                    }
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(*ic).size(17.0).color(p.accent));
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(egui::RichText::new(*name).size(14.0).strong().color(p.text_primary));
                            ui.label(egui::RichText::new(*desc).size(11.5).color(p.text_muted));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button(tr(l, "Mở", "Open")).clicked()
                                && let Err(e) = win32::open_sib_exe(exe, *args)
                            {
                                self.set_status(e);
                            }
                        });
                    });
                }
            });

            ui.add_space(12.0);
            ui.label(egui::RichText::new(tr(l, "Tài nguyên hệ thống", "System Resources")).size(12.0).strong().color(p.text_secondary));
            ui.add_space(4.0);
            group_frame(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("RAM  {ram_pct:>2.0}%")).monospace().size(11.5).color(p.text_secondary));
                    draw_progress_bar(ui, &p, ram_pct / 100.0, p.accent, 6.0);
                });
                for d in &self.drives {
                    hairline(ui, &p);
                    let used = d.total_bytes.saturating_sub(d.free_bytes);
                    let frac = used as f32 / d.total_bytes.max(1) as f32;
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format!("{}:  {} free", d.letter, format_bytes(d.free_bytes))).monospace().size(11.5).color(p.text_secondary));
                        draw_progress_bar(ui, &p, frac, if frac > 0.9 { p.danger } else { p.chart_b }, 5.0);
                    });
                }
            });
        });
    }

    fn draw_appearance(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.pal;
        let l = self.cfg.lang;
        let mut changed = false;

        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            group_frame(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(egui::RichText::new(tr(l, "Chủ đề giao diện", "Theme")).strong().color(p.text_primary));
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    for theme in NovaTheme::ALL {
                        let tp = Palette::for_theme(theme);
                        let sel = self.cfg.theme == theme;
                        let r = ui.vertical(|ui| {
                            let (rect, resp) = ui.allocate_exact_size(egui::vec2(138.0, 74.0), egui::Sense::click());
                            let pt = ui.painter();
                            pt.rect_filled(rect, 6.0, tp.bg_window);
                            // Mini sidebar + panel preview
                            let panel_r = egui::Rect::from_min_max(egui::pos2(rect.left() + 34.0, rect.top() + 8.0), rect.max - egui::vec2(4.0, 4.0));
                            pt.rect_filled(panel_r, 4.0, tp.bg_panel);
                            let card_r = egui::Rect::from_min_size(panel_r.min + egui::vec2(8.0, 8.0), egui::vec2(panel_r.width() - 16.0, 22.0));
                            pt.rect_filled(card_r, 3.0, tp.bg_card);
                            pt.rect_filled(egui::Rect::from_min_size(card_r.min + egui::vec2(6.0, 7.0), egui::vec2(26.0, 6.0)), 2.0, tp.accent);
                            pt.rect_filled(egui::Rect::from_min_size(rect.min + egui::vec2(6.0, 12.0), egui::vec2(20.0, 5.0)), 2.0, tp.text_muted);
                            pt.rect_filled(egui::Rect::from_min_size(rect.min + egui::vec2(6.0, 22.0), egui::vec2(16.0, 5.0)), 2.0, tp.accent);
                            pt.rect_stroke(
                                rect,
                                6.0,
                                egui::Stroke::new(if sel { 2.0_f32 } else { 1.0_f32 }, if sel { p.accent } else { tp.border_strong }),
                                egui::StrokeKind::Inside,
                            );
                            ui.label(egui::RichText::new(theme.label(l)).size(12.0).color(if sel { p.accent } else { p.text_secondary }));
                            resp
                        }).inner;
                        if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            self.cfg.theme = theme;
                            changed = true;
                        }
                    }
                });

                hairline(ui, &p);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(tr(l, "Màu nhấn:", "Accent:")).color(p.text_secondary));
                    if ui.selectable_label(self.cfg.custom_accent_rgb.is_none(), tr(l, "Mặc định", "Default")).clicked() {
                        self.cfg.custom_accent_rgb = None;
                        changed = true;
                    }
                    for (name, rgb) in [
                        ("Cobalt", [76, 141, 246]),
                        ("Cyan", [72, 181, 196]),
                        ("Emerald", [56, 196, 126]),
                        ("Rose", [217, 102, 118]),
                        ("Amber", [218, 160, 68]),
                    ] {
                        let c = egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                        let is_sel = self.cfg.custom_accent_rgb == Some(rgb);
                        let (r, resp) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::click());
                        ui.painter().circle_filled(r.center(), 8.0, c);
                        if is_sel {
                            ui.painter().circle_stroke(r.center(), 9.5, egui::Stroke::new(1.5_f32, p.text_primary));
                        }
                        if resp.on_hover_text(name).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            self.cfg.custom_accent_rgb = Some(rgb);
                            changed = true;
                        }
                    }
                });
            });

            ui.add_space(10.0);
            card_frame(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(egui::RichText::new(tr(l, "Ngôn ngữ & Hiệu ứng Windows", "Language & Windows Effects")).strong().color(p.text_primary));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(tr(l, "Ngôn ngữ:", "Language:"));
                    if ui.selectable_value(&mut self.cfg.lang, Lang::Vi, "Tiếng Việt").changed() {
                        changed = true;
                    }
                    if ui.selectable_value(&mut self.cfg.lang, Lang::En, "English").changed() {
                        changed = true;
                    }
                });
                if ui.checkbox(&mut self.cfg.enable_mica_backdrop, tr(l, "Hiệu ứng kính Acrylic/Mica Windows 11 (khởi động lại cửa sổ để áp dụng)", "Windows 11 Acrylic/Mica backdrop (reopen windows to apply)")).changed()
                    || ui.checkbox(&mut self.cfg.auto_follow_windows_theme, tr(l, "Tự động đổi Sáng / Tối theo Windows (Auto Theme)", "Auto-follow Windows Light / Dark mode")).changed()
                {
                    changed = true;
                }
            });
        });

        if changed {
            self.save_cfg(ctx);
        }
    }

    fn draw_dock(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.pal;
        let l = self.cfg.lang;
        let mut changed = false;

        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            card_frame(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(egui::RichText::new(tr(l, "Kiểu & Vị trí NovaBar", "NovaBar Style & Position")).strong().color(p.text_primary));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    for pos in DockPosition::ALL {
                        if ui.selectable_value(&mut self.cfg.dock_position, pos, pos.label(l)).changed() {
                            changed = true;
                        }
                    }
                });
                ui.add_space(6.0);
                if ui.add(egui::Slider::new(&mut self.cfg.dock_height, 40.0..=68.0).text(tr(l, "Chiều cao thanh", "Bar height"))).changed() {
                    changed = true;
                }
                if ui.checkbox(&mut self.cfg.show_cpu_ram_pill, tr(l, "Hiện widget CPU / RAM trực tiếp", "Show live CPU / RAM widget")).changed() {
                    changed = true;
                }
                ui.add_space(4.0);
                if ui.checkbox(&mut self.cfg.hide_windows_taskbar, tr(l, "Ẩn Taskbar gốc của Windows khi NovaBar đang chạy (tự khôi phục khi thoát NovaBar)", "Hide stock Windows taskbar while NovaBar runs (auto-restores on exit)")).changed() {
                    win32::hide_windows_taskbar(self.cfg.hide_windows_taskbar);
                    changed = true;
                }
                ui.horizontal(|ui| {
                    if ui.button(tr(l, "Khôi phục Taskbar Windows ngay", "Restore Windows Taskbar Now")).clicked() {
                        self.cfg.hide_windows_taskbar = false;
                        win32::hide_windows_taskbar(false);
                        changed = true;
                    }
                });
            });

            ui.add_space(10.0);
            card_frame(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(egui::RichText::new(tr(l, "Khởi động cùng Windows", "Start with Windows")).strong().color(p.text_primary));
                ui.add_space(6.0);
                if ui.checkbox(&mut self.autostart_bar, tr(l, "Tự mở NovaBar khi đăng nhập", "Auto-start NovaBar on sign-in")).changed()
                    || ui.checkbox(&mut self.autostart_launch, tr(l, "Tự chạy NovaLaunch nền (Alt+Space)", "Auto-start NovaLaunch resident (Alt+Space)")).changed()
                {
                    let _ = sys_defaults::set_autostart(&sys_defaults::installed_exe_dir(), self.autostart_bar, self.autostart_launch);
                    self.def_status = sys_defaults::query_status();
                }
                if ui.checkbox(&mut self.cfg.auto_keep_launcher_alive, tr(l, "Auto-Watchdog: NovaBar tự bật lại NovaLaunch nền nếu bị tắt", "Auto-Watchdog: NovaBar keeps NovaLaunch resident alive")).changed() {
                    changed = true;
                }
            });

            ui.add_space(10.0);
            card_frame(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(egui::RichText::new(tr(l, "Ứng dụng ghim trên NovaBar", "Pinned Apps on NovaBar")).strong().color(p.text_primary));
                ui.add_space(6.0);
                let mut remove_idx = None;
                for (i, app) in self.cfg.pinned_apps.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&app.icon_glyph).color(p.accent));
                        ui.label(egui::RichText::new(&app.name).strong());
                        ui.label(egui::RichText::new(&app.path).size(11.5).color(p.text_muted));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button(glyph::TRASH).clicked() {
                                remove_idx = Some(i);
                            }
                        });
                    });
                }
                if let Some(i) = remove_idx {
                    self.cfg.pinned_apps.remove(i);
                    changed = true;
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.new_pin_name).hint_text(tr(l, "Tên", "Name")).desired_width(120.0));
                    ui.add(egui::TextEdit::singleline(&mut self.new_pin_path).hint_text("vd: code.exe / chrome.exe").desired_width(240.0));
                    if accent_button(ui, &p, tr(l, "Ghim", "Pin")).clicked() && !self.new_pin_name.trim().is_empty() && !self.new_pin_path.trim().is_empty() {
                        self.cfg.pinned_apps.push(PinnedApp {
                            name: self.new_pin_name.trim().to_string(),
                            path: self.new_pin_path.trim().to_string(),
                            icon_glyph: glyph::APPS.to_string(),
                        });
                        self.new_pin_name.clear();
                        self.new_pin_path.clear();
                        changed = true;
                    }
                });
            });
        });

        if changed {
            self.save_cfg(ctx);
        }
    }

    fn draw_search(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.pal;
        let l = self.cfg.lang;
        let mut changed = false;

        card_frame(&p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(tr(l, "Thư mục loại trừ khỏi chỉ mục NovaLaunch", "Excluded folders from NovaLaunch index")).strong().color(p.text_primary));
            ui.add_space(6.0);
            let mut rem = None;
            ui.horizontal_wrapped(|ui| {
                for (i, ex) in self.cfg.search_exclude.iter().enumerate() {
                    if ui.button(format!("{ex}  ×")).clicked() {
                        rem = Some(i);
                    }
                }
            });
            if let Some(i) = rem {
                self.cfg.search_exclude.remove(i);
                changed = true;
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.new_excl).hint_text("node_modules, dist, .cache…").desired_width(240.0));
                if accent_button(ui, &p, tr(l, "Thêm", "Add")).clicked() && !self.new_excl.trim().is_empty() {
                    self.cfg.search_exclude.push(self.new_excl.trim().to_string());
                    self.new_excl.clear();
                    changed = true;
                }
            });
        });

        if changed {
            self.save_cfg(ctx);
        }
    }

    fn draw_defaults(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.pal;
        let l = self.cfg.lang;
        let exe_dir = sys_defaults::installed_exe_dir();

        group_frame(&p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(tr(l, "Đặt NovaShell làm mặc định hệ thống", "Set NovaShell as System Defaults")).size(15.0).strong().color(p.text_primary));
                    ui.label(egui::RichText::new(tr(l, "Mọi thay đổi đều được sao lưu trước và khôi phục 100% về Windows mặc định bất cứ lúc nào.", "All prior settings are backed up first and 100% reversible.")).size(11.5).color(p.text_muted));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if accent_button(ui, &p, tr(l, "Áp dụng tất cả", "Apply All Defaults")).clicked() {
                        if win32::is_elevated() {
                            let log = sys_defaults::apply_all_defaults(&exe_dir);
                            self.cfg = AppConfig::load();
                            self.save_cfg(ctx);
                            self.def_status = sys_defaults::query_status();
                            let _ = win32::open_sib_exe("topbar.exe", None);
                            let _ = win32::open_sib_exe("rs-launcher.exe", Some("--background"));
                            self.set_status(log.join(" · "));
                        } else {
                            let _ = win32::open_shell(&exe_dir.join("plugin-launcher.exe").to_string_lossy(), Some("--set-defaults-admin"), true);
                            let log = sys_defaults::apply_user_defaults(&exe_dir);
                            self.cfg = AppConfig::load();
                            self.save_cfg(ctx);
                            self.def_status = sys_defaults::query_status();
                            self.set_status(log.join(" · "));
                        }
                    }
                    if ui.button(tr(l, "Khôi phục Windows", "Restore Windows")).clicked() {
                        let log = sys_defaults::restore_all_defaults();
                        if !win32::is_elevated() && self.def_status.taskmgr_default {
                            let _ = win32::open_shell(&exe_dir.join("plugin-launcher.exe").to_string_lossy(), Some("--restore-defaults-admin"), true);
                        }
                        self.cfg = AppConfig::load();
                        self.save_cfg(ctx);
                        self.def_status = sys_defaults::query_status();
                        self.set_status(log.join(" · "));
                    }
                });
            });
        });

        ui.add_space(12.0);
        group_frame(&p).show(ui, |ui| {
            ui.set_width(ui.available_width());

            // 1. Rust Explorer default folder/drive handler
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(glyph::FOLDER).size(16.0).color(p.accent));
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(tr(l, "Trình quản lý tệp mặc định (Rust Explorer)", "Default Folder & Drive Handler (Rust Explorer)")).strong());
                    ui.label(egui::RichText::new(tr(l, "Mở thư mục & ổ đĩa bằng Rust Explorer thay vì Explorer (HKCU, không cần Admin).", "Opens folders and drives in Rust Explorer instead of Explorer (HKCU).")).size(11.5).color(p.text_muted));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let on = self.def_status.files_default;
                    let lbl = if on { tr(l, "Đang bật — Tắt", "Active — Disable") } else { tr(l, "Đặt mặc định", "Set Default") };
                    if ui.button(lbl).clicked() {
                        match sys_defaults::set_files_default(&exe_dir, !on) {
                            Ok(()) => {
                                self.def_status = sys_defaults::query_status();
                                self.set_status(tr(l, "Đã cập nhật trình mở thư mục mặc định", "Updated default folder handler"));
                            }
                            Err(e) => self.set_status(e),
                        }
                    }
                    pill_badge(ui, if on { "Rust Explorer" } else { "Explorer" }, p.bg_card_hover, if on { p.success } else { p.text_muted });
                });
            });

            hairline(ui, &p);

            // 2. rtaskmgr-win32 replacement (IFEO taskmgr.exe)
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(glyph::CHART).size(16.0).color(p.accent));
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(tr(l, "Thay thế Task Manager (Ctrl+Shift+Esc → rtaskmgr-win32)", "Task Manager Replacement (Ctrl+Shift+Esc → rtaskmgr-win32)")).strong());
                    ui.label(egui::RichText::new(tr(l, "Chuyển hướng taskmgr.exe qua IFEO Debugger (cần quyền Admin UAC).", "Redirects taskmgr.exe via IFEO Debugger (requires UAC Admin).")).size(11.5).color(p.text_muted));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let on = self.def_status.taskmgr_default;
                    let lbl = if on { tr(l, "Khôi phục Taskmgr", "Restore Taskmgr") } else { tr(l, "Đặt mặc định (UAC)", "Set Default (UAC)") };
                    if ui.button(lbl).clicked() {
                        if win32::is_elevated() {
                            match sys_defaults::set_taskmgr_default(&exe_dir, !on) {
                                Ok(()) => {
                                    self.def_status = sys_defaults::query_status();
                                    self.set_status(tr(l, "Đã cập nhật Task Manager mặc định", "Updated default Task Manager"));
                                }
                                Err(e) => self.set_status(e),
                            }
                        } else {
                            let arg = if on { "--restore-taskmgr-admin" } else { "--set-taskmgr-admin" };
                            let _ = win32::open_shell(&exe_dir.join("plugin-launcher.exe").to_string_lossy(), Some(arg), true);
                            self.set_status(tr(l, "Đã mở hộp thoại UAC để áp dụng quyền Admin", "Prompted UAC to apply Task Manager change"));
                        }
                    }
                    pill_badge(ui, if on { "rtaskmgr" } else { "Taskmgr" }, p.bg_card_hover, if on { p.success } else { p.text_muted });
                });
            });

            hairline(ui, &p);

            // 3. Topbar replacing stock Windows taskbar + WinRust Search resident
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(glyph::APPS).size(16.0).color(p.accent));
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(tr(l, "Thay thế Taskbar & Launcher nền (Topbar + Alt+Space)", "Taskbar Replacement & Resident Launcher")).strong());
                    ui.label(egui::RichText::new(tr(l, "Ẩn thanh Taskbar Windows, bật Topbar + WinRust Search khi đăng nhập.", "Hides Windows Taskbar and auto-starts Topbar & WinRust Search.")).size(11.5).color(p.text_muted));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let on = self.def_status.taskbar_replaced;
                    if ui.button(if on { tr(l, "Tắt thay thế", "Disable") } else { tr(l, "Bật ngay", "Enable") }).clicked() {
                        let _ = sys_defaults::set_taskbar_replacement(!on);
                        let _ = sys_defaults::set_autostart(&exe_dir, !on, !on);
                        if !on {
                            let _ = win32::open_sib_exe("topbar.exe", None);
                            let _ = win32::open_sib_exe("rs-launcher.exe", Some("--background"));
                        }
                        self.cfg = AppConfig::load();
                        self.def_status = sys_defaults::query_status();
                        self.autostart_bar = self.def_status.bar_autostart;
                        self.autostart_launch = self.def_status.launcher_autostart;
                    }
                    pill_badge(ui, if on { "Topbar" } else { "Win Taskbar" }, p.bg_card_hover, if on { p.success } else { p.text_muted });
                });
            });
        });

        ui.add_space(10.0);
        if ui.button(format!("{}  {}", glyph::REFRESH, tr(l, "Làm mới trạng thái", "Refresh Status"))).clicked() {
            self.def_status = sys_defaults::query_status();
        }
    }
}

impl eframe::App for NovaHub {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.last_sys.elapsed() > Duration::from_secs(2) {
            self.sys.refresh_cpu_usage();
            self.sys.refresh_memory();
            self.last_sys = Instant::now();
        }
        ctx.request_repaint_after(Duration::from_secs(1));
        let p = self.pal;
        let l = self.cfg.lang;

        egui::SidePanel::left("nav").resizable(false).exact_width(205.0).frame(egui::Frame::NONE.fill(p.bg_window).inner_margin(egui::Margin::same(12))).show(ctx, |ui| {
            ui.label(egui::RichText::new("WinRust Settings").size(16.0).strong().color(p.text_primary));
            ui.add_space(12.0);
            for (pg, g, title) in [
                (Page::Hub, glyph::HOME, tr(l, "Trung tâm", "Control Hub")),
                (Page::Defaults, glyph::SHIELD, tr(l, "Mặc định hệ thống", "System Defaults")),
                (Page::Appearance, glyph::PICTURES, tr(l, "Giao diện", "Appearance")),
                (Page::Dock, glyph::APPS, tr(l, "Thanh Dock & Khởi động", "Dock & Autostart")),
                (Page::Search, glyph::SEARCH, tr(l, "Chỉ mục tìm kiếm", "Search Index")),
            ] {
                if nav_item(ui, &p, g, title, self.page == pg).clicked() {
                    self.page = pg;
                }
            }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                if ui.button(format!("{}  {}", glyph::INSTALL, tr(l, "Trình cài đặt / Gỡ", "Installer / Uninstall"))).clicked() {
                    let _ = win32::open_sib_exe("plugin-launcher.exe", None);
                }
                ui.label(egui::RichText::new("v0.1.0 · WinRust").size(11.0).color(p.text_muted));
            });
        });

        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(p.bg_panel).inner_margin(egui::Margin::same(16))).show(ctx, |ui| {
            match self.page {
                Page::Hub => self.draw_hub(ui),
                Page::Defaults => self.draw_defaults(ui, ctx),
                Page::Appearance => self.draw_appearance(ui, ctx),
                Page::Dock => self.draw_dock(ui, ctx),
                Page::Search => self.draw_search(ui, ctx),
            }
        });

        if let Some((msg, at)) = &self.status {
            if at.elapsed() > Duration::from_secs(4) {
                self.status = None;
            } else {
                egui::Area::new(egui::Id::new("hub_toast")).anchor(egui::Align2::CENTER_BOTTOM, [0.0, -18.0]).show(ctx, |ui| {
                    card_frame(&p).show(ui, |ui| ui.label(egui::RichText::new(msg).color(p.text_primary)));
                });
            }
        }
    }
}

fn parse_start_page() -> Page {
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if let Some(p) = a.strip_prefix("--page=") {
            return match_page(p);
        }
        if a == "--page"
            && let Some(p) = args.next()
        {
            return match_page(&p);
        }
    }
    Page::Hub
}

fn match_page(s: &str) -> Page {
    match s.to_ascii_lowercase().as_str() {
        "defaults" | "system" | "auto" => Page::Defaults,
        "appearance" | "theme" => Page::Appearance,
        "dock" | "bar" => Page::Dock,
        "search" | "index" => Page::Search,
        _ => Page::Hub,
    }
}

fn main() -> eframe::Result<()> {
    let page = parse_start_page();
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("WinRust Settings")
            .with_inner_size([1060.0, 680.0])
            .with_min_inner_size([740.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native("WinRust Settings", opts, Box::new(move |cc| Ok(Box::new(NovaHub::new(cc, page)))))
}
