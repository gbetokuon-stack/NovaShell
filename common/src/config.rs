use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

/// Visual themes of NovaShell (names intentionally unique to this project).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum NovaTheme {
    #[default]
    Midnight,
    Glacier,
    Aurora,
    Sakura,
    Matrix,
}

impl NovaTheme {
    pub const ALL: [NovaTheme; 5] = [
        NovaTheme::Midnight,
        NovaTheme::Glacier,
        NovaTheme::Aurora,
        NovaTheme::Sakura,
        NovaTheme::Matrix,
    ];

    pub fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (NovaTheme::Midnight, Lang::Vi) => "Than Chì (Graphite)",
            (NovaTheme::Midnight, Lang::En) => "Graphite",
            (NovaTheme::Glacier, Lang::Vi) => "Sáng Giấy (Alabaster)",
            (NovaTheme::Glacier, Lang::En) => "Alabaster Light",
            (NovaTheme::Aurora, Lang::Vi) => "Xám Bắc Âu (Nordic)",
            (NovaTheme::Aurora, Lang::En) => "Nordic Slate",
            (NovaTheme::Sakura, Lang::Vi) => "Gỗ Hồng (Rosewood)",
            (NovaTheme::Sakura, Lang::En) => "Rosewood",
            (NovaTheme::Matrix, Lang::Vi) => "Console Tối (Mono)",
            (NovaTheme::Matrix, Lang::En) => "Phosphor Mono",
        }
    }

    pub fn is_light(self) -> bool {
        matches!(self, NovaTheme::Glacier)
    }
}

/// Where NovaBar sits on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DockPosition {
    Bottom,
    Top,
    #[default]
    Island,
}

impl DockPosition {
    pub const ALL: [DockPosition; 3] = [DockPosition::Bottom, DockPosition::Top, DockPosition::Island];

    pub fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (DockPosition::Bottom, Lang::Vi) => "Thanh dưới",
            (DockPosition::Bottom, Lang::En) => "Bottom strip",
            (DockPosition::Top, Lang::Vi) => "Thanh trên",
            (DockPosition::Top, Lang::En) => "Top strip",
            (DockPosition::Island, Lang::Vi) => "Đảo nổi (Island)",
            (DockPosition::Island, Lang::En) => "Island",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Lang {
    #[default]
    Vi,
    En,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PinnedApp {
    pub name: String,
    pub path: String,
    pub icon_glyph: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub theme: NovaTheme,
    pub lang: Lang,
    pub dock_position: DockPosition,
    pub dock_height: f32,
    pub dock_centered: bool,
    pub show_cpu_ram_pill: bool,
    pub hide_windows_taskbar: bool,
    pub enable_mica_backdrop: bool,
    pub launcher_hotkey_alt_space: bool,
    pub auto_follow_windows_theme: bool,
    pub auto_keep_launcher_alive: bool,
    pub search_exclude: Vec<String>,
    pub pinned_apps: Vec<PinnedApp>,
    pub custom_accent_rgb: Option<[u8; 3]>,
}

fn pin(name: &str, path: &str, glyph: &str) -> PinnedApp {
    PinnedApp { name: name.into(), path: path.into(), icon_glyph: glyph.into() }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: NovaTheme::Midnight,
            lang: Lang::Vi,
            dock_position: DockPosition::Island,
            dock_height: 50.0,
            dock_centered: true,
            show_cpu_ram_pill: true,
            hide_windows_taskbar: false,
            enable_mica_backdrop: true,
            launcher_hotkey_alt_space: true,
            auto_follow_windows_theme: false,
            auto_keep_launcher_alive: true,
            search_exclude: ["node_modules", ".git", "target", "$Recycle.Bin", "WinSxS"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            pinned_apps: vec![
                pin("Files", "rust-explorer.exe", "\u{E8B7}"),
                pin("Search", "rs-launcher.exe", "\u{E721}"),
                pin("Task Manager", "rtaskmgr-win32.exe", "\u{E9D9}"),
                pin("Disk Cleaner", "rs-du.exe", "\u{EDA2}"),
                pin("Terminal", "wt.exe", "\u{E756}"),
            ],
            custom_accent_rgb: None,
        }
    }
}

static LAST_MTIME_MS: AtomicU64 = AtomicU64::new(0);

fn mtime_ms(path: &std::path::Path) -> u64 {
    std::fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

impl AppConfig {
    pub fn dir() -> PathBuf {
        std::env::var_os("APPDATA")
            .map(|p| PathBuf::from(p).join("WinRust"))
            .unwrap_or_else(|| PathBuf::from(".winrust"))
    }

    pub fn path() -> PathBuf {
        Self::dir().join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::path();
        LAST_MTIME_MS.store(mtime_ms(&path), Ordering::Relaxed);
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        std::fs::create_dir_all(Self::dir()).map_err(|e| e.to_string())?;
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(Self::path(), json).map_err(|e| e.to_string())?;
        LAST_MTIME_MS.store(mtime_ms(&Self::path()), Ordering::Relaxed);
        Ok(())
    }

    /// Returns `Some(new_config)` if config.json changed on disk since last load/save.
    pub fn poll_reload(&self) -> Option<Self> {
        let m = mtime_ms(&Self::path());
        if m != 0 && m != LAST_MTIME_MS.load(Ordering::Relaxed) { Some(Self::load()) } else { None }
    }
}

pub fn tr<'a>(lang: Lang, vi: &'a str, en: &'a str) -> &'a str {
    match lang {
        Lang::Vi => vi,
        Lang::En => en,
    }
}
