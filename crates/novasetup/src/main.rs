#![windows_subsystem = "windows"]
//! NovaSetup — Single-EXE installer, live preview ("Try"), and full reversible uninstaller for NovaShell.

use eframe::egui;
use novashell_common::{
    AppConfig, Palette, apply_novashell_style, configure_fonts,
    config::tr,
    icons::glyph,
    theme::{accent_button, card_frame, group_frame, hairline, pill_badge},
    sys_defaults, win32,
};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
struct ModuleSpec {
    exe: &'static str,
    name: &'static str,
    desc_vi: &'static str,
    desc_en: &'static str,
    default_on: bool,
}

const MODULES: [ModuleSpec; 6] = [
    ModuleSpec { exe: "novahub.exe", name: "NovaHub", desc_vi: "Trung tâm điều khiển & tùy chỉnh giao diện", desc_en: "Unified control center & theme studio", default_on: true },
    ModuleSpec { exe: "novalaunch.exe", name: "NovaLaunch", desc_vi: "Launcher & tìm tệp tức thì (Alt+Space)", desc_en: "Spotlight launcher & instant search (Alt+Space)", default_on: true },
    ModuleSpec { exe: "novabar.exe", name: "NovaBar", desc_vi: "Thanh Dock / Taskbar nổi hiện đại", desc_en: "Modern floating island / taskbar", default_on: true },
    ModuleSpec { exe: "novafiles.exe", name: "NovaFiles", desc_vi: "Trình quản lý tệp đa tab + xem trước", desc_en: "Tabbed file manager + preview pane", default_on: true },
    ModuleSpec { exe: "novatask.exe", name: "NovaTask", desc_vi: "Quản lý tiến trình & biểu đồ hiệu năng", desc_en: "Task manager & live performance charts", default_on: true },
    ModuleSpec { exe: "novaclean.exe", name: "NovaClean", desc_vi: "Phân tích ổ đĩa Treemap & dọn rác", desc_en: "Treemap disk analyzer & safe cleaner", default_on: true },
];

#[cfg(feature = "bundle-payload")]
fn embedded_bytes(exe: &str) -> Option<&'static [u8]> {
    match exe {
        "novahub.exe" => Some(include_bytes!("../../../payload/novahub.exe")),
        "novalaunch.exe" => Some(include_bytes!("../../../payload/novalaunch.exe")),
        "novabar.exe" => Some(include_bytes!("../../../payload/novabar.exe")),
        "novafiles.exe" => Some(include_bytes!("../../../payload/novafiles.exe")),
        "novatask.exe" => Some(include_bytes!("../../../payload/novatask.exe")),
        "novaclean.exe" => Some(include_bytes!("../../../payload/novaclean.exe")),
        _ => None,
    }
}

#[cfg(not(feature = "bundle-payload"))]
fn embedded_bytes(_exe: &str) -> Option<&'static [u8]> {
    None
}

fn default_install_dir() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        PathBuf::from(local).join("Programs\\NovaShell")
    } else {
        PathBuf::from("C:\\NovaShell")
    }
}

fn extract_module(exe: &str, dest_dir: &Path) -> Result<PathBuf, String> {
    let target = dest_dir.join(exe);
    if let Some(bytes) = embedded_bytes(exe) {
        std::fs::write(&target, bytes).map_err(|e| format!("{exe}: {e}"))?;
        return Ok(target);
    }
    if let Ok(cur) = std::env::current_exe() {
        if let Some(dir) = cur.parent() {
            let src = dir.join(exe);
            if src.exists() {
                std::fs::copy(&src, &target).map_err(|e| format!("{exe}: {e}"))?;
                return Ok(target);
            }
        }
    }
    Err(format!("Payload missing for {exe} (build with scripts\\build-all.ps1)"))
}

struct NovaSetup {
    cfg: AppConfig,
    pal: Palette,
    install_dir: String,
    selected: [bool; 6],
    autostart: bool,
    set_defaults: bool,
    launch_after: bool,
    log: Vec<String>,
    done: bool,
}

impl NovaSetup {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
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
            install_dir: default_install_dir().to_string_lossy().to_string(),
            selected: MODULES.map(|m| m.default_on),
            autostart: true,
            set_defaults: true,
            launch_after: true,
            log: Vec::new(),
            done: false,
        }
    }

    fn run_install(&mut self) {
        self.log = install_suite(
            Path::new(self.install_dir.trim()),
            &self.selected,
            self.autostart,
            self.set_defaults,
            self.launch_after,
        );
        self.done = !self.log.iter().any(|l| l.starts_with("ERR"));
    }

    fn run_try_live(&mut self) {
        self.log = try_suite();
    }

    fn run_uninstall(&mut self) {
        self.log = uninstall_suite(Path::new(self.install_dir.trim()));
    }
}

