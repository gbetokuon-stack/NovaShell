#![windows_subsystem = "windows"]
//! NovaTask — task manager: processes (sort/filter/kill/efficiency mode), live performance charts, startup apps.

mod startup;

use eframe::egui;
use novashell_common::{
    AppConfig, Palette, apply_novashell_style, configure_fonts,
    config::tr,
    icons::glyph,
    native_icon::{self, IconCache},
    theme::{card_frame, draw_progress_bar, draw_sparkline, format_bytes},
    win32,
};
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};
use sysinfo::{Networks, Pid, ProcessesToUpdate, System};

const HISTORY: usize = 90;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Processes,
    Performance,
    Startup,
}

#[derive(Clone, Copy, PartialEq)]
enum Col {
    Name,
    Pid,
    Cpu,
    Mem,
    Disk,
}

#[derive(Clone)]
struct Row {
    pid: u32,
    name: String,
    exe: String,
    cpu: f32,
    mem: u64,
    disk: u64,
    count: usize,
    pids: Vec<u32>,
}

struct NovaTask {
    cfg: AppConfig,
    pal: Palette,
    page: Page,
    sys: System,
    nets: Networks,
    last: Instant,
    rows: Vec<Row>,
    sort: Col,
    asc: bool,
    filter: String,
    group: bool,
    selected: Option<u32>,
    cpu_hist: VecDeque<f32>,
    core_hist: Vec<VecDeque<f32>>,
    mem_hist: VecDeque<f32>,
    net_rx: VecDeque<f32>,
    net_tx: VecDeque<f32>,
    disk_hist: VecDeque<f32>,
    icons: IconCache,
    startup: Vec<startup::StartupItem>,
    toast: Option<(String, Instant)>,
    confirm_kill: Option<Row>,
    paused: bool,
}

fn push(h: &mut VecDeque<f32>, v: f32) {
    if h.len() >= HISTORY {
        h.pop_front();
    }
    h.push_back(v);
}

