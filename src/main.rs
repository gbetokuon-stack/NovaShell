#![windows_subsystem = "windows"]
//! WinRust / NovaShell installer (`plugin-launcher.exe`) following WinRust's exact structure:
//!   main.rs       the `PLUGINS` table and entry point
//!   selection.rs  default picks, dependency linking, and install/uninstall ordering
//!   install/      one file per plugin with its install/uninstall pair + undo journal
//!   cli.rs        list / install / update / uninstall / rollback / try / auto
//!   ui.rs         Windows 11/Swiss egui setup wizard

mod cli;
mod install;
mod selection;
mod ui;

use winrust_common::{icons::glyph, sys_defaults, win32};

pub(crate) type Actions = (fn() -> Result<(), String>, fn() -> Result<(), String>);

pub(crate) struct Plugin {
    pub name: &'static str,
    pub desc_vi: &'static str,
    pub desc_en: &'static str,
    pub warn_vi: &'static str,
    pub warn_en: &'static str,
    pub installed: fn() -> bool,
    pub actions: Option<Actions>,
    pub settings: bool,
    pub bulk: bool,
    pub glyph: &'static str,
}

pub(crate) const PLUGINS: &[Plugin] = &[
    Plugin {
        name: "rust-search",
        desc_vi: "Launcher & tìm kiếm tức thì (Alt+Space): ứng dụng, NTFS MFT, máy tính nhanh, vào thẳng cài đặt hệ thống (Ctrl+,).",
        desc_en: "Spotlight launcher & NTFS search (Alt+Space): apps, files, math, direct system settings (Ctrl+,).",
        warn_vi: "Đăng ký rs-launcher.exe chạy nền (Alt+Space) và tự khởi động cùng Windows.",
        warn_en: "Registers rs-launcher.exe resident (Alt+Space) and autostart on sign-in.",
        installed: install::search_installed,
        actions: Some((install::search_install, install::search_uninstall)),
        settings: false,
        bulk: true,
        glyph: glyph::SEARCH,
    },
    Plugin {
        name: "rtaskmgr-win32",
        desc_vi: "Trình quản lý tiến trình & hiệu năng (Ctrl+Shift+Esc khi có quyền Admin), sparkline trực tiếp, EcoQoS & Startup.",
        desc_en: "Task Manager in Rust (replaces taskmgr.exe via IFEO when elevated): live charts, EcoQoS & Startup.",
        warn_vi: "Khi chạy quyền Admin, taskmgr.exe (Ctrl+Shift+Esc) sẽ được chuyển hướng sang rtaskmgr-win32.exe qua IFEO.",
        warn_en: "When elevated, taskmgr.exe (Ctrl+Shift+Esc) is redirected to rtaskmgr-win32.exe via IFEO.",
        installed: install::taskmgr_installed,
        actions: Some((install::taskmgr_install, install::taskmgr_uninstall)),
        settings: false,
        bulk: true,
        glyph: glyph::CHART,
    },
    Plugin {
        name: "topbar",
        desc_vi: "Thanh Taskbar / Island Dock hướng sự kiện SetWinEventHook kèm watchdog ReShell tự khôi phục.",
        desc_en: "Event-driven taskbar / floating Island dock with ReShell watchdog safety net.",
        warn_vi: "Có thể ẩn Taskbar gốc của Windows khi chạy; cài kèm reshell.exe tự khôi phục nếu bar tắt bất ngờ.",
        warn_en: "Can hide the stock Windows taskbar while running; ships reshell.exe watchdog for automatic restore.",
        installed: install::topbar_installed,
        actions: Some((install::topbar_install, install::topbar_uninstall)),
        settings: true,
        bulk: true,
        glyph: glyph::APPS,
    },
    Plugin {
        name: "rust-explorer",
        desc_vi: "Trình quản lý tệp đa tab, breadcrumb, xem trước ảnh & mã nguồn, ZIP, đặt mở Thư mục & Ổ đĩa mặc định.",
        desc_en: "Tabbed file manager with breadcrumbs, preview pane, ZIP engine, and HKCU default folder/drive handler.",
        warn_vi: "Đặt rust-explorer.exe làm trình mở Thư mục & Ổ đĩa mặc định trong HKCU (sao lưu trước, hoàn nguyên 100%).",
        warn_en: "Sets rust-explorer.exe as default folder & drive handler in HKCU (backed up and 100% reversible).",
        installed: install::explorer_installed,
        actions: Some((install::explorer_install, install::explorer_uninstall)),
        settings: false,
        bulk: true,
        glyph: glyph::FOLDER,
    },
    Plugin {
        name: "rs-du",
        desc_vi: "Phân tích dung lượng ổ đĩa bằng bản đồ Treemap ($MFT / đa luồng) & dọn cache hệ thống an toàn.",
        desc_en: "Treemap disk analyzer (NTFS $MFT / parallel walk) and safe cache & temp cleaner.",
        warn_vi: "Cài đặt rs-du.exe và tạo shortcut Start Menu (không thay đổi cấu hình hệ thống).",
        warn_en: "Installs rs-du.exe and Start Menu shortcut (no system settings modified).",
        installed: install::du_installed,
        actions: Some((install::du_install, install::du_uninstall)),
        settings: false,
        bulk: true,
        glyph: glyph::CLEAN,
    },
    Plugin {
        name: "rust-settings",
        desc_vi: "Trung tâm điều khiển, Studio giao diện, cài đặt Auto Theme/Watchdog và quản lý mặc định hệ thống.",
        desc_en: "Control hub, live theme studio, Auto Theme/Watchdog toggles, and system defaults.",
        warn_vi: "Cài đặt rust-settings.exe và tạo shortcut Start Menu.",
        warn_en: "Installs rust-settings.exe and Start Menu shortcut.",
        installed: install::settings_installed,
        actions: Some((install::settings_install, install::settings_uninstall)),
        settings: false,
        bulk: true,
        glyph: glyph::SETTINGS,
    },
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        let code = cli::cli(&args);
        std::process::exit(code);
    }
    if let Err(e) = ui::run() {
        eprintln!("UI error: {e}");
        std::process::exit(1);
    }
    let _ = (sys_defaults::query_status, win32::is_elevated);
}
