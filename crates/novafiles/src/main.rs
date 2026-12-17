#![windows_subsystem = "windows"]
//! NovaFiles — tabbed file manager with sidebar, breadcrumbs, grid/list views, preview pane and ZIP tools.

mod ops;

use eframe::egui;
use novashell_common::{
    AppConfig, Palette, apply_novashell_style, configure_fonts,
    config::tr,
    icons::glyph,
    native_icon::{self, IconCache},
    theme::{draw_progress_bar, format_bytes, pill_badge},
    win32,
};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

#[derive(Clone)]
struct Item {
    name: String,
    lower: String,
    path: PathBuf,
    dir: bool,
    size: u64,
    modified: Option<SystemTime>,
    ext: String,
    hidden: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum SortBy {
    Name,
    Size,
    Modified,
    Kind,
}

#[derive(Clone, Copy, PartialEq)]
enum View {
    List,
    Grid,
}

struct Tab {
    path: PathBuf,
    items: Vec<Item>,
    back: Vec<PathBuf>,
    fwd: Vec<PathBuf>,
    selected: Vec<usize>,
    anchor: Option<usize>,
    filter: String,
    error: Option<String>,
}

impl Tab {
    fn new(path: PathBuf) -> Self {
        let mut t = Self { path, items: vec![], back: vec![], fwd: vec![], selected: vec![], anchor: None, filter: String::new(), error: None };
        t.reload();
        t
    }

    fn title(&self) -> String {
        self.path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| self.path.to_string_lossy().to_string())
    }

    fn reload(&mut self) {
        self.selected.clear();
        self.anchor = None;
        match std::fs::read_dir(&self.path) {
            Ok(rd) => {
                self.error = None;
                self.items = rd
                    .flatten()
                    .filter_map(|e| {
                        let md = e.metadata().ok()?;
                        let name = e.file_name().to_string_lossy().to_string();
                        use std::os::windows::fs::MetadataExt;
                        let hidden = md.file_attributes() & 0x2 != 0 || md.file_attributes() & 0x4 != 0;
                        let ext = Path::new(&name).extension().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
                        Some(Item { lower: name.to_lowercase(), name, path: e.path(), dir: md.is_dir(), size: md.len(), modified: md.modified().ok(), ext, hidden })
                    })
                    .collect();
            }
            Err(e) => {
                self.items.clear();
                self.error = Some(e.to_string());
            }
        }
    }

    fn navigate(&mut self, p: PathBuf) {
        if p != self.path {
            self.back.push(std::mem::replace(&mut self.path, p));
            self.fwd.clear();
            self.filter.clear();
            self.reload();
        }
    }
}

struct Clip {
    paths: Vec<PathBuf>,
    cut: bool,
}

#[derive(Default)]
struct Preview {
    path: PathBuf,
    tex: Option<egui::TextureHandle>,
    text: Option<String>,
    dims: Option<(u32, u32)>,
}

struct NovaFiles {
    cfg: AppConfig,
    pal: Palette,
    tabs: Vec<Tab>,
    cur: usize,
    sort: SortBy,
    asc: bool,
    view: View,
    show_hidden: bool,
    show_preview: bool,
    editing_path: Option<String>,
    renaming: Option<(PathBuf, String)>,
    new_folder: Option<String>,
    clip: Option<Clip>,
    status: Arc<Mutex<String>>,
    icons: IconCache,
    preview: Preview,
    drives: Vec<win32::DriveInfo>,
}

fn known_folder(env: &str, sub: &str) -> Option<PathBuf> {
    std::env::var_os(env).map(|p| PathBuf::from(p).join(sub)).filter(|p| p.exists())
}

impl NovaFiles {
    fn new(cc: &eframe::CreationContext<'_>, start: PathBuf) -> Self {
        let cfg = AppConfig::load();
        let pal = Palette::from_config(&cfg);
        configure_fonts(&cc.egui_ctx);
        apply_novashell_style(&cc.egui_ctx, &pal);
        if let Some(h) = win32::extract_hwnd_from_cc(cc) {
            win32::apply_dwm_backdrop(h, !pal.is_light, cfg.enable_mica_backdrop);
        }
        Self {
            cfg,
            pal,
            tabs: vec![Tab::new(start)],
            cur: 0,
            sort: SortBy::Name,
            asc: true,
            view: View::List,
            show_hidden: false,
            show_preview: true,
            editing_path: None,
            renaming: None,
            new_folder: None,
            clip: None,
            status: Arc::new(Mutex::new(String::new())),
            icons: IconCache::default(),
            preview: Preview::default(),
            drives: win32::list_drives(),
        }
    }

    fn tab(&mut self) -> &mut Tab {
        &mut self.tabs[self.cur]
    }

    fn visible_items(&self) -> Vec<usize> {
        let t = &self.tabs[self.cur];
        let f = t.filter.to_lowercase();
        let mut idx: Vec<usize> = (0..t.items.len())
            .filter(|&i| (self.show_hidden || !t.items[i].hidden) && (f.is_empty() || t.items[i].lower.contains(&f)))
            .collect();
        let items = &t.items;
        idx.sort_by(|&a, &b| {
            let (x, y) = (&items[a], &items[b]);
            let dirs = y.dir.cmp(&x.dir);
            if dirs != std::cmp::Ordering::Equal {
                return dirs;
            }
            let o = match self.sort {
                SortBy::Name => natural_cmp(&x.lower, &y.lower),
                SortBy::Size => x.size.cmp(&y.size),
                SortBy::Modified => x.modified.cmp(&y.modified),
                SortBy::Kind => x.ext.cmp(&y.ext).then_with(|| x.lower.cmp(&y.lower)),
            };
            if self.asc { o } else { o.reverse() }
        });
        idx
    }

