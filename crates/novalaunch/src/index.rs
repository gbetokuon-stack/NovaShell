//! Background index for NovaLaunch: Start Menu apps + files (NTFS volume table when elevated, folder walk otherwise).

use novashell_common::{AppConfig, ntfs_index, win32};
use rayon::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock, atomic::{AtomicBool, AtomicUsize, Ordering}};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EntryKind {
    App,
    Folder,
    File,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub lower: String,
    pub path: String,
    pub kind: EntryKind,
}

pub struct FileIndex {
    apps: RwLock<Vec<Entry>>,
    files: RwLock<Vec<Entry>>,
    count: AtomicUsize,
    ready: AtomicBool,
    history: RwLock<HashMap<String, u32>>,
}

fn history_path() -> PathBuf {
    AppConfig::dir().join("launch-history.txt")
}

fn cache_path() -> PathBuf {
    AppConfig::dir().join("index.cache")
}

fn load_cached_files() -> Vec<Entry> {
    let Ok(text) = std::fs::read_to_string(cache_path()) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|line| {
            let (kind_ch, path) = line.split_once('\t')?;
            let kind = if kind_ch == "D" { EntryKind::Folder } else { EntryKind::File };
            let name = Path::new(path).file_name()?.to_string_lossy().to_string();
            Some(entry(name, path.to_string(), kind))
        })
        .collect()
}

fn save_cached_files(entries: &[Entry]) {
    let _ = std::fs::create_dir_all(AppConfig::dir());
    let mut out = String::with_capacity(entries.len() * 48);
    for e in entries {
        let k = if e.kind == EntryKind::Folder { 'D' } else { 'F' };
        out.push(k);
        out.push('\t');
        out.push_str(&e.path);
        out.push('\n');
    }
    let _ = std::fs::write(cache_path(), out);
}

fn entry(name: String, path: String, kind: EntryKind) -> Entry {
    Entry { lower: name.to_lowercase(), name, path, kind }
}

impl FileIndex {
    pub fn start(exclude: Vec<String>, ctx: eframe::egui::Context) -> Arc<Self> {
        let history = std::fs::read_to_string(history_path())
            .unwrap_or_default()
            .lines()
            .filter_map(|l| {
                let (n, name) = l.split_once('\t')?;
                Some((name.to_string(), n.parse().ok()?))
            })
            .collect();
        let cached = load_cached_files();
        let cached_len = cached.len();
        let me = Arc::new(Self {
            apps: RwLock::new(Vec::new()),
            files: RwLock::new(cached),
            count: AtomicUsize::new(cached_len),
            ready: AtomicBool::new(cached_len > 0),
            history: RwLock::new(history),
        });
        let bg = me.clone();
        std::thread::spawn(move || {
            let apps = scan_start_menu();
            bg.count.store(apps.len() + cached_len, Ordering::Relaxed);
            *bg.apps.write().unwrap() = apps;
            ctx.request_repaint();
            let files = scan_files(&exclude, &bg.count);
            save_cached_files(&files);
            bg.count.store(bg.apps.read().unwrap().len() + files.len(), Ordering::Relaxed);
            *bg.files.write().unwrap() = files;
            bg.ready.store(true, Ordering::Relaxed);
            ctx.request_repaint();
        });
        me
    }

    pub fn stats(&self) -> (usize, bool) {
        (self.count.load(Ordering::Relaxed), self.ready.load(Ordering::Relaxed))
    }

    pub fn record_launch(&self, name: &str) {
        let mut h = self.history.write().unwrap();
        *h.entry(name.to_string()).or_insert(0) += 1;
        let text: String = h.iter().map(|(k, v)| format!("{v}\t{k}\n")).collect();
        let _ = std::fs::create_dir_all(AppConfig::dir());
        let _ = std::fs::write(history_path(), text);
    }

