pub mod config;
pub mod eval;
pub mod icons;
pub mod journal;
pub mod mft;
pub mod native_icon;
pub mod sys_defaults;
pub mod theme;
pub mod win32;

pub use config::{AppConfig, DockPosition, Lang, NovaTheme, PinnedApp};
pub use theme::{Palette, apply_novashell_style, configure_fonts};