    fn open_item(&mut self, i: usize) {
        let it = self.tabs[self.cur].items[i].clone();
        if it.dir {
            self.tab().navigate(it.path);
        } else if it.ext == "zip" {
            self.set_status(format!("{} {}", glyph::ZIP, it.name));
            let _ = win32::open_shell(&it.path.to_string_lossy(), None, false);
        } else if let Err(e) = win32::open_shell(&it.path.to_string_lossy(), None, false) {
            self.set_status(e);
        }
    }

    fn set_status(&self, s: impl Into<String>) {
        *self.status.lock().unwrap() = s.into();
    }

    fn selected_paths(&self) -> Vec<PathBuf> {
        let t = &self.tabs[self.cur];
        t.selected.iter().filter_map(|&i| t.items.get(i).map(|x| x.path.clone())).collect()
    }

    fn icon_for(&self, ctx: &egui::Context, it: &Item) -> Option<egui::TextureHandle> {
        if it.dir {
            return self.icons.get(ctx, "<dir>", || native_icon::file_icon(&it.path.to_string_lossy(), false));
        }
        if matches!(it.ext.as_str(), "exe" | "lnk" | "ico" | "url" | "appref-ms") {
            let p = it.path.to_string_lossy().to_string();
            return self.icons.get(ctx, &p, || native_icon::file_icon(&p, false));
        }
        let key = format!(".{}", it.ext);
        self.icons.get(ctx, &key, || native_icon::file_icon(&format!("x{key}"), true))
    }

    fn load_preview(&mut self, ctx: &egui::Context, it: &Item) {
        if self.preview.path == it.path {
            return;
        }
        self.preview = Preview { path: it.path.clone(), ..Default::default() };
        if it.dir || it.size > 64 * 1024 * 1024 {
            return;
        }
        if matches!(it.ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp" | "ico") {
            if let Ok(img) = image::open(&it.path) {
                self.preview.dims = Some((img.width(), img.height()));
                let thumb = img.thumbnail(512, 512).to_rgba8();
                let ci = egui::ColorImage::from_rgba_unmultiplied([thumb.width() as usize, thumb.height() as usize], thumb.as_raw());
                self.preview.tex = Some(ctx.load_texture("preview", ci, egui::TextureOptions::LINEAR));
            }
        } else if is_text_ext(&it.ext) {
            if let Ok(bytes) = std::fs::read(&it.path) {
                let n = bytes.len().min(12_000);
                self.preview.text = Some(String::from_utf8_lossy(&bytes[..n]).to_string());
            }
        }
    }

    fn paste(&mut self) {
        let Some(clip) = self.clip.take() else { return };
        let keep = (!clip.cut).then(|| clip_clone(&clip));
        let dest = self.tabs[self.cur].path.clone();
        let status = self.status.clone();
        let cut = clip.cut;
        std::thread::spawn(move || {
            let r = ops::transfer(&clip.paths, &dest, cut, |done, total| {
                *status.lock().unwrap() = format!("{} {done}/{total}…", if cut { "Moving" } else { "Copying" });
            });
            *status.lock().unwrap() = match r {
                Ok(n) => format!("{} {n} item(s)", glyph::CHECK),
                Err(e) => e,
            };
        });
        self.clip = keep;
    }
}

fn clip_clone(c: &Clip) -> Clip {
    Clip { paths: c.paths.clone(), cut: c.cut }
}

fn is_text_ext(e: &str) -> bool {
    matches!(e, "txt" | "md" | "rs" | "toml" | "json" | "js" | "ts" | "tsx" | "jsx" | "py" | "c" | "h" | "cpp" | "hpp" | "cs" | "go" | "java" | "kt" | "lua" | "ini" | "cfg" | "log" | "xml" | "html" | "css" | "yml" | "yaml" | "bat" | "ps1" | "sh" | "csv" | "sql")
}

/// Natural ordering: "file2" < "file10".
fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut ai, mut bi) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (ai.peek().copied(), bi.peek().copied()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, _) => return std::cmp::Ordering::Less,
            (_, None) => return std::cmp::Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let na: String = std::iter::from_fn(|| ai.next_if(|c| c.is_ascii_digit())).collect();
                let nb: String = std::iter::from_fn(|| bi.next_if(|c| c.is_ascii_digit())).collect();
                let o = na.trim_start_matches('0').len().cmp(&nb.trim_start_matches('0').len()).then_with(|| na.trim_start_matches('0').cmp(nb.trim_start_matches('0')));
                if o != std::cmp::Ordering::Equal {
                    return o;
                }
            }
            (Some(x), Some(y)) => {
                if x != y {
                    return x.cmp(&y);
                }
                ai.next();
                bi.next();
            }
        }
    }
}

fn fmt_time(t: Option<SystemTime>) -> String {
    let Some(t) = t else { return String::new() };
    let secs = t.duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let tz = unsafe {
        let mut tzi: windows_sys::Win32::System::Time::TIME_ZONE_INFORMATION = std::mem::zeroed();
        windows_sys::Win32::System::Time::GetTimeZoneInformation(&mut tzi);
        -(tzi.Bias as i64) * 60
    };
    let s = secs + tz;
    let days = s.div_euclid(86400);
    let rem = s.rem_euclid(86400);
    // civil-from-days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{d:02}/{m:02}/{y} {:02}:{:02}", rem / 3600, (rem % 3600) / 60)
}