fn install_suite(dest: &Path, selected: &[bool; 6], autostart: bool, set_defaults: bool, launch_after: bool) -> Vec<String> {
    let mut log = Vec::new();
    if let Err(e) = std::fs::create_dir_all(dest) {
        log.push(format!("ERR: {e}"));
        return log;
    }
    stop_running_novashell();
    for (i, m) in MODULES.iter().enumerate() {
        if !selected[i] {
            continue;
        }
        match extract_module(m.exe, dest) {
            Ok(_) => log.push(format!("OK  {} -> {}", m.exe, dest.display())),
            Err(e) => log.push(format!("ERR {e}")),
        }
    }
    if let Some(ad) = std::env::var_os("APPDATA") {
        let sm = PathBuf::from(ad).join("Microsoft\\Windows\\Start Menu\\Programs\\NovaShell");
        let _ = std::fs::create_dir_all(&sm);
        for (i, m) in MODULES.iter().enumerate() {
            if selected[i] {
                let _ = create_shortcut(&sm.join(format!("{}.lnk", m.name)), &dest.join(m.exe), "");
            }
        }
        log.push(format!("OK  Start Menu shortcuts -> {}", sm.display()));
    }
    if autostart {
        let _ = sys_defaults::set_autostart(dest, true, true);
        log.push("OK  Autostart registered (HKCU Run)".into());
    }
    if set_defaults {
        log.extend(sys_defaults::apply_all_defaults(dest));
    }
    let _ = std::fs::write(dest.join("install.log"), log.join("\r\n"));
    if launch_after {
        if set_defaults {
            let _ = win32::open_shell(&dest.join("novabar.exe").to_string_lossy(), None, false);
            let _ = win32::open_shell(&dest.join("novalaunch.exe").to_string_lossy(), Some("--background"), false);
        }
        let _ = win32::open_shell(&dest.join("novahub.exe").to_string_lossy(), None, false);
    }
    log
}

fn try_suite() -> Vec<String> {
    let mut log = Vec::new();
    let tmp = std::env::temp_dir().join("NovaShell-Try");
    let _ = std::fs::create_dir_all(&tmp);
    for m in MODULES {
        match extract_module(m.exe, &tmp) {
            Ok(_) => log.push(format!("TRY {}", m.exe)),
            Err(e) => log.push(format!("ERR {e}")),
        }
    }
    let _ = win32::open_shell(&tmp.join("novahub.exe").to_string_lossy(), None, false);
    let _ = win32::open_shell(&tmp.join("novabar.exe").to_string_lossy(), None, false);
    let _ = win32::open_shell(&tmp.join("novalaunch.exe").to_string_lossy(), Some("--background"), false);
    log
}

fn uninstall_suite(dest: &Path) -> Vec<String> {
    let mut log = sys_defaults::restore_all_defaults();
    stop_running_novashell();
    if let Some(ad) = std::env::var_os("APPDATA") {
        let sm = PathBuf::from(ad).join("Microsoft\\Windows\\Start Menu\\Programs\\NovaShell");
        if sm.exists() {
            let _ = std::fs::remove_dir_all(&sm);
            log.push("OK  Removed Start Menu shortcuts".into());
        }
    }
    if dest.exists() {
        match std::fs::remove_dir_all(dest) {
            Ok(()) => log.push(format!("OK  Removed {}", dest.display())),
            Err(e) => log.push(format!("WARN {e}")),
        }
    }
    log.push("OK  Windows defaults restored & NovaShell uninstalled".into());
    log
}

fn stop_running_novashell() {
    for m in MODULES {
        let _ = std::process::Command::new("taskkill")
            .args(["/F", "/IM", m.exe])
            .output();
    }
}

fn create_shortcut(lnk: &Path, target: &Path, args: &str) -> Result<(), String> {
    let ps = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.Arguments='{}';$s.WorkingDirectory='{}';$s.Save()",
        lnk.display(),
        target.display(),
        args,
        target.parent().unwrap_or(Path::new("")).display()
    );
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() { Ok(()) } else { Err("Shortcut failed".into()) }
}

