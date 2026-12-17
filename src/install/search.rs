use crate::install::*;
use winrust_common::sys_defaults;

pub(crate) fn search_installed() -> bool {
    install_dir().join("rs-launcher.exe").is_file()
}

pub(crate) fn search_install() -> Result<(), String> {
    with_payload(&["rs-launcher.exe"], |src| {
        let dir = install_dir();
        let dst = dir.join("rs-launcher.exe");
        kill_exe("rs-launcher.exe");
        put(&src.join("rs-launcher.exe"), &dst)?;
        let _ = shortcut(&start_lnk("WinRust Search"), &dst, "");
        let _ = sys_defaults::set_autostart(&dir, topbar_installed(), true);
        Ok(())
    })
}

pub(crate) fn search_uninstall() -> Result<(), String> {
    kill_exe("rs-launcher.exe");
    let dir = install_dir();
    let _ = sys_defaults::set_autostart(&dir, topbar_installed(), false);
    let _ = std::fs::remove_file(start_lnk("WinRust Search"));
    let _ = std::fs::remove_file(dir.join("rs-launcher.exe"));
    Ok(())
}