impl eframe::App for NovaFiles {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(c) = self.cfg.poll_reload() {
            self.pal = Palette::from_config(&c);
            apply_novashell_style(ctx, &self.pal);
            self.cfg = c;
        }
        let p = self.pal;
        let l = self.cfg.lang;
        let typing = ctx.memory(|m| m.focused().is_some());

        // ---------- Keyboard shortcuts ----------
        ctx.input_mut(|i| {
            if i.consume_key(egui::Modifiers::CTRL, egui::Key::T) {
                let path = self.tabs[self.cur].path.clone();
                self.tabs.push(Tab::new(path));
                self.cur = self.tabs.len() - 1;
            }
            if i.consume_key(egui::Modifiers::CTRL, egui::Key::W) && self.tabs.len() > 1 {
                self.tabs.remove(self.cur);
                self.cur = self.cur.min(self.tabs.len() - 1);
            }
            if i.consume_key(egui::Modifiers::CTRL, egui::Key::L) {
                self.editing_path = Some(self.tabs[self.cur].path.to_string_lossy().to_string());
            }
            if i.consume_key(egui::Modifiers::NONE, egui::Key::F5) {
                self.tabs[self.cur].reload();
                self.drives = win32::list_drives();
            }
            if i.consume_key(egui::Modifiers::ALT, egui::Key::ArrowLeft) || i.pointer.button_pressed(egui::PointerButton::Extra1) {
                let t = &mut self.tabs[self.cur];
                if let Some(b) = t.back.pop() {
                    t.fwd.push(std::mem::replace(&mut t.path, b));
                    t.reload();
                }
            }
            if i.consume_key(egui::Modifiers::ALT, egui::Key::ArrowRight) || i.pointer.button_pressed(egui::PointerButton::Extra2) {
                let t = &mut self.tabs[self.cur];
                if let Some(f) = t.fwd.pop() {
                    t.back.push(std::mem::replace(&mut t.path, f));
                    t.reload();
                }
            }
        });
        if !typing {
            let vis = self.visible_items();
            let (bs, enter, del, f2, copy, cut, paste, all, up, down) = ctx.input(|i| {
                (
                    i.key_pressed(egui::Key::Backspace),
                    i.key_pressed(egui::Key::Enter),
                    i.key_pressed(egui::Key::Delete),
                    i.key_pressed(egui::Key::F2),
                    i.modifiers.ctrl && i.key_pressed(egui::Key::C),
                    i.modifiers.ctrl && i.key_pressed(egui::Key::X),
                    i.modifiers.ctrl && i.key_pressed(egui::Key::V),
                    i.modifiers.ctrl && i.key_pressed(egui::Key::A),
                    i.key_pressed(egui::Key::ArrowUp),
                    i.key_pressed(egui::Key::ArrowDown),
                )
            });
            // copy/cut/paste events (egui maps Ctrl+C/X/V to events)
            let ev = ctx.input(|i| i.events.clone());
            let copy = copy || ev.iter().any(|e| matches!(e, egui::Event::Copy));
            let cut = cut || ev.iter().any(|e| matches!(e, egui::Event::Cut));
            let paste = paste || ev.iter().any(|e| matches!(e, egui::Event::Paste(_)));
            if bs {
                let t = self.tab();
                if let Some(parent) = t.path.parent().map(Path::to_path_buf) {
                    t.navigate(parent);
                }
            }
            if enter {
                if let Some(&i) = self.tabs[self.cur].selected.first() {
                    self.open_item(i);
                }
            }
            if del {
                let paths = self.selected_paths();
                for path in &paths {
                    if let Err(e) = win32::move_to_recycle_bin(path) {
                        self.set_status(e);
                    }
                }
                self.tab().reload();
            }
            if f2 {
                if let Some(path) = self.selected_paths().first() {
                    self.renaming = Some((path.clone(), path.file_name().unwrap_or_default().to_string_lossy().to_string()));
                }
            }
            if copy || cut {
                let paths = self.selected_paths();
                if !paths.is_empty() {
                    self.set_status(format!("{} {} item(s)", if cut { glyph::CUT } else { glyph::COPY }, paths.len()));
                    self.clip = Some(Clip { paths, cut });
                }
            }
            if paste {
                self.paste();
            }
            if all {
                self.tab().selected = vis.clone();
            }
            if (up || down) && !vis.is_empty() {
                let t = &mut self.tabs[self.cur];
                let pos = t.selected.last().and_then(|s| vis.iter().position(|v| v == s));
                let np = match (pos, down) {
                    (None, _) => 0,
                    (Some(x), true) => (x + 1).min(vis.len() - 1),
                    (Some(x), false) => x.saturating_sub(1),
                };
                t.selected = vec![vis[np]];
                t.anchor = Some(np);
            }
        }