impl eframe::App for NovaSetup {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let p = self.pal;
        let l = self.cfg.lang;

        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(p.bg_panel).inner_margin(egui::Margin::same(18))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("NovaShell Setup").size(20.0).strong().color(p.text_primary));
                    ui.label(egui::RichText::new(tr(l, "Trình cài đặt thuần Rust · Hoàn nguyên 100%", "Native Rust installer · 100% reversible")).size(12.0).color(p.text_muted));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let bundled = cfg!(feature = "bundle-payload");
                    pill_badge(ui, if bundled { "Standalone" } else { "Dev" }, p.bg_card_hover, p.text_secondary);
                });
            });
            ui.add_space(12.0);

            group_frame(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(egui::RichText::new(tr(l, "Thư mục cài đặt", "Install Location")).size(12.5).strong().color(p.text_primary));
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.install_dir).desired_width(ui.available_width() - 95.0));
                    if ui.button(tr(l, "Chọn…", "Browse…")).clicked() {
                        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                            self.install_dir = dir.to_string_lossy().to_string();
                        }
                    }
                });
            });
            ui.add_space(8.0);

            group_frame(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(egui::RichText::new(tr(l, "Thành phần", "Components")).size(12.5).strong().color(p.text_primary));
                for (i, m) in MODULES.iter().enumerate() {
                    hairline(ui, &p);
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.selected[i], egui::RichText::new(m.name).strong());
                        ui.label(egui::RichText::new(tr(l, m.desc_vi, m.desc_en)).size(11.5).color(p.text_muted));
                    });
                }
                hairline(ui, &p);
                ui.checkbox(&mut self.autostart, tr(l, "Khởi động NovaBar & NovaLaunch cùng Windows", "Auto-start NovaBar & NovaLaunch on sign-in"));
                ui.checkbox(&mut self.set_defaults, tr(l, "Đặt làm mặc định (Mở thư mục bằng NovaFiles, thay Taskbar, Taskmgr)", "Set as Windows defaults (NovaFiles folders, NovaBar taskbar, NovaTask)"));
                ui.checkbox(&mut self.launch_after, tr(l, "Mở NovaHub ngay sau khi cài", "Launch NovaHub after installation"));
            });
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                if accent_button(ui, &p, &format!("{}  {}", glyph::INSTALL, tr(l, "Cài đặt", "Install"))).clicked() {
                    self.run_install();
                }
                if ui.button(format!("{}  {}", glyph::PLAY, tr(l, "Dùng thử không cài", "Try without installing"))).clicked() {
                    self.run_try_live();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new(egui::RichText::new(format!("{}  {}", glyph::TRASH, tr(l, "Gỡ & Khôi phục", "Uninstall & Rollback"))).color(p.danger))).clicked() {
                        self.run_uninstall();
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

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--auto") {
        let dir = default_install_dir();
        let no_launch = args.iter().any(|a| a == "--no-launch");
        let log = install_suite(&dir, &[true; 6], true, true, !no_launch);
        if !win32::is_elevated() && !args.iter().any(|a| a == "--no-uac") {
            let _ = win32::open_shell(&dir.join("novasetup.exe").to_string_lossy(), Some("--set-taskmgr-admin"), true);
        }
        if log.iter().any(|l| l.starts_with("ERR")) {
            std::process::exit(1);
        }
        return Ok(());
    }
    if args.iter().any(|a| a == "--install") {
        let no_launch = args.iter().any(|a| a == "--no-launch");
        let no_autostart = args.iter().any(|a| a == "--no-autostart");
        let set_defaults = args.iter().any(|a| a == "--set-defaults");
        let log = install_suite(&default_install_dir(), &[true; 6], !no_autostart, set_defaults, !no_launch);
        if log.iter().any(|l| l.starts_with("ERR")) {
            std::process::exit(1);
        }
        return Ok(());
    }
    if args.iter().any(|a| a == "--set-defaults" || a == "--set-defaults-admin") {
        let dir = sys_defaults::installed_exe_dir();
        let log = sys_defaults::apply_all_defaults(&dir);
        let _ = std::fs::write(dir.join("defaults.log"), log.join("\r\n"));
        return Ok(());
    }
    if args.iter().any(|a| a == "--set-taskmgr-admin") {
        let _ = sys_defaults::set_taskmgr_default(&sys_defaults::installed_exe_dir(), true);
        return Ok(());
    }
    if args.iter().any(|a| a == "--restore-taskmgr-admin") {
        let _ = sys_defaults::set_taskmgr_default(&sys_defaults::installed_exe_dir(), false);
        return Ok(());
    }
    if args.iter().any(|a| a == "--restore-defaults" || a == "--restore-defaults-admin") {
        let _ = sys_defaults::restore_all_defaults();
        return Ok(());
    }
    if args.iter().any(|a| a == "--uninstall") {
        let _ = uninstall_suite(&default_install_dir());
        return Ok(());
    }
    if args.iter().any(|a| a == "--try") {
        let _ = try_suite();
        return Ok(());
    }

    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("NovaSetup")
            .with_inner_size([660.0, 560.0])
            .with_resizable(false),
        ..Default::default()
    };
    eframe::run_native("NovaSetup", opts, Box::new(|cc| Ok(Box::new(NovaSetup::new(cc)))))
}
