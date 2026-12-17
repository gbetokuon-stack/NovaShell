use crate::install::*;

pub(crate) fn settings_installed() -> bool {
    install_dir().join("rust-settings.exe").is_file()
}

pub(crate) fn settings_install() -> Result<(), String> {
    with_payload(&["rust-settings.exe"], |src| {
        let dir = install_dir();
        let dst = dir.join("rust-settings.exe");
        kill_exe("rust-settings.exe");
        put(&src.join("rust-settings.exe"), &dst)?;
        let _ = shortcut(&start_lnk("WinRust Settings"), &dst, "");
        Ok(())
    })
}

pub(crate) fn settings_uninstall() -> Result<(), String> {
    kill_exe("rust-settings.exe");
    let _ = std::fs::remove_file(start_lnk("WinRust Settings"));
    let _ = std::fs::remove_file(install_dir().join("rust-settings.exe"));
    Ok(())
}
