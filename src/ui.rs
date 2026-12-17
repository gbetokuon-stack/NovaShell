//! Installer UI window sharing the exact PLUGINS table and install functions as cli.rs.

use crate::{PLUGINS, install, selection};
use eframe::egui;
use winrust_common::{
    AppConfig, Palette, apply_novashell_style, configure_fonts,
    config::tr,
    icons::glyph,
    theme::{accent_button, card_frame, group_frame, hairline, pill_badge},
    win32,
};

struct InstallerUi {
    cfg: AppConfig,
    pal: Palette,
    wanted: Vec<bool>,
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
            wanted,
            log: Vec::new(),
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
            for i in 0..PLUGINS.len() {
                if self.wanted[i] {
                    match install::install_plugin(i) {
                        Ok(m) => self.log.push(format!("UPD {} — {m}", PLUGINS[i].name)),
                        Err(e) => self.log.push(format!("ERR {} — {e}", PLUGINS[i].name)),
                    }
                }
            }
        }
    }
}

impl eframe::App for InstallerUi {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let p = self.pal;
        let l = self.cfg.lang;

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(p.bg_panel).inner_margin(egui::Margin::same(18)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("WinRust Plugin Launcher").size(20.0).strong().color(p.text_primary));
                        ui.label(
                            egui::RichText::new(format!(
                                "{} · {}",
                                tr(l, "Thư mục cài:", "Install dir:"),
                                install::install_dir().display()
                            ))
                            .size(11.5)
                            .color(p.text_muted),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        pill_badge(
                            ui,
                            if win32::is_elevated() { "Admin" } else { "User" },
                            p.bg_card_hover,
                            p.text_secondary,
                        );
                    });
                });
                ui.add_space(12.0);

                group_frame(&p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for (i, pl) in PLUGINS.iter().enumerate() {
                        if i > 0 {
                            hairline(ui, &p);
                        }
                        let is_inst = (pl.installed)();
                        ui.horizontal(|ui| {
                            let mut val = self.wanted[i];
                            let resp = ui
                                .checkbox(&mut val, egui::RichText::new(format!("{}  {}", pl.glyph, pl.name)).strong())
                                .on_hover_text(tr(l, pl.warn_vi, pl.warn_en));
                            if resp.changed() {
                                self.wanted[i] = val;
                                if let Some((dep, dep_val)) = selection::linked(pl.name, val)
                                    && let Some(di) = PLUGINS.iter().position(|x| x.name == dep)
                                {
                                    self.wanted[di] = dep_val;
                                }
                            }
                            ui.label(egui::RichText::new(tr(l, pl.desc_vi, pl.desc_en)).size(11.5).color(p.text_muted));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if is_inst && pl.settings {
                                    let exe = install::install_dir().join("rust-settings.exe");
                                    if ui.small_button(tr(l, "Mở", "Open")).clicked() {
                                        let _ = win32::open_shell(&exe.to_string_lossy(), None, false);
                                    }
                                }
                                if is_inst {
                                    pill_badge(ui, tr(l, "Đã cài", "Installed"), p.accent_soft, p.accent);
                                }
                            });
                        });
                    }
                });
                ui.add_space(10.0);

                ui.horizontal(|ui| {
                    if accent_button(ui, &p, &format!("{}  {}", glyph::INSTALL, tr(l, "Cài đặt / Cập nhật", "Install / Update"))).clicked() {
                        self.apply_plan();
                    }
                    if ui.button(format!("{}  {}", glyph::PLAY, tr(l, "Dùng thử 15p", "Try 15m"))).clicked() {
                        match install::trial(15) {
                            Ok(m) => self.log = vec![m],
                            Err(e) => self.log = vec![format!("ERR {e}")],
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(egui::Button::new(egui::RichText::new(format!("{}  {}", glyph::TRASH, tr(l, "Gỡ tất cả", "Remove all"))).color(p.danger))).clicked() {
                            match install::rollback_all() {
                                Ok(m) => self.log = vec![m],
                                Err(e) => self.log = vec![format!("ERR {e}")],
                            }
                        }
                    });
                });

                if !self.log.is_empty() {
                    ui.add_space(10.0);
                    card_frame(&p).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::ScrollArea::vertical().max_height(130.0).show(ui, |ui| {
                            for line in &self.log {
                                ui.label(egui::RichText::new(line).monospace().size(11.5).color(if line.starts_with("ERR") { p.danger } else { p.success }));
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
            .with_title("WinRust Plugin Launcher")
            .with_inner_size([720.0, 560.0])
            .with_min_inner_size([620.0, 460.0]),
        ..Default::default()
    };
    eframe::run_native("WinRust Plugin Launcher", opts, Box::new(|cc| Ok(Box::new(InstallerUi::new(cc)))))
}
