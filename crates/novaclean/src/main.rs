#![windows_subsystem = "windows"]
//! NovaClean — interactive squarified Treemap disk analyzer & safe Windows cache cleaner.

mod cleaner;
mod scanner;

use cleaner::CleanTarget;
use eframe::egui;
use novashell_common::{
    AppConfig, Palette, apply_novashell_style, configure_fonts,
    config::tr,
    icons::glyph,
    theme::{accent_button, card_frame, draw_progress_bar, format_bytes, group_frame, hairline, nav_item, pill_badge},
    win32,
};
use scanner::{DiskNode, ScanProgress, ScanResult};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Analyzer,
    Cleaner,
}

struct NovaClean {
    cfg: AppConfig,
    pal: Palette,
    page: Page,
    drives: Vec<win32::DriveInfo>,
    selected_drive: usize,
    scan_res: Arc<Mutex<Option<Result<ScanResult, String>>>>,
    scan_prog: Option<Arc<ScanProgress>>,
    scanning: bool,
    current_path: String,
    show_largest: bool,
    targets: Vec<CleanTarget>,
    cleaning_msg: Option<String>,
    scanning_clean: bool,
    clean_rx: Arc<Mutex<Option<Vec<CleanTarget>>>>,
}

impl NovaClean {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let cfg = AppConfig::load();
        let pal = Palette::from_config(&cfg);
        configure_fonts(&cc.egui_ctx);
        apply_novashell_style(&cc.egui_ctx, &pal);
        if let Some(h) = win32::extract_hwnd_from_cc(cc) {
            win32::apply_dwm_backdrop(h, !pal.is_light, cfg.enable_mica_backdrop);
        }
        let targets = cleaner::default_targets();
        let mut me = Self {
            cfg,
            pal,
            page: Page::Analyzer,
            drives: win32::list_drives(),
            selected_drive: 0,
            scan_res: Arc::new(Mutex::new(None)),
            scan_prog: None,
            scanning: false,
            current_path: String::new(),
            show_largest: false,
            targets,
            cleaning_msg: None,
            scanning_clean: false,
            clean_rx: Arc::new(Mutex::new(None)),
        };
        me.start_clean_scan(&cc.egui_ctx);
        me
    }

    fn start_drive_scan(&mut self, ctx: &egui::Context) {
        let Some(d) = self.drives.get(self.selected_drive).cloned() else { return };
        let prog = Arc::new(ScanProgress::default());
        self.scan_prog = Some(prog.clone());
        self.scanning = true;
        *self.scan_res.lock().unwrap() = None;
        self.current_path = d.root.clone();
        let slot = self.scan_res.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let res = scanner::scan_drive(d.letter, &d.fs_name, prog);
            *slot.lock().unwrap() = Some(res);
            ctx.request_repaint();
        });
    }

    fn start_clean_scan(&mut self, ctx: &egui::Context) {
        self.scanning_clean = true;
        let mut t = self.targets.clone();
        let slot = self.clean_rx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            cleaner::scan_targets(&mut t);
            *slot.lock().unwrap() = Some(t);
            ctx.request_repaint();
        });
    }

    fn draw_analyzer(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.pal;
        let l = self.cfg.lang;

        // Drive cards row
        ui.horizontal_wrapped(|ui| {
            for (i, d) in self.drives.iter().enumerate() {
                let sel = i == self.selected_drive;
                let used = d.total_bytes.saturating_sub(d.free_bytes);
                let frac = used as f32 / d.total_bytes.max(1) as f32;
                let r = egui::Frame::NONE
                    .fill(if sel { p.accent_soft } else { p.bg_card })
                    .stroke(egui::Stroke::new(1.0_f32, if sel { p.accent } else { p.border }))
                    .corner_radius(p.radius_md as u8)
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_width(195.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(glyph::DRIVE).size(16.0).color(p.accent));
                            let lbl = if d.label.is_empty() { tr(l, "Ổ đĩa", "Drive") } else { &d.label };
                            ui.label(egui::RichText::new(format!("{lbl} ({}:)", d.letter)).strong().color(p.text_primary));
                        });
                        ui.add_space(4.0);
                        draw_progress_bar(ui, &p, frac, if frac > 0.88 { p.danger } else { p.accent }, 6.0);
                        ui.add_space(2.0);
                        ui.label(
                            egui::RichText::new(format!("{} {} / {}", format_bytes(d.free_bytes), tr(l, "trống", "free"), format_bytes(d.total_bytes)))
                                .size(11.0)
                                .color(p.text_muted),
                        );
                    })
                    .response
                    .interact(egui::Sense::click());
                if r.clicked() {
                    self.selected_drive = i;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !self.scanning {
                    if accent_button(ui, &p, &format!("{}  {}", glyph::SEARCH, tr(l, "Phân tích ổ đĩa", "Analyze Drive"))).clicked() {
                        self.start_drive_scan(ctx);
                    }
                } else if let Some(prog) = &self.scan_prog {
                    let n = prog.scanned_items.load(std::sync::atomic::Ordering::Relaxed);
                    let b = prog.scanned_bytes.load(std::sync::atomic::Ordering::Relaxed);
                    ui.label(egui::RichText::new(format!("{} {n} · {}", tr(l, "Đang quét", "Scanning"), format_bytes(b))).color(p.accent));
                    ctx.request_repaint_after(Duration::from_millis(120));
                }
            });
        });

        ui.add_space(8.0);
        let guard = self.scan_res.lock().unwrap();
        if let Some(Ok(res)) = guard.as_ref() {
            if self.scanning && self.scan_prog.as_ref().is_some_and(|pr| pr.done.load(std::sync::atomic::Ordering::Relaxed)) {
                self.scanning = false;
            }
            let node = scanner::find_node(&res.root, &self.current_path).clone();
            let mut next_path: Option<String> = None;

            // Header bar with breadcrumbs & scan stats
            card_frame(&p).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if !node.path.eq_ignore_ascii_case(&res.root.path) {
                        if ui.button(format!("{} {}", glyph::UP, tr(l, "Lên", "Up"))).clicked() {
                            if let Some(parent) = std::path::Path::new(&node.path).parent() {
                                next_path = Some(parent.to_string_lossy().to_string());
                            }
                        }
                    }
                    ui.label(egui::RichText::new(&node.path).strong().color(p.text_primary));
                    ui.label(egui::RichText::new(format!("— {} ({} {})", format_bytes(node.size), node.file_count, tr(l, "tệp", "files"))).color(p.text_secondary));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mode = if res.used_mft { "NTFS MFT" } else { "Parallel FS" };
                        pill_badge(ui, &format!("{mode} · {} ms", res.elapsed_ms), p.accent_soft, p.accent);
                    });
                });
            });
            ui.add_space(8.0);

            // Split: Squarified Treemap (left) + Top Children / Largest Files (right)
            let avail = ui.available_size();
            let map_w = (avail.x * 0.62).max(340.0);
            ui.horizontal(|ui| {
                // Interactive Treemap
                card_frame(&p).show(ui, |ui| {
                    let sz = egui::vec2(map_w - 24.0, (avail.y - 34.0).max(260.0));
                    ui.set_min_size(sz);
                    ui.set_max_size(sz);
                    let rect = egui::Rect::from_min_size(ui.available_rect_before_wrap().min, sz);
                    let items: Vec<&DiskNode> = node.children.iter().filter(|c| c.size > 0).take(36).collect();
                    let mut cells = Vec::new();
                    squarify_layout(&items, rect, node.size.max(1), &mut cells);
                    let palette_colors = if p.is_light {
                        [
                            egui::Color32::from_rgb(59, 130, 246),
                            egui::Color32::from_rgb(16, 152, 118),
                            egui::Color32::from_rgb(100, 116, 139),
                            egui::Color32::from_rgb(202, 138, 4),
                            egui::Color32::from_rgb(99, 102, 241),
                            egui::Color32::from_rgb(217, 119, 6),
                        ]
                    } else {
                        [
                            egui::Color32::from_rgb(58, 98, 158),
                            egui::Color32::from_rgb(48, 126, 106),
                            egui::Color32::from_rgb(82, 92, 124),
                            egui::Color32::from_rgb(154, 118, 56),
                            egui::Color32::from_rgb(56, 118, 146),
                            egui::Color32::from_rgb(138, 82, 98),
                        ]
                    };
                    for (idx, (cell_rect, child)) in cells.into_iter().enumerate() {
                        let inner = cell_rect.shrink(1.5);
                        if inner.width() < 3.0 || inner.height() < 3.0 {
                            continue;
                        }
                        let resp = ui.allocate_rect(inner, egui::Sense::click());
                        let base = palette_colors[idx % palette_colors.len()];
                        let fill = if resp.hovered() {
                            base
                        } else {
                            color32_alpha(base, if p.is_light { 195 } else { 155 })
                        };
                        ui.painter().rect_filled(inner, 4.0, fill);
                        ui.painter().rect_stroke(inner, 4.0, egui::Stroke::new(1.0_f32, p.bg_window), egui::StrokeKind::Inside);

                        if inner.width() > 54.0 && inner.height() > 26.0 {
                            let tc = if p.is_light { egui::Color32::WHITE } else { egui::Color32::from_rgb(248, 250, 252) };
                            let clip = ui.painter().with_clip_rect(inner.shrink(4.0));
                            clip.text(
                                inner.left_top() + egui::vec2(6.0, 5.0),
                                egui::Align2::LEFT_TOP,
                                &child.name,
                                egui::FontId::proportional(12.0),
                                tc,
                            );
                            if inner.height() > 42.0 {
                                clip.text(
                                    inner.left_top() + egui::vec2(6.0, 21.0),
                                    egui::Align2::LEFT_TOP,
                                    format_bytes(child.size),
                                    egui::FontId::proportional(10.5),
                                    color32_alpha(tc, 210),
                                );
                            }
                        }
                        let pct = child.size as f64 / node.size.max(1) as f64 * 100.0;
                        let tip = format!("{}\n{} ({pct:.1}%)", child.path, format_bytes(child.size));
                        let resp = resp.on_hover_text(tip);
                        if resp.clicked() && child.is_dir {
                            next_path = Some(child.path.clone());
                        }
                        if resp.secondary_clicked() {
                            let _ = win32::open_sib_exe("novafiles.exe", Some(&format!("\"{}\"", child.path)));
                        }
                    }
                });

                // Right column: Breakdown list / Top largest files
                card_frame(&p).show(ui, |ui| {
                    let sz = egui::vec2((ui.available_width() - 24.0).max(200.0), (avail.y - 34.0).max(260.0));
                    ui.set_min_size(sz);
                    ui.set_max_size(sz);
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.show_largest, false, tr(l, "Thư mục", "Folders"));
                        ui.selectable_value(&mut self.show_largest, true, tr(l, "Tệp lớn nhất", "Largest files"));
                    });
                    ui.separator();
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        if self.show_largest {
                            let max_sz = res.largest_files.first().map(|f| f.size).unwrap_or(1).max(1);
                            for f in &res.largest_files {
                                let frac = f.size as f32 / max_sz as f32;
                                let r = ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(glyph::FILE).color(p.chart_d));
                                    ui.add(egui::Label::new(egui::RichText::new(&f.name).color(p.text_primary)).truncate());
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(egui::RichText::new(format_bytes(f.size)).size(12.0).color(p.text_secondary));
                                    });
                                }).response.on_hover_text(&f.path);
                                draw_progress_bar(ui, &p, frac, p.chart_d, 4.0);
                                ui.add_space(4.0);
                                if r.clicked() {
                                    let _ = win32::open_sib_exe("novafiles.exe", Some(&format!("\"{}\"", f.path)));
                                }
                            }
                        } else {
                            for c in node.children.iter().take(60) {
                                let frac = c.size as f32 / node.size.max(1) as f32;
                                let r = ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(if c.is_dir { glyph::FOLDER } else { glyph::FILE }).color(if c.is_dir { p.accent } else { p.text_muted }));
                                    ui.add(egui::Label::new(egui::RichText::new(&c.name).color(p.text_primary)).truncate());
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(egui::RichText::new(format_bytes(c.size)).size(12.0).color(p.text_secondary));
                                    });
                                }).response.interact(egui::Sense::click());
                                draw_progress_bar(ui, &p, frac, if c.is_dir { p.accent } else { p.chart_c }, 4.0);
                                ui.add_space(4.0);
                                if r.clicked() && c.is_dir {
                                    next_path = Some(c.path.clone());
                                }
                            }
                        }
                    });
                });
            });
            drop(guard);
            if let Some(np) = next_path {
                self.current_path = np;
            }
        } else if let Some(Err(e)) = guard.as_ref() {
            self.scanning = false;
            ui.label(egui::RichText::new(e).color(p.danger));
        } else {
            drop(guard);
            ui.add_space(60.0);
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new(glyph::DRIVE).size(48.0).color(p.accent));
                ui.add_space(8.0);
                ui.label(egui::RichText::new(tr(l, "Chọn ổ đĩa ở trên rồi bấm \"Phân tích ổ đĩa\" để xem bản đồ Treemap dung lượng.", "Pick a drive above and click \"Analyze Drive\" for an interactive Treemap.")).color(p.text_secondary));
            });
        }
    }

    fn draw_cleaner(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.pal;
        let l = self.cfg.lang;
        if let Some(new_t) = self.clean_rx.lock().unwrap().take() {
            self.targets = new_t;
            self.scanning_clean = false;
        }
        let total_sel: u64 = self.targets.iter().filter(|t| t.selected).map(|t| t.bytes).sum();

        card_frame(&p).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(format!("{} {}", tr(l, "Có thể giải phóng:", "Reclaimable:"), format_bytes(total_sel))).size(18.0).strong().color(p.accent));
                    if let Some(msg) = &self.cleaning_msg {
                        ui.label(egui::RichText::new(msg).color(p.success));
                    } else {
                        ui.label(egui::RichText::new(tr(l, "An toàn: không xóa tài liệu cá nhân hay mật khẩu trình duyệt.", "Safe: never touches personal documents or saved browser logins.")).size(12.0).color(p.text_muted));
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if accent_button(ui, &p, &format!("{}  {}", glyph::CLEAN, tr(l, "Dọn ngay", "Clean Selected"))).clicked() {
                        let (freed, count, skipped) = cleaner::clean_selected(&self.targets);
                        self.cleaning_msg = Some(format!(
                            "{} {} {} ({count} {}, {skipped} {})",
                            glyph::CHECK,
                            tr(l, "Đã dọn", "Freed"),
                            format_bytes(freed),
                            tr(l, "tệp", "files"),
                            tr(l, "đang mở/bỏ qua", "in use/skipped"),
                        ));
                        self.start_clean_scan(ctx);
                    }
                    if ui.add_enabled(!self.scanning_clean, egui::Button::new(format!("{}  {}", glyph::REFRESH, tr(l, "Quét lại", "Rescan")))).clicked() {
                        self.start_clean_scan(ctx);
                    }
                });
            });
        });

        ui.add_space(10.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            group_frame(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let len = self.targets.len();
                for (i, t) in self.targets.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut t.selected, "");
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(t.title(l)).strong().color(p.text_primary));
                            ui.label(egui::RichText::new(t.desc(l)).size(11.5).color(p.text_muted));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(format_bytes(t.bytes)).monospace().size(13.0).strong().color(if t.bytes > 100 * 1024 * 1024 { p.warning } else { p.text_secondary }));
                            ui.label(egui::RichText::new(format!("{} {}  ·  ", t.file_count, tr(l, "mục", "items"))).monospace().size(11.0).color(p.text_muted));
                        });
                    });
                    if i + 1 < len {
                        hairline(ui, &p);
                    }
                }
            });
        });
    }
}

