pub mod config;
pub mod eval;
pub mod icons;
pub mod native_icon;
pub mod ntfs_index;
pub mod sys_defaults;
pub mod theme;
pub mod win32;

pub use config::{AppConfig, DockPosition, Lang, NovaTheme, PinnedApp};
pub use theme::{Palette, apply_novashell_style, configure_fonts};
