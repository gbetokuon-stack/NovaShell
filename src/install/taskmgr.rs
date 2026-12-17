use crate::install::*;
use winrust_common::sys_defaults;

pub(crate) fn taskmgr_installed() -> bool {
    install_dir().join("rtaskmgr-win32.exe").is_file()
}

pub(crate) fn taskmgr_install() -> Result<(), String> {
    with_payload(&["rtaskmgr-win32.exe"], |src| {
        let dir = install_dir();
        let dst = dir.join("rtaskmgr-win32.exe");
        kill_exe("rtaskmgr-win32.exe");
        put(&src.join("rtaskmgr-win32.exe"), &dst)?;
        let _ = shortcut(&start_lnk("Task Manager"), &dst, "");
        if winrust_common::win32::is_elevated() {
            sys_defaults::set_taskmgr_default(&dir, true)?;
        }
        Ok(())
    })
}

pub(crate) fn taskmgr_uninstall() -> Result<(), String> {
    kill_exe("rtaskmgr-win32.exe");
    let dir = install_dir();
    if winrust_common::win32::is_elevated() {
        let _ = sys_defaults::set_taskmgr_default(&dir, false);
    }
    let _ = std::fs::remove_file(start_lnk("Task Manager"));
    let _ = std::fs::remove_file(dir.join("rtaskmgr-win32.exe"));
    Ok(())
}
