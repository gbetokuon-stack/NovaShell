//! Shared install/uninstall orchestrator matching WinRust's `src/install/mod.rs`.

use crate::PLUGINS;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};
use winrust_common::win32;

mod du;
mod explorer;
mod journal;
mod put;
mod search;
mod settings;
mod taskmgr;
mod topbar;
mod trial;

pub(crate) use {
    du::*, explorer::*, journal::*, put::put, search::*, settings::*, taskmgr::*, topbar::*,
    trial::*,
};

include!(concat!(env!("OUT_DIR"), "/payload.rs"));

pub(crate) fn install_dir() -> PathBuf {
    if win32::is_elevated() {
        PathBuf::from(env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into()))
            .join("WinRust")
    } else if let Some(local) = env::var_os("LOCALAPPDATA") {
        PathBuf::from(local).join(r"Programs\WinRust")
    } else {
        PathBuf::from(r"C:\WinRust")
    }
}

pub(crate) fn journal_dir() -> PathBuf {
    install_dir().join("journal")
}

pub(crate) fn start_lnk(name: &str) -> PathBuf {
    let base = if win32::is_elevated() {
        PathBuf::from(env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".into()))
    } else {
        PathBuf::from(env::var("APPDATA").unwrap_or_else(|_| r"C:\Users\Public".into()))
    };
    base.join(format!(r"Microsoft\Windows\Start Menu\Programs\WinRust\{name}.lnk"))
}

pub(crate) fn shortcut(lnk: &Path, target: &Path, args: &str) -> Result<(), String> {
    if let Some(p) = lnk.parent() {
        let _ = fs::create_dir_all(p);
    }
    let ps = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.Arguments='{}';$s.WorkingDirectory='{}';$s.Save()",
        lnk.display(),
        target.display(),
        args,
        target.parent().unwrap_or(Path::new("")).display()
    );
    let out = Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err("Shortcut creation failed".into())
    }
}

pub(crate) fn kill_exe(exe: &str) {
    let _ = Command::new("taskkill").args(["/F", "/IM", exe]).output();
}

pub(crate) fn disk_payload() -> Option<PathBuf> {
    let exe = env::current_exe().ok()?;
    let d = exe.parent()?;
    [
        Some(d.join("payload")),
        d.ends_with(r"target\release").then(|| d.join(r"..\..\payload")),
    ]
    .into_iter()
    .flatten()
    .find(|p| p.is_dir())
}

pub(crate) fn with_payload<T>(need: &[&str], f: impl FnOnce(&Path) -> Result<T, String>) -> Result<T, String> {
    let d = env::temp_dir().join(format!("winrust-tmp-{}", std::process::id()));
    fs::create_dir_all(&d).map_err(|e| format!("{}: {e}", d.display()))?;
    let disk = disk_payload();
    for n in need {
        let bytes = PAYLOAD
            .iter()
            .find(|(m, _)| m == n)
            .ok_or_else(|| format!("{n} missing from PAYLOAD"))?
            .1;
        match disk.as_ref().map(|p| p.join(n)).filter(|p| p.is_file()) {
            Some(src) => fs::copy(src, d.join(n)).map(|_| ()),
            None => fs::write(d.join(n), bytes),
        }
        .map_err(|e| format!("unpacking {n}: {e}"))?;
    }
    let r = f(&d);
    let _ = fs::remove_dir_all(&d);
    r
}

pub(crate) fn install_plugin(i: usize) -> Result<String, String> {
    let p = &PLUGINS[i];
    let (inst, _) = p.actions.ok_or("unavailable")?;
    inst()?;
    Ok(format!("installed to {}", install_dir().display()))
}

pub(crate) fn uninstall_plugin(i: usize) -> Result<String, String> {
    let p = &PLUGINS[i];
    let (_, uninst) = p.actions.ok_or("unavailable")?;
    uninst()?;
    Ok("removed".into())
}

pub(crate) fn rollback_all() -> Result<String, String> {
    let mut errs = Vec::new();
    for i in (0..PLUGINS.len()).rev() {
        if (PLUGINS[i].installed)()
            && let Err(e) = uninstall_plugin(i)
        {
            errs.push(format!("{}: {e}", PLUGINS[i].name));
        }
    }
    let _ = winrust_common::sys_defaults::restore_all_defaults();
    let dir = install_dir();
    let _ = fs::remove_dir_all(&dir);
    if errs.is_empty() {
        Ok("All plugins removed and Windows defaults restored".into())
    } else {
        Err(errs.join("; "))
    }
}