        // ---------- Tab strip + toolbar ----------
        egui::TopBottomPanel::top("tabs").frame(egui::Frame::NONE.fill(p.bg_window).inner_margin(egui::Margin { left: 8, right: 8, top: 6, bottom: 0 })).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let mut close = None;
                for (i, t) in self.tabs.iter().enumerate() {
                    let sel = i == self.cur;
                    let r = egui::Frame::NONE
                        .fill(if sel { p.bg_panel } else { egui::Color32::TRANSPARENT })
                        .corner_radius(egui::CornerRadius { nw: p.radius_md as u8, ne: p.radius_md as u8, sw: 0, se: 0 })
                        .inner_margin(egui::Margin::symmetric(12, 7))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(glyph::FOLDER).color(if sel { p.accent } else { p.text_muted }));
                                ui.label(egui::RichText::new(truncate(&t.title(), 22)).color(if sel { p.text_primary } else { p.text_secondary }));
                                if self.tabs.len() > 1 && ui.add(egui::Button::new(egui::RichText::new(glyph::CLOSE).size(9.0)).frame(false)).clicked() {
                                    close = Some(i);
                                }
                            });
                        })
                        .response
                        .interact(egui::Sense::click());
                    if r.clicked() {
                        self.cur = i;
                    }
                    if r.middle_clicked() && self.tabs.len() > 1 {
                        close = Some(i);
                    }
                }
                if ui.add(egui::Button::new(egui::RichText::new("+").size(16.0)).frame(false)).on_hover_text("Ctrl+T").clicked() {
                    let path = self.tabs[self.cur].path.clone();
                    self.tabs.push(Tab::new(path));
                    self.cur = self.tabs.len() - 1;
                }
                if let Some(i) = close {
                    self.tabs.remove(i);
                    self.cur = self.cur.min(self.tabs.len() - 1);
                }
            });
        });

        egui::TopBottomPanel::top("toolbar").frame(egui::Frame::NONE.fill(p.bg_panel).inner_margin(egui::Margin::symmetric(10, 8))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                let t = &self.tabs[self.cur];
                let (can_back, can_fwd) = (!t.back.is_empty(), !t.fwd.is_empty());
                let nav = |ui: &mut egui::Ui, g: &str, en: bool| ui.add_enabled(en, egui::Button::new(egui::RichText::new(g).size(14.0)).frame(false));
                if nav(ui, glyph::BACK, can_back).clicked() {
                    let t = self.tab();
                    if let Some(b) = t.back.pop() {
                        t.fwd.push(std::mem::replace(&mut t.path, b));
                        t.reload();
                    }
                }
                if nav(ui, glyph::FORWARD, can_fwd).clicked() {
                    let t = self.tab();
                    if let Some(f) = t.fwd.pop() {
                        t.back.push(std::mem::replace(&mut t.path, f));
                        t.reload();
                    }
                }
                if nav(ui, glyph::UP, self.tabs[self.cur].path.parent().is_some()).clicked() {
                    let t = self.tab();
                    if let Some(parent) = t.path.parent().map(Path::to_path_buf) {
                        t.navigate(parent);
                    }
                }
                if nav(ui, glyph::REFRESH, true).clicked() {
                    self.tab().reload();
                }

                // Breadcrumb / editable path
                let search_w = 220.0;
                let path_w = (ui.available_width() - search_w - 12.0).max(120.0);
                egui::Frame::NONE.fill(p.bg_input).stroke(egui::Stroke::new(1.0_f32, p.border)).corner_radius(p.radius_sm as u8).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
                    ui.set_width(path_w - 16.0);
                    if let Some(edit) = &mut self.editing_path {
                        let r = ui.add(egui::TextEdit::singleline(edit).frame(false).desired_width(f32::INFINITY));
                        r.request_focus();
                        if r.lost_focus() {
                            let target = PathBuf::from(edit.trim());
                            let go = ui.input(|i| i.key_pressed(egui::Key::Enter));
                            self.editing_path = None;
                            if go && target.is_dir() {
                                self.tab().navigate(target);
                            }
                        }
                    } else {
                        let path = self.tabs[self.cur].path.clone();
                        let mut acc = PathBuf::new();
                        let mut target = None;
                        let r = ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            for (n, comp) in path.components().enumerate() {
                                acc.push(comp.as_os_str());
                                if matches!(comp, std::path::Component::RootDir) {
                                    continue;
                                }
                                if n > 0 {
                                    ui.label(egui::RichText::new("›").color(p.text_muted));
                                }
                                let label = comp.as_os_str().to_string_lossy().to_string();
                                let mut tgt = acc.clone();
                                if label.ends_with(':') {
                                    tgt.push("\\");
                                }
                                if ui.add(egui::Button::new(egui::RichText::new(label).color(p.text_primary)).frame(false)).clicked() {
                                    target = Some(tgt);
                                }
                            }
                            ui.allocate_space(ui.available_size());
                        });
                        if r.response.interact(egui::Sense::click()).clicked() && target.is_none() {
                            self.editing_path = Some(path.to_string_lossy().to_string());
                        }
                        if let Some(t) = target {
                            self.tab().navigate(t);
                        }
                    }
                });

                egui::Frame::NONE.fill(p.bg_input).stroke(egui::Stroke::new(1.0_f32, p.border)).corner_radius(p.radius_sm as u8).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
                    ui.set_width(search_w - 16.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(glyph::SEARCH).color(p.text_muted));
                        let hint = tr(l, "Lọc thư mục này", "Filter this folder");
                        ui.add(egui::TextEdit::singleline(&mut self.tabs[self.cur].filter).hint_text(hint).frame(false).desired_width(f32::INFINITY));
                    });
                });
            });

            ui.add_space(4.0);
            novashell_common::theme::hairline(ui, &p);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let btn = |ui: &mut egui::Ui, g: &str, t: &str| ui.add(egui::Button::new(format!("{g}  {t}")).frame(false));
                if btn(ui, glyph::NEW_FOLDER, tr(l, "Thư mục mới", "New folder")).clicked() {
                    self.new_folder = Some(tr(l, "Thư mục mới", "New folder").to_string());
                }
                let has_sel = !self.tabs[self.cur].selected.is_empty();
                if ui.add_enabled(has_sel, egui::Button::new(format!("{}  {}", glyph::COPY, tr(l, "Sao chép", "Copy"))).frame(false)).clicked() {
                    self.clip = Some(Clip { paths: self.selected_paths(), cut: false });
                }
                if ui.add_enabled(has_sel, egui::Button::new(format!("{}  {}", glyph::CUT, tr(l, "Cắt", "Cut"))).frame(false)).clicked() {
                    self.clip = Some(Clip { paths: self.selected_paths(), cut: true });
                }
                if ui.add_enabled(self.clip.is_some(), egui::Button::new(format!("{}  {}", glyph::PASTE, tr(l, "Dán", "Paste"))).frame(false)).clicked() {
                    self.paste();
                }
                if ui.add_enabled(has_sel, egui::Button::new(format!("{}  {}", glyph::TRASH, tr(l, "Xóa", "Delete"))).frame(false)).clicked() {
                    for path in self.selected_paths() {
                        let _ = win32::move_to_recycle_bin(&path);
                    }
                    self.tab().reload();
                }
                if ui.add_enabled(has_sel, egui::Button::new(format!("{}  ZIP", glyph::ZIP)).frame(false)).clicked() {
                    let paths = self.selected_paths();
                    let dest = self.tabs[self.cur].path.clone();
                    let status = self.status.clone();
                    std::thread::spawn(move || {
                        *status.lock().unwrap() = match ops::compress_zip(&paths, &dest) {
                            Ok(p) => format!("{} {}", glyph::CHECK, p.display()),
                            Err(e) => e,
                        };
                    });
                }
                if btn(ui, glyph::TERMINAL, "Terminal").clicked() {
                    let dir = self.tabs[self.cur].path.to_string_lossy().to_string();
                    if win32::open_shell("wt.exe", Some(&format!("-d \"{dir}\"")), false).is_err() {
                        let _ = win32::open_shell("powershell.exe", Some(&format!("-NoExit -Command Set-Location -LiteralPath '{dir}'")), false);
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.toggle_value(&mut self.show_preview, glyph::PICTURES).on_hover_text(tr(l, "Khung xem trước", "Preview pane"));
                    ui.toggle_value(&mut self.show_hidden, glyph::EYE).on_hover_text(tr(l, "Hiện tệp ẩn", "Show hidden"));
                    ui.selectable_value(&mut self.view, View::Grid, glyph::GRID);
                    ui.selectable_value(&mut self.view, View::List, glyph::LIST);
                });
            });
        });

        // ---------- Status bar ----------
        egui::TopBottomPanel::bottom("status").frame(egui::Frame::NONE.fill(p.bg_window).inner_margin(egui::Margin::symmetric(12, 5))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                let t = &self.tabs[self.cur];
                let n = t.items.len();
                let sel_size: u64 = t.selected.iter().filter_map(|&i| t.items.get(i)).filter(|x| !x.dir).map(|x| x.size).sum();
                ui.label(egui::RichText::new(format!("{n} {}", tr(l, "mục", "items"))).color(p.text_secondary).size(12.0));
                if !t.selected.is_empty() {
                    ui.label(egui::RichText::new(format!("· {} {} · {}", t.selected.len(), tr(l, "đã chọn", "selected"), format_bytes(sel_size))).color(p.accent).size(12.0));
                }
                let st = self.status.lock().unwrap().clone();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(st).color(p.text_muted).size(12.0));
                });
            });
        });

        // ---------- Sidebar ----------
        egui::SidePanel::left("sidebar").resizable(true).default_width(210.0).frame(egui::Frame::NONE.fill(p.bg_window).inner_margin(egui::Margin::same(10))).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.label(egui::RichText::new(tr(l, "TRUY CẬP NHANH", "QUICK ACCESS")).size(11.0).color(p.text_muted).strong());
                let quick: Vec<(&str, &str, Option<PathBuf>)> = vec![
                    (glyph::HOME, tr(l, "Trang chủ", "Home"), std::env::var_os("USERPROFILE").map(PathBuf::from)),
                    (glyph::DESKTOP, tr(l, "Màn hình", "Desktop"), known_folder("USERPROFILE", "Desktop")),
                    (glyph::DOWNLOADS, tr(l, "Tải xuống", "Downloads"), known_folder("USERPROFILE", "Downloads")),
                    (glyph::DOCUMENTS, tr(l, "Tài liệu", "Documents"), known_folder("USERPROFILE", "Documents")),
                    (glyph::PICTURES, tr(l, "Hình ảnh", "Pictures"), known_folder("USERPROFILE", "Pictures")),
                    (glyph::MUSIC, tr(l, "Nhạc", "Music"), known_folder("USERPROFILE", "Music")),
                    (glyph::VIDEOS, "Video", known_folder("USERPROFILE", "Videos")),
                ];
                let cur_path = self.tabs[self.cur].path.clone();
                for (g, name, path) in quick {
                    let Some(path) = path else { continue };
                    let sel = cur_path == path;
                    if side_item(ui, &p, g, name, sel).clicked() {
                        self.tab().navigate(path);
                    }
                }
                ui.add_space(10.0);
                ui.label(egui::RichText::new(tr(l, "Ổ ĐĨA", "DRIVES")).size(11.0).color(p.text_muted).strong());
                for d in self.drives.clone() {
                    let used = d.total_bytes - d.free_bytes;
                    let frac = used as f32 / d.total_bytes.max(1) as f32;
                    let label = if d.label.is_empty() { format!("{}:", d.letter) } else { format!("{} ({}:)", d.label, d.letter) };
                    let r = egui::Frame::NONE
                        .fill(if cur_path.starts_with(&d.root) { p.accent_soft } else { egui::Color32::TRANSPARENT })
                        .corner_radius(p.radius_sm as u8)
                        .inner_margin(egui::Margin::symmetric(8, 6))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(glyph::DRIVE).color(p.accent));
                                ui.label(egui::RichText::new(label).color(p.text_primary));
                            });
                            draw_progress_bar(ui, &p, frac, if frac > 0.9 { p.danger } else { p.accent }, 5.0);
                            ui.label(egui::RichText::new(format!("{} {} / {}", format_bytes(d.free_bytes), tr(l, "trống", "free"), format_bytes(d.total_bytes))).size(10.5).color(p.text_muted));
                        })
                        .response
                        .interact(egui::Sense::click());
                    if r.clicked() {
                        self.tab().navigate(PathBuf::from(&d.root));
                    }
                }
            });
        });

        // ---------- Preview pane ----------
        let sel_item = {
            let t = &self.tabs[self.cur];
            t.selected.last().and_then(|&i| t.items.get(i)).cloned()
        };
        if self.show_preview {
            egui::SidePanel::right("preview").resizable(true).default_width(280.0).frame(egui::Frame::NONE.fill(p.bg_window).inner_margin(egui::Margin::same(12))).show(ctx, |ui| {
                match &sel_item {
                    None => {
                        ui.add_space(60.0);
                        ui.vertical_centered(|ui| {
                            ui.label(egui::RichText::new(glyph::FILE).size(42.0).color(p.text_muted));
                            ui.label(egui::RichText::new(tr(l, "Chọn một tệp để xem trước", "Select a file to preview")).color(p.text_muted));
                        });
                    }
                    Some(it) => {
                        self.load_preview(ctx, it);
                        ui.vertical_centered(|ui| {
                            if let Some(tex) = &self.preview.tex {
                                let max = ui.available_width();
                                let s = tex.size_vec2();
                                let scale = (max / s.x).min(260.0 / s.y).min(1.0);
                                ui.add(egui::Image::new(tex).fit_to_exact_size(s * scale).corner_radius(p.radius_md as u8));
                            } else if let Some(tex) = self.icon_for(ctx, it) {
                                ui.add(egui::Image::new(&tex).fit_to_exact_size(egui::vec2(64.0, 64.0)));
                            }
                            ui.add_space(6.0);
                            ui.label(egui::RichText::new(&it.name).size(15.0).strong().color(p.text_primary));
                        });
                        ui.separator();
                        let row = |ui: &mut egui::Ui, k: &str, v: String| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(k).color(p.text_muted));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(egui::RichText::new(v).color(p.text_primary)));
                            });
                        };
                        row(ui, tr(l, "Loại", "Type"), if it.dir { tr(l, "Thư mục", "Folder").into() } else { it.ext.to_uppercase() });
                        if !it.dir {
                            row(ui, tr(l, "Kích thước", "Size"), format_bytes(it.size));
                        }
                        row(ui, tr(l, "Sửa đổi", "Modified"), fmt_time(it.modified));
                        if let Some((w, h)) = self.preview.dims {
                            row(ui, tr(l, "Độ phân giải", "Dimensions"), format!("{w} × {h}"));
                        }
                        if let Some(text) = &self.preview.text {
                            ui.add_space(6.0);
                            egui::Frame::NONE.fill(p.bg_input).corner_radius(p.radius_sm as u8).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                                egui::ScrollArea::both().max_height(ui.available_height()).show(ui, |ui| {
                                    ui.label(egui::RichText::new(text).monospace().size(11.5).color(p.text_secondary));
                                });
                            });
                        }
                    }
                }
            });
        }

        // ---------- Main file area ----------
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(p.bg_panel).inner_margin(egui::Margin::same(8))).show(ctx, |ui| {
            if let Some(err) = self.tabs[self.cur].error.clone() {
                ui.vertical_centered(|ui| {
                    ui.add_space(60.0);
                    ui.label(egui::RichText::new(glyph::SHIELD).size(40.0).color(p.danger));
                    ui.label(egui::RichText::new(err).color(p.text_secondary));
                });
                return;
            }
            let vis = self.visible_items();
            let mut clicked: Option<(usize, egui::Modifiers)> = None;
            let mut dbl: Option<usize> = None;
            let mut ctx_action: Option<(usize, &'static str)> = None;
            let mods = ui.input(|i| i.modifiers);

            if self.view == View::List {
                // Header
                ui.horizontal(|ui| {
                    let w = ui.available_width();
                    let cols = [(SortBy::Name, tr(l, "Tên", "Name"), w * 0.5), (SortBy::Modified, tr(l, "Ngày sửa", "Modified"), w * 0.22), (SortBy::Kind, tr(l, "Loại", "Type"), w * 0.12), (SortBy::Size, tr(l, "Kích thước", "Size"), w * 0.13)];
                    for (s, name, cw) in cols {
                        let arrow = if self.sort == s { if self.asc { " ▲" } else { " ▼" } } else { "" };
                        let r = ui.add_sized([cw, 22.0], egui::Button::new(egui::RichText::new(format!("{name}{arrow}")).size(12.0).color(p.text_muted)).frame(false));
                        if r.clicked() {
                            if self.sort == s { self.asc = !self.asc } else { self.sort = s; self.asc = true; }
                        }
                    }
                });
                ui.separator();
                let row_h = 28.0;
                egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, row_h, vis.len(), |ui, range| {
                    for vi in range {
                        let i = vis[vi];
                        let it = self.tabs[self.cur].items[i].clone();
                        let sel = self.tabs[self.cur].selected.contains(&i);
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), row_h), egui::Sense::click());
                        let painter = ui.painter();
                        if sel {
                            painter.rect_filled(rect, p.radius_sm, p.accent_soft);
                            painter.rect_filled(egui::Rect::from_min_size(rect.min + egui::vec2(0.0, 6.0), egui::vec2(3.0, row_h - 12.0)), 2.0, p.accent);
                        } else if resp.hovered() {
                            painter.rect_filled(rect, p.radius_sm, p.bg_card_hover);
                        }
                        let w = rect.width();
                        let icon_r = egui::Rect::from_min_size(rect.min + egui::vec2(8.0, 5.0), egui::vec2(18.0, 18.0));
                        if let Some(tex) = self.icon_for(ctx, &it) {
                            painter.image(tex.id(), icon_r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), if it.hidden { egui::Color32::from_white_alpha(120) } else { egui::Color32::WHITE });
                        }
                        let font = egui::FontId::proportional(13.0);
                        let tc = if it.hidden { p.text_muted } else { p.text_primary };
                        let clip = |x0: f32, x1: f32| egui::Rect::from_min_max(egui::pos2(rect.left() + x0, rect.top()), egui::pos2(rect.left() + x1, rect.bottom()));
                        painter.with_clip_rect(clip(32.0, w * 0.5 - 6.0)).text(egui::pos2(rect.left() + 32.0, rect.center().y), egui::Align2::LEFT_CENTER, &it.name, font.clone(), tc);
                        painter.text(egui::pos2(rect.left() + w * 0.5 + 8.0, rect.center().y), egui::Align2::LEFT_CENTER, fmt_time(it.modified), egui::FontId::monospace(11.5), p.text_secondary);
                        let kind = if it.dir { tr(l, "Thư mục", "Folder").to_string() } else { it.ext.to_uppercase() };
                        painter.text(egui::pos2(rect.left() + w * 0.72 + 8.0, rect.center().y), egui::Align2::LEFT_CENTER, kind, egui::FontId::proportional(11.5), p.text_muted);
                        if !it.dir {
                            painter.text(egui::pos2(rect.right() - 10.0, rect.center().y), egui::Align2::RIGHT_CENTER, format_bytes(it.size), egui::FontId::monospace(11.5), p.text_secondary);
                        }
                        handle_item_resp(&resp, i, mods, &mut clicked, &mut dbl, &mut ctx_action, l);
                    }
                });
            } else {
                let cell = egui::vec2(104.0, 104.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                        for &i in &vis {
                            let it = self.tabs[self.cur].items[i].clone();
                            let sel = self.tabs[self.cur].selected.contains(&i);
                            let (rect, resp) = ui.allocate_exact_size(cell, egui::Sense::click());
                            let painter = ui.painter();
                            let hov = ctx.animate_bool(resp.id, resp.hovered());
                            painter.rect_filled(rect, p.radius_md, if sel { p.accent_soft } else { p.bg_card_hover.gamma_multiply(hov) });
                            if sel {
                                painter.rect_stroke(rect, p.radius_md, egui::Stroke::new(1.0_f32, p.accent), egui::StrokeKind::Inside);
                            }
                            let ir = egui::Rect::from_center_size(rect.center() - egui::vec2(0.0, 14.0 + 2.0 * hov), egui::vec2(48.0, 48.0));
                            if let Some(tex) = self.icon_for(ctx, &it) {
                                painter.image(tex.id(), ir, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
                            }
                            let galley = painter.layout(truncate(&it.name, 28), egui::FontId::proportional(12.0), p.text_primary, cell.x - 10.0);
                            let gpos = egui::pos2(rect.center().x - galley.size().x / 2.0, rect.bottom() - 36.0);
                            painter.with_clip_rect(rect).galley(gpos, galley, p.text_primary);
                            handle_item_resp(&resp.on_hover_text(&it.name), i, mods, &mut clicked, &mut dbl, &mut ctx_action, l);
                        }
                    });
                });
            }

            // Empty-space click clears selection
            if ui.interact(ui.max_rect(), egui::Id::new("bg"), egui::Sense::click()).clicked() && clicked.is_none() {
                self.tab().selected.clear();
            }

            if let Some((i, m)) = clicked {
                let t = &mut self.tabs[self.cur];
                let vpos = vis.iter().position(|&v| v == i);
                if m.ctrl {
                    if let Some(pos) = t.selected.iter().position(|&s| s == i) { t.selected.remove(pos); } else { t.selected.push(i); }
                    t.anchor = vpos;
                } else if m.shift && t.anchor.is_some() && vpos.is_some() {
                    let (a, b) = (t.anchor.unwrap(), vpos.unwrap());
                    t.selected = vis[a.min(b)..=a.max(b)].to_vec();
                } else {
                    t.selected = vec![i];
                    t.anchor = vpos;
                }
            }
            if let Some(i) = dbl {
                self.open_item(i);
            }
            if let Some((i, act)) = ctx_action {
                let it = self.tabs[self.cur].items[i].clone();
                if !self.tabs[self.cur].selected.contains(&i) {
                    self.tab().selected = vec![i];
                }
                match act {
                    "open" => self.open_item(i),
                    "admin" => { let _ = win32::open_shell(&it.path.to_string_lossy(), None, true); }
                    "tab" if it.dir => { self.tabs.push(Tab::new(it.path.clone())); }
                    "copy" => self.clip = Some(Clip { paths: self.selected_paths(), cut: false }),
                    "cut" => self.clip = Some(Clip { paths: self.selected_paths(), cut: true }),
                    "path" => ctx.copy_text(it.path.to_string_lossy().to_string()),
                    "rename" => self.renaming = Some((it.path.clone(), it.name.clone())),
                    "delete" => {
                        for path in self.selected_paths() { let _ = win32::move_to_recycle_bin(&path); }
                        self.tab().reload();
                    }
                    "zip" => {
                        let paths = self.selected_paths();
                        let dest = self.tabs[self.cur].path.clone();
                        let status = self.status.clone();
                        std::thread::spawn(move || {
                            *status.lock().unwrap() = match ops::compress_zip(&paths, &dest) { Ok(p) => format!("{} {}", glyph::CHECK, p.display()), Err(e) => e };
                        });
                    }
                    "extract" => {
                        let status = self.status.clone();
                        std::thread::spawn(move || {
                            *status.lock().unwrap() = match ops::extract_zip(&it.path) { Ok(p) => format!("{} {}", glyph::CHECK, p.display()), Err(e) => e };
                        });
                    }
                    _ => {}
                }
            }
        });

        // ---------- Dialogs ----------
        let mut done_rename = None;
        if let Some((path, name)) = &mut self.renaming {
            egui::Window::new(tr(l, "Đổi tên", "Rename")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                let r = ui.add(egui::TextEdit::singleline(name).desired_width(320.0));
                r.request_focus();
                ui.horizontal(|ui| {
                    if novashell_common::theme::accent_button(ui, &p, "OK").clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        done_rename = Some(Some((path.clone(), path.with_file_name(name.trim()))));
                    }
                    if ui.button(tr(l, "Hủy", "Cancel")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        done_rename = Some(None);
                    }
                });
            });
        }
        if let Some(r) = done_rename {
            self.renaming = None;
            if let Some((from, to)) = r {
                if let Err(e) = std::fs::rename(&from, &to) { self.set_status(e.to_string()); }
                self.tab().reload();
            }
        }
        let mut done_nf = None;
        if let Some(name) = &mut self.new_folder {
            egui::Window::new(tr(l, "Thư mục mới", "New folder")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.add(egui::TextEdit::singleline(name).desired_width(320.0)).request_focus();
                ui.horizontal(|ui| {
                    if novashell_common::theme::accent_button(ui, &p, tr(l, "Tạo", "Create")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        done_nf = Some(Some(name.trim().to_string()));
                    }
                    if ui.button(tr(l, "Hủy", "Cancel")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        done_nf = Some(None);
                    }
                });
            });
        }
        if let Some(r) = done_nf {
            self.new_folder = None;
            if let Some(n) = r {
                let path = self.tabs[self.cur].path.join(n);
                if let Err(e) = std::fs::create_dir(&path) { self.set_status(e.to_string()); }
                self.tab().reload();
            }
        }

        // Pick up results of background ops
        let st = self.status.lock().unwrap().clone();
        if st.starts_with(glyph::CHECK) && !st.ends_with('\u{200B}') {
            *self.status.lock().unwrap() = format!("{st}\u{200B}");
            self.tab().reload();
        }
        if st.contains('…') {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
        }
        let _ = pill_badge;
    }
}

