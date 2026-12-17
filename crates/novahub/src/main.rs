#![windows_subsystem = "windows"]
//! NovaHub — Unified suite launcher, live theme studio, dock configurator, and integration hub.

use eframe::egui;
use novashell_common::{
    AppConfig, DockPosition, Lang, NovaTheme, PinnedApp, Palette, apply_novashell_style,
    configure_fonts,
    config::tr,
    icons::glyph,
    theme::{accent_button, card_frame, draw_progress_bar, format_bytes, pill_badge},
    win32,
};
use std::time::{Duration, Instant};
use sysinfo::System;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Hub,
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
}

impl NovaHub {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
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
        Self {
            cfg,
            pal,
            page: Page::Hub,
            sys,
            last_sys: Instant::now(),
            drives: win32::list_drives(),
            status: None,
            new_excl: String::new(),
            new_pin_name: String::new(),
            new_pin_path: String::new(),
            autostart_bar: has_run_key("NovaShellBar"),
            autostart_launch: has_run_key("NovaShellLaunch"),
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

        // Hero Banner
        card_frame(&p).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("NovaShell Suite").size(22.0).strong().color(p.text_primary));
                    ui.label(
                        egui::RichText::new(tr(
                            l,
                            "Bộ công cụ desktop thuần Rust: Launcher, Dock, Quản lý tệp, Tiến trình & Dọn dẹp.",
                            "Pure-Rust Windows desktop suite: Launcher, Dock, Files, Task Manager & Cleaner.",
                        ))
                        .color(p.text_secondary),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        pill_badge(
                            ui,
                            if win32::is_elevated() { "Admin (NTFS MFT)" } else { "User Mode" },
                            p.accent_soft,
                            p.accent,
                        );
                        pill_badge(ui, &format!("CPU {cpu:.0}%"), p.bg_card_hover, p.text_primary);
                        pill_badge(
                            ui,
                            &format!("RAM {} / {}", format_bytes(ram_used), format_bytes(ram_tot)),
                            p.bg_card_hover,
                            p.text_primary,
                        );
                    });
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if accent_button(
                        ui,
                        &p,
                        &format!("{}  {}", glyph::PLAY, tr(l, "Chạy bộ Shell (Dock + Alt+Space)", "Start Shell (Dock + Alt+Space)")),
                    )
                    .clicked()
                    {
                        let r1 = win32::open_sib_exe("novabar.exe", None);
                        let r2 = win32::open_sib_exe("novalaunch.exe", Some("--background"));
                        match (r1, r2) {
                            (Ok(()), Ok(())) => self.set_status(tr(l, "Đã bật NovaBar và NovaLaunch nền (Alt+Space)", "Started NovaBar & NovaLaunch (Alt+Space)")),
                            (Err(e), _) | (_, Err(e)) => self.set_status(e),
                        }
                    }
                });
            });
        });

        ui.add_space(12.0);
        ui.label(egui::RichText::new(tr(l, "CÁC ỨNG DỤNG TRONG BỘ", "SUITE MODULES")).size(11.5).strong().color(p.text_muted));
        ui.add_space(6.0);

        let modules = [
            (
                "NovaLaunch",
                "novalaunch.exe",
                None,
                glyph::SEARCH,
                p.chart_a,
                tr(l, "Launcher & Tìm tệp tức thì (Alt+Space)", "Spotlight Launcher & NTFS Search (Alt+Space)"),
                tr(l, "Tìm app Start Menu, tệp toàn ổ đĩa, máy tính nhanh, lệnh hệ thống.", "Fuzzy app & file search, instant calculator, system commands."),
            ),
            (
                "NovaBar",
                "novabar.exe",
                None,
                glyph::SPARKLE,
                p.chart_b,
                tr(l, "Thanh Dock / Taskbar nổi", "Floating Island / Taskbar"),
                tr(l, "Hiển thị cửa sổ đang mở, ghim app, CPU/RAM pill, đồng hồ & nút nguồn.", "Window switcher, pinned apps, live CPU/RAM pill, clock & power."),
            ),
            (
                "NovaFiles",
                "novafiles.exe",
                None,
                glyph::FOLDER,
                p.chart_c,
                tr(l, "Trình quản lý tệp đa tab", "Tabbed File Manager"),
                tr(l, "Đa tab, breadcrumb, xem trước ảnh & code, nén/giải nén ZIP, copy đa luồng.", "Tabs, breadcrumbs, image & code preview, ZIP engine, fast copy."),
            ),
            (
                "NovaTask",
                "novatask.exe",
                None,
                glyph::CHART,
                p.chart_d,
                tr(l, "Quản lý tiến trình & Hiệu năng", "Task & Performance Monitor"),
                tr(l, "Biểu đồ CPU/RAM/Mạng/Đĩa trực tiếp, từng lõi CPU, EcoQoS & Startup.", "Live sparklines, per-core grid, EcoQoS throttling & Startup manager."),
            ),
            (
                "NovaClean",
                "novaclean.exe",
                None,
                glyph::CLEAN,
                p.success,
                tr(l, "Phân tích ổ đĩa & Dọn rác", "Treemap Analyzer & Cleaner"),
                tr(l, "Bản đồ Treemap trực quan (MFT / đa luồng) & dọn cache hệ thống an toàn.", "Interactive Treemap storage map & safe cache / temp cleaner."),
            ),
        ];

        let cols = 2;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let card_w = (ui.available_width() - 12.0) / cols as f32;
            egui::Grid::new("mod_grid").spacing([10.0, 10.0]).show(ui, |ui| {
                for (idx, (name, exe, args, ic, color, sub, desc)) in modules.iter().enumerate() {
                    card_frame(&p).show(ui, |ui| {
                        ui.set_width(card_w - 26.0);
                        ui.set_min_height(104.0);
                        ui.horizontal(|ui| {
                            egui::Frame::NONE
                                .fill(egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 36))
                                .corner_radius(p.radius_md as u8)
                                .inner_margin(egui::Margin::same(10))
                                .show(ui, |ui| {
                                    ui.label(egui::RichText::new(*ic).size(24.0).color(*color));
                                });
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new(*name).size(16.0).strong().color(p.text_primary));
                                ui.label(egui::RichText::new(*sub).size(12.0).color(*color));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                                if accent_button(ui, &p, tr(l, "Mở", "Open")).clicked() {
                                    if let Err(e) = win32::open_sib_exe(exe, *args) {
                                        self.set_status(e);
                                    }
                                }
                            });
                        });
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new(*desc).size(12.0).color(p.text_secondary));
                    });
                    if idx % cols == cols - 1 {
                        ui.end_row();
                    }
                }
            });

            ui.add_space(12.0);
            card_frame(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(egui::RichText::new(tr(l, "Tình trạng bộ nhớ & Ổ đĩa", "Memory & Storage")).strong().color(p.text_primary));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("RAM: {ram_pct:.0}%")).size(12.0).color(p.text_secondary));
                    draw_progress_bar(ui, &p, ram_pct / 100.0, p.chart_c, 7.0);
                });
                for d in &self.drives {
                    let used = d.total_bytes.saturating_sub(d.free_bytes);
                    let frac = used as f32 / d.total_bytes.max(1) as f32;
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format!("{}: ({})", d.letter, format_bytes(d.free_bytes))).size(12.0).color(p.text_secondary));
                        draw_progress_bar(ui, &p, frac, if frac > 0.9 { p.danger } else { p.accent }, 6.0);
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
            card_frame(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(egui::RichText::new(tr(l, "Chủ đề giao diện (Áp dụng tức thì cho mọi cửa sổ)", "Theme (Hot-reloads across all NovaShell apps)")).strong().color(p.text_primary));
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    for theme in NovaTheme::ALL {
                        let tp = Palette::for_theme(theme);
                        let sel = self.cfg.theme == theme;
                        let r = egui::Frame::NONE
                            .fill(tp.bg_card)
                            .stroke(egui::Stroke::new(if sel { 2.0_f32 } else { 1.0_f32 }, if sel { p.accent } else { tp.border_strong }))
                            .corner_radius(p.radius_md as u8)
                            .inner_margin(egui::Margin::symmetric(14, 10))
                            .show(ui, |ui| {
                                ui.set_width(138.0);
                                ui.horizontal(|ui| {
                                    let (cr, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                                    ui.painter().circle_filled(cr.center(), 6.0, tp.accent);
                                    ui.label(egui::RichText::new(theme.label(l)).color(tp.text_primary).strong());
                                });
                            })
                            .response
                            .interact(egui::Sense::click());
                        if r.clicked() {
                            self.cfg.theme = theme;
                            changed = true;
                        }
                    }
                });

                ui.add_space(10.0);
                ui.label(egui::RichText::new(tr(l, "Màu nhấn tùy chỉnh", "Custom Accent Color")).color(p.text_secondary));
                ui.horizontal(|ui| {
                    if ui.button(tr(l, "Mặc định theme", "Theme default")).clicked() {
                        self.cfg.custom_accent_rgb = None;
                        changed = true;
                    }
                    for (name, rgb) in [
                        ("Sky", [56, 189, 248]),
                        ("Indigo", [129, 140, 248]),
                        ("Emerald", [52, 211, 153]),
                        ("Rose", [251, 113, 133]),
                        ("Amber", [251, 191, 36]),
                    ] {
                        let c = egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                        let btn = egui::Button::new(egui::RichText::new(name).color(egui::Color32::BLACK).size(11.5)).fill(c);
                        if ui.add(btn).clicked() {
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
                if ui.checkbox(&mut self.cfg.enable_mica_backdrop, tr(l, "Hiệu ứng kính Acrylic/Mica Windows 11 (khởi động lại cửa sổ để áp dụng)", "Windows 11 Acrylic/Mica backdrop (reopen windows to apply)")).changed() {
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
                if ui.checkbox(&mut self.autostart_bar, tr(l, "Tự mở NovaBar khi đăng nhập", "Auto-start NovaBar on sign-in")).changed() {
                    let _ = set_run_key("NovaShellBar", "novabar.exe", None, self.autostart_bar);
                }
                if ui.checkbox(&mut self.autostart_launch, tr(l, "Tự chạy NovaLaunch nền (Alt+Space)", "Auto-start NovaLaunch resident (Alt+Space)")).changed() {
                    let _ = set_run_key("NovaShellLaunch", "novalaunch.exe", Some("--background"), self.autostart_launch);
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
}

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

fn has_run_key(name: &str) -> bool {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, KEY_READ, RegCloseKey, RegOpenKeyExW, RegQueryValueExW};
    unsafe {
        let mut key = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, win32::to_wide(RUN_KEY).as_ptr(), 0, KEY_READ, &mut key) != ERROR_SUCCESS {
            return false;
        }
        let rc = RegQueryValueExW(key, win32::to_wide(name).as_ptr(), std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
        RegCloseKey(key);
        rc == ERROR_SUCCESS
    }
}

fn set_run_key(name: &str, exe_name: &str, args: Option<&str>, enable: bool) -> Result<(), String> {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegSetValueExW};
    unsafe {
        let mut key = std::ptr::null_mut();
        let rc = RegCreateKeyExW(HKEY_CURRENT_USER, win32::to_wide(RUN_KEY).as_ptr(), 0, std::ptr::null(), 0, KEY_SET_VALUE, std::ptr::null(), &mut key, std::ptr::null_mut());
        if rc != ERROR_SUCCESS {
            return Err(format!("RegCreateKeyExW failed: {rc}"));
        }
        if enable {
            let exe_path = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.join(exe_name)))
                .unwrap_or_else(|| std::path::PathBuf::from(exe_name));
            let cmd = match args {
                Some(a) => format!("\"{}\" {a}", exe_path.display()),
                None => format!("\"{}\"", exe_path.display()),
            };
            let w = win32::to_wide(&cmd);
            RegSetValueExW(key, win32::to_wide(name).as_ptr(), 0, REG_SZ, w.as_ptr() as *const u8, (w.len() * 2) as u32);
        } else {
            RegDeleteValueW(key, win32::to_wide(name).as_ptr());
        }
        RegCloseKey(key);
    }
    Ok(())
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

        egui::SidePanel::left("nav").resizable(false).exact_width(210.0).frame(egui::Frame::NONE.fill(p.bg_window).inner_margin(egui::Margin::same(12))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(glyph::SPARKLE).size(22.0).color(p.accent));
                ui.label(egui::RichText::new("NovaHub").size(19.0).strong().color(p.text_primary));
            });
            ui.add_space(16.0);
            for (pg, g, title) in [
                (Page::Hub, glyph::HOME, tr(l, "Trung tâm (Launcher)", "Suite Hub")),
                (Page::Appearance, glyph::PICTURES, tr(l, "Giao diện & Theme", "Appearance")),
                (Page::Dock, glyph::APPS, tr(l, "Thanh Dock & Khởi động", "Dock & Autostart")),
                (Page::Search, glyph::SEARCH, tr(l, "Tìm kiếm & Loại trừ", "Search Exclusions")),
            ] {
                let sel = self.page == pg;
                let r = egui::Frame::NONE
                    .fill(if sel { p.accent_soft } else { egui::Color32::TRANSPARENT })
                    .corner_radius(p.radius_md as u8)
                    .inner_margin(egui::Margin::symmetric(10, 9))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(g).color(if sel { p.accent } else { p.text_secondary }));
                            ui.label(egui::RichText::new(title).color(p.text_primary));
                        });
                    })
                    .response
                    .interact(egui::Sense::click());
                if r.clicked() {
                    self.page = pg;
                }
            }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                if ui.button(format!("{}  {}", glyph::INSTALL, tr(l, "Trình cài đặt / Gỡ", "Installer / Uninstall"))).clicked() {
                    let _ = win32::open_sib_exe("novasetup.exe", None);
                }
                ui.label(egui::RichText::new("v0.1.0 · NovaShell").size(11.0).color(p.text_muted));
            });
        });

        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(p.bg_panel).inner_margin(egui::Margin::same(16))).show(ctx, |ui| {
            match self.page {
                Page::Hub => self.draw_hub(ui),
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

fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("NovaHub")
            .with_inner_size([1060.0, 680.0])
            .with_min_inner_size([740.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native("NovaHub", opts, Box::new(|cc| Ok(Box::new(NovaHub::new(cc)))))
}
