use crate::install::*;
use winrust_common::sys_defaults;

pub(crate) fn topbar_installed() -> bool {
    install_dir().join("topbar.exe").is_file()
}

pub(crate) fn topbar_install() -> Result<(), String> {
    with_payload(&["topbar.exe", "reshell.exe"], |src| {
        let dir = install_dir();
        let dst = dir.join("topbar.exe");
        let rsh = dir.join("reshell.exe");
        kill_exe("topbar.exe");
        kill_exe("reshell.exe");
        put(&src.join("topbar.exe"), &dst)?;
        put(&src.join("reshell.exe"), &rsh)?;
        let _ = shortcut(&start_lnk("Topbar"), &dst, "");
        let _ = sys_defaults::set_autostart(&dir, true, search_installed());
        let _ = Journal::open("topbar");
        Ok(())
    })
}

pub(crate) fn topbar_uninstall() -> Result<(), String> {
    let dir = install_dir();
    let _ = sys_defaults::set_taskbar_replacement(false);
    let _ = sys_defaults::set_autostart(&dir, false, search_installed());
    kill_exe("reshell.exe");
    kill_exe("topbar.exe");
    winrust_common::win32::hide_windows_taskbar(false);
    let _ = Journal::open("topbar").and_then(|j| j.undo_all());
    let _ = std::fs::remove_file(start_lnk("Topbar"));
    let _ = std::fs::remove_file(dir.join("reshell.exe"));
    let _ = std::fs::remove_file(dir.join("topbar.exe"));
    Ok(())
}