fn color32_alpha(c: egui::Color32, a: u8) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// Simple slice-and-dice / balanced split treemap layout.
fn squarify_layout<'a>(items: &[&'a DiskNode], rect: egui::Rect, total: u64, out: &mut Vec<(egui::Rect, &'a DiskNode)>) {
    if items.is_empty() || rect.width() < 2.0 || rect.height() < 2.0 {
        return;
    }
    if items.len() == 1 {
        out.push((rect, items[0]));
        return;
    }
    let half = total / 2;
    let mut acc = 0u64;
    let mut split = 1usize;
    for (i, it) in items.iter().enumerate() {
        acc += it.size;
        if acc >= half || i + 1 == items.len() - 1 {
            split = (i + 1).min(items.len() - 1);
            break;
        }
    }
    let left_sum: u64 = items[..split].iter().map(|i| i.size).sum();
    let right_sum = total.saturating_sub(left_sum).max(1);
    let frac = (left_sum as f32 / total.max(1) as f32).clamp(0.05, 0.95);
    let (r1, r2) = if rect.width() >= rect.height() {
        let mid = rect.left() + rect.width() * frac;
        (
            egui::Rect::from_min_max(rect.min, egui::pos2(mid, rect.bottom())),
            egui::Rect::from_min_max(egui::pos2(mid, rect.top()), rect.max),
        )
    } else {
        let mid = rect.top() + rect.height() * frac;
        (
            egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), mid)),
            egui::Rect::from_min_max(egui::pos2(rect.left(), mid), rect.max),
        )
    };
    squarify_layout(&items[..split], r1, left_sum.max(1), out);
    squarify_layout(&items[split..], r2, right_sum, out);
}

