use crate::install::*;

pub(crate) fn du_installed() -> bool {
    install_dir().join("rs-du.exe").is_file()
}

pub(crate) fn du_install() -> Result<(), String> {
    with_payload(&["rs-du.exe"], |src| {
        let dir = install_dir();
        let dst = dir.join("rs-du.exe");
        kill_exe("rs-du.exe");
        put(&src.join("rs-du.exe"), &dst)?;
        let _ = shortcut(&start_lnk("WinRust Disk"), &dst, "");
        Ok(())
    })
}

pub(crate) fn du_uninstall() -> Result<(), String> {
    kill_exe("rs-du.exe");
    let _ = std::fs::remove_file(start_lnk("WinRust Disk"));
    let _ = std::fs::remove_file(install_dir().join("rs-du.exe"));
    Ok(())
}