fn handle_item_resp(resp: &egui::Response, i: usize, mods: egui::Modifiers, clicked: &mut Option<(usize, egui::Modifiers)>, dbl: &mut Option<usize>, ctx_action: &mut Option<(usize, &'static str)>, l: novashell_common::Lang) {
    if resp.double_clicked() {
        *dbl = Some(i);
    } else if resp.clicked() {
        *clicked = Some((i, mods));
    }
    resp.context_menu(|ui| {
        let items: [(&str, &str, &'static str); 10] = [
            (glyph::PLAY, tr(l, "Mở", "Open"), "open"),
            (glyph::SHIELD, tr(l, "Chạy với quyền admin", "Run as administrator"), "admin"),
            (glyph::FOLDER, tr(l, "Mở trong tab mới", "Open in new tab"), "tab"),
            (glyph::COPY, tr(l, "Sao chép", "Copy"), "copy"),
            (glyph::CUT, tr(l, "Cắt", "Cut"), "cut"),
            (glyph::DOCUMENTS, tr(l, "Sao chép đường dẫn", "Copy path"), "path"),
            (glyph::RENAME, tr(l, "Đổi tên", "Rename"), "rename"),
            (glyph::ZIP, tr(l, "Nén thành ZIP", "Compress to ZIP"), "zip"),
            (glyph::ZIP, tr(l, "Giải nén tại đây", "Extract here"), "extract"),
            (glyph::TRASH, tr(l, "Xóa vào Thùng rác", "Move to Recycle Bin"), "delete"),
        ];
        for (g, t, a) in items {
            if ui.button(format!("{g}   {t}")).clicked() {
                *ctx_action = Some((i, a));
                ui.close_menu();
            }
        }
    });
}

fn side_item(ui: &mut egui::Ui, p: &Palette, g: &str, name: &str, sel: bool) -> egui::Response {
    egui::Frame::NONE
        .fill(if sel { p.accent_soft } else { egui::Color32::TRANSPARENT })
        .corner_radius(p.radius_sm as u8)
        .inner_margin(egui::Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(g).color(if sel { p.accent } else { p.text_secondary }));
                ui.label(egui::RichText::new(name).color(p.text_primary));
            });
        })
        .response
        .interact(egui::Sense::click())
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { format!("{}…", s.chars().take(n - 1).collect::<String>()) }
}

fn main() -> eframe::Result<()> {
    let start = std::env::args()
        .nth(1)
        .map(|a| PathBuf::from(a.trim_matches('"')))
        .filter(|p| p.exists())
        .map(|p| if p.is_file() { p.parent().map(Path::to_path_buf).unwrap_or(p) } else { p })
        .or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("C:\\"));
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("NovaFiles").with_inner_size([1180.0, 720.0]).with_min_inner_size([720.0, 420.0]),
        ..Default::default()
    };
    eframe::run_native("NovaFiles", opts, Box::new(move |cc| Ok(Box::new(NovaFiles::new(cc, start)))))
}