impl NovaTask {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let cfg = AppConfig::load();
        let pal = Palette::from_config(&cfg);
        configure_fonts(&cc.egui_ctx);
        apply_novashell_style(&cc.egui_ctx, &pal);
        if let Some(h) = win32::extract_hwnd_from_cc(cc) {
            win32::apply_dwm_backdrop(h, !pal.is_light, cfg.enable_mica_backdrop);
        }
        let mut sys = System::new();
        sys.refresh_cpu_list(sysinfo::CpuRefreshKind::nothing());
        let cores = sys.cpus().len();
        Self {
            cfg,
            pal,
            page: Page::Processes,
            sys,
            nets: Networks::new_with_refreshed_list(),
            last: Instant::now() - Duration::from_secs(5),
            rows: vec![],
            sort: Col::Cpu,
            asc: false,
            filter: String::new(),
            group: true,
            selected: None,
            cpu_hist: VecDeque::new(),
            core_hist: vec![VecDeque::new(); cores],
            mem_hist: VecDeque::new(),
            net_rx: VecDeque::new(),
            net_tx: VecDeque::new(),
            disk_hist: VecDeque::new(),
            icons: IconCache::default(),
            startup: startup::list(),
            toast: None,
            confirm_kill: None,
            paused: false,
        }
    }

    fn sample(&mut self) {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        self.sys.refresh_processes(ProcessesToUpdate::All, true);
        self.nets.refresh(true);

        push(&mut self.cpu_hist, self.sys.global_cpu_usage());
        for (i, c) in self.sys.cpus().iter().enumerate() {
            if let Some(h) = self.core_hist.get_mut(i) {
                push(h, c.cpu_usage());
            }
        }
        push(&mut self.mem_hist, self.sys.used_memory() as f32 / self.sys.total_memory().max(1) as f32 * 100.0);
        let (rx, tx) = self.nets.iter().fold((0u64, 0u64), |a, (_, n)| (a.0 + n.received(), a.1 + n.transmitted()));
        push(&mut self.net_rx, rx as f32);
        push(&mut self.net_tx, tx as f32);

        let ncpu = self.sys.cpus().len().max(1) as f32;
        let mut disk_total = 0u64;
        let mut map: HashMap<String, Row> = HashMap::new();
        let mut flat = Vec::new();
        for (pid, p) in self.sys.processes() {
            let name = p.name().to_string_lossy().to_string();
            let du = p.disk_usage();
            let disk = du.read_bytes + du.written_bytes;
            disk_total += disk;
            let row = Row {
                pid: pid.as_u32(),
                name: name.clone(),
                exe: p.exe().map(|e| e.to_string_lossy().to_string()).unwrap_or_default(),
                cpu: p.cpu_usage() / ncpu,
                mem: p.memory(),
                disk,
                count: 1,
                pids: vec![pid.as_u32()],
            };
            if self.group {
                map.entry(name.to_lowercase())
                    .and_modify(|r| {
                        r.cpu += row.cpu;
                        r.mem += row.mem;
                        r.disk += row.disk;
                        r.count += 1;
                        r.pids.push(row.pid);
                        if r.exe.is_empty() {
                            r.exe = row.exe.clone();
                        }
                    })
                    .or_insert(row);
            } else {
                flat.push(row);
            }
        }
        push(&mut self.disk_hist, disk_total as f32);
        self.rows = if self.group { map.into_values().collect() } else { flat };
        self.last = Instant::now();
    }

    fn sorted_rows(&self) -> Vec<Row> {
        let f = self.filter.to_lowercase();
        let mut v: Vec<Row> = self.rows.iter().filter(|r| f.is_empty() || r.name.to_lowercase().contains(&f) || r.pid.to_string() == f).cloned().collect();
        v.sort_by(|a, b| {
            let o = match self.sort {
                Col::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                Col::Pid => a.pid.cmp(&b.pid),
                Col::Cpu => a.cpu.partial_cmp(&b.cpu).unwrap_or(std::cmp::Ordering::Equal),
                Col::Mem => a.mem.cmp(&b.mem),
                Col::Disk => a.disk.cmp(&b.disk),
            };
            if self.asc { o } else { o.reverse() }
        });
        v
    }

    fn kill(&mut self, row: &Row) {
        let mut ok = 0;
        for pid in &row.pids {
            if let Some(p) = self.sys.process(Pid::from_u32(*pid)) {
                if p.kill() {
                    ok += 1;
                }
            }
        }
        self.toast(format!("{} {} ({ok}/{})", glyph::CHECK, row.name, row.pids.len()));
        self.last = Instant::now() - Duration::from_secs(5);
    }

    fn toast(&mut self, s: String) {
        self.toast = Some((s, Instant::now()));
    }

    fn page_processes(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.pal;
        let l = self.cfg.lang;
        ui.horizontal(|ui| {
            egui::Frame::NONE.fill(p.bg_input).stroke(egui::Stroke::new(1.0_f32, p.border)).corner_radius(p.radius_sm as u8).inner_margin(egui::Margin::symmetric(8, 5)).show(ui, |ui| {
                ui.set_width(260.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(glyph::SEARCH).color(p.text_muted));
                    ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text(tr(l, "Tìm tiến trình hoặc PID", "Find process or PID")).frame(false).desired_width(f32::INFINITY));
                });
            });
            if ui.checkbox(&mut self.group, tr(l, "Gộp theo tên", "Group by name")).changed() {
                self.sample();
            }
            ui.checkbox(&mut self.paused, tr(l, "Tạm dừng", "Pause"));
            let sel = self.selected.and_then(|pid| self.rows.iter().find(|r| r.pid == pid).cloned());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let end = egui::Button::new(egui::RichText::new(format!("{}  {}", glyph::CLOSE, tr(l, "Kết thúc", "End task"))).color(egui::Color32::WHITE)).fill(p.danger);
                if ui.add_enabled(sel.is_some(), end).clicked() {
                    self.confirm_kill = sel.clone();
                }
                if ui.add_enabled(sel.is_some(), egui::Button::new(format!("{}  {}", glyph::SPARKLE, tr(l, "Chế độ tiết kiệm", "Efficiency mode")))).on_hover_text(tr(l, "Giảm ưu tiên CPU (EcoQoS)", "Lower CPU priority (EcoQoS)")).clicked() {
                    if let Some(r) = &sel {
                        let n = r.pids.iter().filter(|&&pid| win32::set_process_efficiency_mode(pid, true).is_ok()).count();
                        self.toast(format!("{} EcoQoS: {} ({n}/{})", glyph::CHECK, r.name, r.pids.len()));
                    }
                }
                if ui.add_enabled(sel.as_ref().is_some_and(|r| !r.exe.is_empty()), egui::Button::new(format!("{}  {}", glyph::FOLDER, tr(l, "Mở vị trí", "Open location")))).clicked() {
                    if let Some(r) = &sel {
                        let _ = win32::open_sib_exe("novafiles.exe", Some(&format!("\"{}\"", r.exe)));
                    }
                }
            });
        });
        ui.add_space(6.0);

        let rows = self.sorted_rows();
        let w = ui.available_width();
        let cols = [(Col::Name, tr(l, "Tên", "Name"), w * 0.40), (Col::Pid, "PID", w * 0.10), (Col::Cpu, "CPU", w * 0.16), (Col::Mem, tr(l, "Bộ nhớ", "Memory"), w * 0.17), (Col::Disk, tr(l, "Đĩa", "Disk"), w * 0.15)];
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (c, name, cw) in cols {
                let arrow = if self.sort == c { if self.asc { " ▲" } else { " ▼" } } else { "" };
                if ui.add_sized([cw, 24.0], egui::Button::new(egui::RichText::new(format!("{name}{arrow}")).size(12.0).color(p.text_muted).strong()).frame(false)).clicked() {
                    if self.sort == c { self.asc = !self.asc } else { self.sort = c; self.asc = c == Col::Name; }
                }
            }
        });
        ui.separator();
        let total_mem = self.sys.total_memory().max(1);
        let row_h = 30.0;
        let mut kill_req = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, row_h, rows.len(), |ui, range| {
            for r in &rows[range] {
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), row_h), egui::Sense::click());
                let painter = ui.painter();
                let sel = self.selected == Some(r.pid);
                if sel {
                    painter.rect_filled(rect, p.radius_sm, p.accent_soft);
                } else if resp.hovered() {
                    painter.rect_filled(rect, p.radius_sm, p.bg_card_hover);
                }
                // heat cells
                let heat = |frac: f32, x0: f32, x1: f32| {
                    let a = (frac.clamp(0.0, 1.0) * 140.0) as u8;
                    if a > 6 {
                        let c = p.warning;
                        painter.rect_filled(egui::Rect::from_min_max(egui::pos2(rect.left() + x0, rect.top() + 2.0), egui::pos2(rect.left() + x1, rect.bottom() - 2.0)), 3.0, egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a / 2));
                    }
                };
                heat(r.cpu / 50.0, w * 0.50, w * 0.66);
                heat(r.mem as f32 / total_mem as f32 * 8.0, w * 0.66, w * 0.83);
                heat(r.disk as f32 / (20.0 * 1024.0 * 1024.0), w * 0.83, w);

                let ir = egui::Rect::from_min_size(rect.min + egui::vec2(8.0, 6.0), egui::vec2(18.0, 18.0));
                let tex = if r.exe.is_empty() { None } else { self.icons.get(ctx, &r.exe, || native_icon::file_icon(&r.exe, false)) };
                match tex {
                    Some(t) => { painter.image(t.id(), ir, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE); }
                    None => { painter.text(ir.center(), egui::Align2::CENTER_CENTER, glyph::APPS, egui::FontId::proportional(13.0), p.text_muted); }
                }
                let name = if r.count > 1 { format!("{} ({})", r.name, r.count) } else { r.name.clone() };
                painter.with_clip_rect(egui::Rect::from_min_max(rect.min, egui::pos2(rect.left() + w * 0.40 - 4.0, rect.bottom()))).text(egui::pos2(rect.left() + 34.0, rect.center().y), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(13.0), p.text_primary);
                let right = |x: f32, s: String, c: egui::Color32| {
                    painter.text(egui::pos2(rect.left() + x - 10.0, rect.center().y), egui::Align2::RIGHT_CENTER, s, egui::FontId::proportional(12.5), c);
                };
                right(w * 0.50, r.pid.to_string(), p.text_muted);
                right(w * 0.66, format!("{:.1}%", r.cpu), if r.cpu > 25.0 { p.warning } else { p.text_secondary });
                right(w * 0.83, format_bytes(r.mem), p.text_secondary);
                right(w, format!("{}/s", format_bytes(r.disk)), p.text_secondary);

                if resp.clicked() {
                    self.selected = Some(r.pid);
                }
                resp.context_menu(|ui| {
                    if ui.button(format!("{}  {}", glyph::CLOSE, tr(l, "Kết thúc tiến trình", "End task"))).clicked() {
                        kill_req = Some(r.clone());
                        ui.close_menu();
                    }
                    if ui.button(format!("{}  {}", glyph::SPARKLE, tr(l, "Chế độ tiết kiệm", "Efficiency mode"))).clicked() {
                        for pid in &r.pids { let _ = win32::set_process_efficiency_mode(*pid, true); }
                        ui.close_menu();
                    }
                    if ui.button(format!("{}  {}", glyph::COPY, tr(l, "Sao chép đường dẫn", "Copy path"))).clicked() {
                        ui.ctx().copy_text(r.exe.clone());
                        ui.close_menu();
                    }
                    if ui.button(format!("{}  {}", glyph::SEARCH, tr(l, "Tìm trên web", "Search online"))).clicked() {
                        let _ = win32::open_shell(&format!("https://www.google.com/search?q={}", r.name), None, false);
                        ui.close_menu();
                    }
                });
            }
        });
        if kill_req.is_some() {
            self.confirm_kill = kill_req;
        }
    }

    fn page_performance(&mut self, ui: &mut egui::Ui) {
        let p = self.pal;
        let l = self.cfg.lang;
        let cpu_brand = self.sys.cpus().first().map(|c| c.brand().trim().to_string()).unwrap_or_default();
        let freq = self.sys.cpus().first().map(|c| c.frequency()).unwrap_or(0);
        let total = self.sys.total_memory();
        let used = self.sys.used_memory();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.columns(2, |cols| {
                let big = |ui: &mut egui::Ui, title: &str, value: String, sub: String, hist: &VecDeque<f32>, max: f32, color: egui::Color32| {
                    card_frame(&p).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(title).size(13.0).color(p.text_secondary).strong());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(egui::RichText::new(value).size(20.0).strong().color(color)));
                        });
                        ui.label(egui::RichText::new(sub).size(11.0).color(p.text_muted));
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 120.0), egui::Sense::hover());
                        let v: Vec<f32> = hist.iter().copied().collect();
                        draw_sparkline(ui.painter(), rect, &v, max, color, &p);
                    });
                };
                let cpu_now = self.cpu_hist.back().copied().unwrap_or(0.0);
                big(&mut cols[0], "CPU", format!("{cpu_now:.0}%"), format!("{cpu_brand} · {:.2} GHz · {} {}", freq as f32 / 1000.0, self.sys.cpus().len(), tr(l, "luồng", "threads")), &self.cpu_hist, 100.0, p.chart_a);
                big(&mut cols[1], tr(l, "Bộ nhớ", "Memory"), format!("{:.0}%", used as f32 / total.max(1) as f32 * 100.0), format!("{} / {}", format_bytes(used), format_bytes(total)), &self.mem_hist, 100.0, p.chart_c);
                let rx = self.net_rx.back().copied().unwrap_or(0.0);
                let tx = self.net_tx.back().copied().unwrap_or(0.0);
                let nmax = self.net_rx.iter().chain(self.net_tx.iter()).copied().fold(64.0 * 1024.0, f32::max);
                big(&mut cols[0], tr(l, "Mạng ↓", "Network ↓"), format!("{}/s", format_bytes(rx as u64)), format!("↑ {}/s", format_bytes(tx as u64)), &self.net_rx, nmax, p.chart_b);
                let dnow = self.disk_hist.back().copied().unwrap_or(0.0);
                let dmax = self.disk_hist.iter().copied().fold(1024.0 * 1024.0, f32::max);
                big(&mut cols[1], tr(l, "Đĩa (I/O)", "Disk (I/O)"), format!("{}/s", format_bytes(dnow as u64)), tr(l, "Tổng đọc + ghi của mọi tiến trình", "Read + write of all processes").into(), &self.disk_hist, dmax, p.chart_d);
            });
            ui.add_space(8.0);
            card_frame(&p).show(ui, |ui| {
                ui.label(egui::RichText::new(tr(l, "Từng lõi CPU", "Per-core CPU")).size(13.0).color(p.text_secondary).strong());
                let n = self.core_hist.len().max(1);
                let per_row = 8usize.min(n);
                let cw = (ui.available_width() - (per_row as f32 - 1.0) * 6.0) / per_row as f32;
                egui::Grid::new("cores").spacing([6.0, 6.0]).show(ui, |ui| {
                    for (i, h) in self.core_hist.iter().enumerate() {
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(cw, 54.0), egui::Sense::hover());
                        let v: Vec<f32> = h.iter().copied().collect();
                        draw_sparkline(ui.painter(), rect, &v, 100.0, p.chart_a, &p);
                        ui.painter().text(rect.left_top() + egui::vec2(5.0, 3.0), egui::Align2::LEFT_TOP, format!("{i}"), egui::FontId::proportional(10.0), p.text_muted);
                        resp.on_hover_text(format!("Core {i}: {:.0}%", v.last().copied().unwrap_or(0.0)));
                        if (i + 1) % per_row == 0 {
                            ui.end_row();
                        }
                    }
                });
            });
            ui.add_space(8.0);
            card_frame(&p).show(ui, |ui| {
                let up = System::uptime();
                ui.label(egui::RichText::new(tr(l, "Hệ thống", "System")).size(13.0).color(p.text_secondary).strong());
                ui.label(format!("{} · {}", System::long_os_version().unwrap_or_default(), System::host_name().unwrap_or_default()));
                ui.label(format!("{}: {}d {}h {}m · {} {}", tr(l, "Thời gian chạy", "Uptime"), up / 86400, (up % 86400) / 3600, (up % 3600) / 60, self.sys.processes().len(), tr(l, "tiến trình", "processes")));
                let swap_t = self.sys.total_swap();
                if swap_t > 0 {
                    ui.horizontal(|ui| {
                        ui.label(format!("Swap {} / {}", format_bytes(self.sys.used_swap()), format_bytes(swap_t)));
                        draw_progress_bar(ui, &p, self.sys.used_swap() as f32 / swap_t as f32, p.chart_d, 6.0);
                    });
                }
            });
        });
    }

    fn page_startup(&mut self, ui: &mut egui::Ui) {
        let p = self.pal;
        let l = self.cfg.lang;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(tr(l, "Ứng dụng khởi động cùng Windows. Tắt sẽ lưu lại để bật lại được.", "Apps that start with Windows. Disabling is reversible.")).color(p.text_secondary));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(format!("{}  {}", glyph::REFRESH, tr(l, "Làm mới", "Refresh"))).clicked() {
                    self.startup = startup::list();
                }
            });
        });
        ui.add_space(6.0);
        let mut changed = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for (i, it) in self.startup.iter().enumerate() {
                card_frame(&p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(&it.name).strong().color(if it.enabled { p.text_primary } else { p.text_muted }));
                            ui.add(egui::Label::new(egui::RichText::new(&it.command).size(11.0).color(p.text_muted)).truncate());
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let mut on = it.enabled;
                            if toggle(ui, &p, &mut on).changed() {
                                changed = Some((i, on));
                            }
                            ui.label(egui::RichText::new(it.scope.label()).size(11.0).color(p.text_muted));
                        });
                    });
                });
                ui.add_space(4.0);
            }
        });
        if let Some((i, on)) = changed {
            let item = self.startup[i].clone();
            match startup::set_enabled(&item, on) {
                Ok(()) => self.toast(format!("{} {}", glyph::CHECK, item.name)),
                Err(e) => self.toast(e),
            }
            self.startup = startup::list();
        }
    }
}