impl eframe::App for NovaClean {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(c) = self.cfg.poll_reload() {
            self.pal = Palette::from_config(&c);
            apply_novashell_style(ctx, &self.pal);
            self.cfg = c;
        }
        let p = self.pal;
        let l = self.cfg.lang;

        egui::SidePanel::left("nav").resizable(false).exact_width(196.0).frame(egui::Frame::NONE.fill(p.bg_window).inner_margin(egui::Margin::same(12))).show(ctx, |ui| {
            ui.label(egui::RichText::new("NovaClean").size(16.0).strong().color(p.text_primary));
            ui.add_space(12.0);
            for (pg, g, name) in [
                (Page::Analyzer, glyph::DRIVE, tr(l, "Phân tích ổ đĩa", "Disk Analyzer")),
                (Page::Cleaner, glyph::TRASH, tr(l, "Dọn rác nhanh", "Quick Cleaner")),
            ] {
                if nav_item(ui, &p, g, name, self.page == pg).clicked() {
                    self.page = pg;
                }
            }
        });

        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(p.bg_panel).inner_margin(egui::Margin::same(14))).show(ctx, |ui| {
            match self.page {
                Page::Analyzer => self.draw_analyzer(ui, ctx),
                Page::Cleaner => self.draw_cleaner(ui, ctx),
            }
        });
    }
}

fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("NovaClean")
            .with_inner_size([1120.0, 720.0])
            .with_min_inner_size([760.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native("NovaClean", opts, Box::new(|cc| Ok(Box::new(NovaClean::new(cc)))))
}
