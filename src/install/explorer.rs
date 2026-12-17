use crate::install::*;
use winrust_common::sys_defaults;

pub(crate) fn explorer_installed() -> bool {
    install_dir().join("rust-explorer.exe").is_file()
}

pub(crate) fn explorer_install() -> Result<(), String> {
    with_payload(&["rust-explorer.exe"], |src| {
        let dir = install_dir();
        let dst = dir.join("rust-explorer.exe");
        kill_exe("rust-explorer.exe");
        put(&src.join("rust-explorer.exe"), &dst)?;
        let _ = shortcut(&start_lnk("Rust Explorer"), &dst, "");
        sys_defaults::set_files_default(&dir, true)?;
        let _ = Journal::open("rust-explorer");
        Ok(())
    })
}

pub(crate) fn explorer_uninstall() -> Result<(), String> {
    let dir = install_dir();
    kill_exe("rust-explorer.exe");
    let _ = sys_defaults::set_files_default(&dir, false);
    let _ = Journal::open("rust-explorer").and_then(|j| j.undo_all());
    let _ = std::fs::remove_file(start_lnk("Rust Explorer"));
    let _ = std::fs::remove_file(dir.join("rust-explorer.exe"));
    Ok(())
}