/// iOS-style animated toggle switch.
fn toggle(ui: &mut egui::Ui, p: &Palette, on: &mut bool) -> egui::Response {
    let size = egui::vec2(40.0, 22.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, egui::Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool(resp.id, *on);
    let bg = if *on { p.accent } else { p.bg_input };
    ui.painter().rect(rect, 11.0, bg, egui::Stroke::new(1.0_f32, p.border_strong), egui::StrokeKind::Inside);
    let x = egui::lerp(rect.left() + 11.0..=rect.right() - 11.0, t);
    ui.painter().circle_filled(egui::pos2(x, rect.center().y), 8.0, egui::Color32::WHITE);
    resp
}

impl eframe::App for NovaTask {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(c) = self.cfg.poll_reload() {
            self.pal = Palette::from_config(&c);
            apply_novashell_style(ctx, &self.pal);
            self.cfg = c;
        }
        if !self.paused && self.last.elapsed() > Duration::from_millis(1000) {
            self.sample();
        }
        ctx.request_repaint_after(Duration::from_millis(500));
        let p = self.pal;
        let l = self.cfg.lang;

        egui::SidePanel::left("nav").resizable(false).exact_width(196.0).frame(egui::Frame::NONE.fill(p.bg_window).inner_margin(egui::Margin::same(12))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(glyph::CHART).size(20.0).color(p.accent));
                ui.label(egui::RichText::new("NovaTask").size(18.0).strong().color(p.text_primary));
            });
            ui.add_space(14.0);
            for (pg, g, name) in [(Page::Processes, glyph::LIST, tr(l, "Tiến trình", "Processes")), (Page::Performance, glyph::CHART, tr(l, "Hiệu năng", "Performance")), (Page::Startup, glyph::PLAY, tr(l, "Khởi động", "Startup"))] {
                let sel = self.page == pg;
                let r = egui::Frame::NONE
                    .fill(if sel { p.accent_soft } else { egui::Color32::TRANSPARENT })
                    .corner_radius(p.radius_md as u8)
                    .inner_margin(egui::Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(g).color(if sel { p.accent } else { p.text_secondary }));
                            ui.label(egui::RichText::new(name).color(p.text_primary));
                        });
                    })
                    .response
                    .interact(egui::Sense::click());
                if r.clicked() {
                    self.page = pg;
                }
            }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                let cpu = self.cpu_hist.back().copied().unwrap_or(0.0);
                let mem = self.mem_hist.back().copied().unwrap_or(0.0);
                for (n, v, c) in [("RAM", mem, p.chart_c), ("CPU", cpu, p.chart_a)] {
                    draw_progress_bar(ui, &p, v / 100.0, c, 6.0);
                    ui.label(egui::RichText::new(format!("{n} {v:.0}%")).size(11.0).color(p.text_muted));
                }
            });
        });

        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(p.bg_panel).inner_margin(egui::Margin::same(14))).show(ctx, |ui| match self.page {
            Page::Processes => self.page_processes(ui, ctx),
            Page::Performance => self.page_performance(ui),
            Page::Startup => self.page_startup(ui),
        });

        if let Some(row) = self.confirm_kill.clone() {
            let mut close = false;
            egui::Window::new(tr(l, "Kết thúc tiến trình?", "End process?")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.label(format!("{} — {} {}", row.name, row.pids.len(), tr(l, "tiến trình. Dữ liệu chưa lưu sẽ mất.", "process(es). Unsaved data will be lost.")));
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(egui::RichText::new(tr(l, "Kết thúc", "End task")).color(egui::Color32::WHITE)).fill(p.danger)).clicked() {
                        self.kill(&row);
                        close = true;
                    }
                    if ui.button(tr(l, "Hủy", "Cancel")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        close = true;
                    }
                });
            });
            if close {
                self.confirm_kill = None;
            }
        }

        if let Some((msg, at)) = &self.toast {
            if at.elapsed() > Duration::from_secs(3) {
                self.toast = None;
            } else {
                egui::Area::new(egui::Id::new("toast")).anchor(egui::Align2::CENTER_BOTTOM, [0.0, -20.0]).show(ctx, |ui| {
                    card_frame(&p).show(ui, |ui| ui.label(egui::RichText::new(msg).color(p.text_primary)));
                });
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Delete)) && self.page == Page::Processes && ctx.memory(|m| m.focused().is_none()) {
            self.confirm_kill = self.selected.and_then(|pid| self.rows.iter().find(|r| r.pid == pid).cloned());
        }
    }
}

fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("NovaTask").with_inner_size([1080.0, 700.0]).with_min_inner_size([760.0, 460.0]),
        ..Default::default()
    };
    eframe::run_native("NovaTask", opts, Box::new(|cc| Ok(Box::new(NovaTask::new(cc)))))
}