    pub fn search(&self, q: &str, limit: usize) -> Vec<Entry> {
        let hist = self.history.read().unwrap();
        let mut out: Vec<(i64, Entry)> = self
            .apps
            .read()
            .unwrap()
            .iter()
            .filter(|e| e.lower.contains(q) || initials_match(&e.lower, q))
            .map(|e| (*hist.get(&e.name).unwrap_or(&0) as i64 * 50, e.clone()))
            .collect();
        let files = self.files.read().unwrap();
        let mut f: Vec<&Entry> = files.par_iter().filter(|e| e.lower.contains(q)).collect();
        // O(N) top-K partial selection avoids sorting hundreds of thousands of matches per keystroke.
        if f.len() > limit {
            f.select_nth_unstable_by_key(limit, |e| (!e.lower.starts_with(q), e.lower.len()));
            f.truncate(limit);
        }
        f.sort_unstable_by_key(|e| (!e.lower.starts_with(q), e.lower.len()));
        out.extend(f.into_iter().map(|e| (*hist.get(&e.name).unwrap_or(&0) as i64 * 50, e.clone())));
        out.sort_by(|a, b| b.0.cmp(&a.0));
        out.into_iter().take(limit).map(|(_, e)| e).collect()
    }
}

/// "vsc" matches "visual studio code".
fn initials_match(hay: &str, q: &str) -> bool {
    if q.len() < 2 {
        return false;
    }
    let initials: String = hay.split(|c: char| !c.is_alphanumeric()).filter_map(|w| w.chars().next()).collect();
    initials.starts_with(q)
}

fn scan_start_menu() -> Vec<Entry> {
    let mut roots = Vec::new();
    if let Some(pd) = std::env::var_os("ProgramData") {
        roots.push(PathBuf::from(pd).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }
    if let Some(ad) = std::env::var_os("APPDATA") {
        roots.push(PathBuf::from(ad).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for root in roots {
        for e in walkdir::WalkDir::new(root).max_depth(4).into_iter().flatten() {
            let p = e.path();
            let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
            if !matches!(ext.as_str(), "lnk" | "url" | "exe" | "appref-ms") {
                continue;
            }
            let name = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
            let low = name.to_lowercase();
            if low.contains("uninstall") || low.contains("gỡ cài đặt") || !seen.insert(low) {
                continue;
            }
            out.push(entry(name, p.to_string_lossy().to_string(), EntryKind::App));
        }
    }
    out
}

fn excluded(path: &str, exclude: &[String]) -> bool {
    path.split('\\').any(|seg| exclude.iter().any(|x| x.eq_ignore_ascii_case(seg)))
}

fn scan_files(exclude: &[String], counter: &AtomicUsize) -> Vec<Entry> {
    let drives: Vec<_> = win32::list_drives().into_iter().filter(|d| !d.removable).collect();
    if win32::is_elevated() {
        // Fast path: read each NTFS volume table directly (seconds for millions of files)
        let mut all: Vec<Entry> = drives
            .par_iter()
            .filter(|d| d.fs_name.eq_ignore_ascii_case("NTFS"))
            .flat_map_iter(|d| match ntfs_index::scan_volume(d.letter) {
                Ok(map) => ntfs_index::resolve_paths(d.letter, &map),
                Err(_) => Vec::new(),
            })
            .filter(|(p, _, _)| !excluded(p, exclude))
            .map(|(p, dir, _)| {
                let name = Path::new(&p).file_name().unwrap_or_default().to_string_lossy().to_string();
                entry(name, p, if dir { EntryKind::Folder } else { EntryKind::File })
            })
            .collect();
        if !all.is_empty() {
            all.shrink_to_fit();
            return all;
        }
    }
    // Fallback: walk the user profile + other fixed drives' top levels
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(up) = std::env::var_os("USERPROFILE") {
        roots.push(PathBuf::from(up));
    }
    for d in &drives {
        if d.letter != 'C' {
            roots.push(PathBuf::from(&d.root));
        }
    }
    roots
        .par_iter()
        .flat_map_iter(|root| {
            walkdir::WalkDir::new(root)
                .max_depth(7)
                .into_iter()
                .filter_entry(|e| {
                    let n = e.file_name().to_string_lossy();
                    !n.starts_with('.') && !exclude.iter().any(|x| x.eq_ignore_ascii_case(&n)) && n != "AppData"
                })
                .flatten()
                .map(|e| {
                    counter.fetch_add(1, Ordering::Relaxed);
                    let kind = if e.file_type().is_dir() { EntryKind::Folder } else { EntryKind::File };
                    entry(e.file_name().to_string_lossy().to_string(), e.path().to_string_lossy().to_string(), kind)
                })
                .collect::<Vec<_>>()
        })
        .collect()
}
