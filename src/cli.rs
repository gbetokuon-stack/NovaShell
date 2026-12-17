//! Command-line interface sharing the exact same install/uninstall functions as the UI.
use crate::{PLUGINS, install, selection};
use std::fs;
use std::io::Write;
use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE};

fn plugin_index(name: &str) -> Option<usize> {
    PLUGINS.iter().position(|p| p.name == name)
}

fn install_indices<'a>(names: &[&'a str]) -> Result<Vec<usize>, &'a str> {
    selection::install_order(
        names,
        || (0..PLUGINS.len()).filter(|&i| selection::selected_by_default(PLUGINS[i].name, false)),
        plugin_index,
    )
}

pub(crate) fn cli(args: &[String]) -> i32 {
    let stdout_ok = || {
        let h = unsafe { GetStdHandle(STD_OUTPUT_HANDLE) };
        !h.is_null() && h != INVALID_HANDLE_VALUE
    };
    if !stdout_ok() {
        unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
    let mut out: Box<dyn Write> = if stdout_ok() {
        Box::new(std::io::stdout())
    } else {
        fs::OpenOptions::new()
            .write(true)
            .open("CONOUT$")
            .map_or_else(|_| Box::new(std::io::sink()) as Box<dyn Write>, |f| Box::new(f))
    };

    let dry_run = args.iter().any(|a| a == "--dry-run");
    let json = args.iter().any(|a| a == "--json");
    let yes = args.iter().any(|a| a == "--yes");
    let no_launch = args.iter().any(|a| a == "--no-launch");
    let no_uac = args.iter().any(|a| a == "--no-uac");
    let words: Vec<&str> = args
        .iter()
        .map(String::as_str)
        .filter(|a| !matches!(*a, "--yes" | "--dry-run" | "--json" | "--no-launch" | "--no-uac"))
        .collect();

    match words.as_slice() {
        ["list"] => {
            for p in PLUGINS {
                let st = if (p.installed)() { "installed" } else { "not installed" };
                let _ = writeln!(out, "{:<18}{st}", p.name);
            }
            0
        }
        ["install", names @ ..] if !names.is_empty() => {
            let indices = match install_indices(names) {
                Ok(v) => v,
                Err(n) => {
                    let _ = writeln!(out, "unknown plugin: {n}");
                    return 2;
                }
            };
            if dry_run && json {
                let items: Vec<String> = indices
                    .iter()
                    .map(|&i| {
                        let p = &PLUGINS[i];
                        format!("{{\"name\":{:?},\"warning\":{:?}}}", p.name, p.warn_en)
                    })
                    .collect();
                let _ = writeln!(out, "[{}]", items.join(","));
                return 0;
            }
            if !yes {
                for &i in &indices {
                    let _ = writeln!(out, "{}: {}", PLUGINS[i].name, PLUGINS[i].warn_en);
                }
                let _ = writeln!(out, "Pass --yes to apply.");
                return 2;
            }
            let mut failed = false;
            for i in indices {
                match install::install_plugin(i) {
                    Ok(msg) => { let _ = writeln!(out, "OK  {}: {msg}", PLUGINS[i].name); }
                    Err(e) => {
                        let _ = writeln!(out, "ERR {}: {e}", PLUGINS[i].name);
                        failed = true;
                    }
                }
            }
            if failed { 1 } else { 0 }
        }
        ["update", name] => {
            let list = if *name == "all" {
                (0..PLUGINS.len()).filter(|&i| (PLUGINS[i].installed)()).collect()
            } else if let Some(i) = plugin_index(name) {
                vec![i]
            } else {
                let _ = writeln!(out, "unknown plugin: {name}");
                return 2;
            };
            let mut failed = false;
            for i in list {
                match install::install_plugin(i) {
                    Ok(msg) => { let _ = writeln!(out, "OK  {}: {msg}", PLUGINS[i].name); }
                    Err(e) => {
                        let _ = writeln!(out, "ERR {}: {e}", PLUGINS[i].name);
                        failed = true;
                    }
                }
            }
            if failed { 1 } else { 0 }
        }
        ["uninstall", name] => {
            let Some(i) = plugin_index(name) else {
                let _ = writeln!(out, "unknown plugin: {name}");
                return 2;
            };
            match install::uninstall_plugin(i) {
                Ok(msg) => { let _ = writeln!(out, "OK  {name}: {msg}"); 0 }
                Err(e) => { let _ = writeln!(out, "ERR {name}: {e}"); 1 }
            }
        }
        ["rollback"] => {
            if !yes {
                let _ = writeln!(out, "Pass --yes to rollback all installed plugins.");
                return 2;
            }
            match install::rollback_all() {
                Ok(msg) => { let _ = writeln!(out, "{msg}"); 0 }
                Err(e) => { let _ = writeln!(out, "ERR: {e}"); 1 }
            }
        }
        ["try", rest @ ..] => {
            let mins = match install::trial_minutes(rest.first().copied()) {
                Some(m) => m,
                None => {
                    let _ = writeln!(out, "invalid minutes (1..=120)");
                    return 2;
                }
            };
            match install::trial(mins) {
                Ok(msg) => { let _ = writeln!(out, "{msg}"); 0 }
                Err(e) => { let _ = writeln!(out, "ERR: {e}"); 1 }
            }
        }
        ["auto"] => {
            let mut failed = false;
            for (i, plugin) in PLUGINS.iter().enumerate() {
                match install::install_plugin(i) {
                    Ok(msg) => { let _ = writeln!(out, "OK  {}: {msg}", plugin.name); }
                    Err(e) => {
                        let _ = writeln!(out, "WARN {}: {e}", plugin.name);
                        if !e.contains("Admin") && !e.contains("Registry") {
                            failed = true;
                        }
                    }
                }
            }
            if !no_uac
                && !winrust_common::win32::is_elevated()
                && let Ok(cur) = std::env::current_exe()
            {
                let _ = winrust_common::win32::open_shell(&cur.to_string_lossy(), Some("--set-taskmgr-admin"), true);
            }
            if !no_launch {
                let dir = install::install_dir();
                let _ = winrust_common::win32::open_shell(&dir.join("topbar.exe").to_string_lossy(), None, false);
                let _ = winrust_common::win32::open_shell(&dir.join("rs-launcher.exe").to_string_lossy(), Some("--background"), false);
                let _ = winrust_common::win32::open_shell(&dir.join("rust-settings.exe").to_string_lossy(), None, false);
            }
            if failed { 1 } else { 0 }
        }
        ["--set-defaults-admin"] | ["--set-taskmgr-admin"] => {
            let _ = winrust_common::sys_defaults::set_taskmgr_default(&install::install_dir(), true);
            0
        }
        ["--restore-taskmgr-admin"] | ["--restore-defaults-admin"] => {
            let _ = winrust_common::sys_defaults::restore_all_defaults();
            0
        }
        _ => {
            let _ = writeln!(out, "usage: plugin-launcher list | install <plugin>...|all --yes [--dry-run --json] | update <plugin>|all | uninstall <plugin> | rollback --yes | try [minutes] | auto");
            2
        }
    }
}
