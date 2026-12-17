//! Reversible Windows system default integrations for NovaShell.
//! - Folder/Drive default handler (`rust-explorer.exe`) via HKCU\Software\Classes (no Admin needed)
//! - Task Manager replacement (`rtaskmgr-win32.exe`) via HKLM IFEO `Debugger` (Admin required)
//! - Taskbar replacement (`topbar.exe`) + `NovaLaunch` resident startup via HKCU Run + AppConfig

use crate::config::AppConfig;
use crate::win32::{from_wide, hide_windows_taskbar, is_elevated, to_wide};
use std::path::{Path, PathBuf};
use std::ptr;
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::*;

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const SEARCH_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Search";
const BACKUP_HKCU: &str = "Software\\NovaShell\\Backup";
const BACKUP_HKLM: &str = "SOFTWARE\\NovaShell\\Backup";
const TASKMGR_IFEO: &str =
    "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Image File Execution Options\\taskmgr.exe";

const CLASS_TARGETS: [&str; 2] = ["Directory", "Drive"];

#[derive(Debug, Clone)]
pub struct DefaultsStatus {
    pub files_default: bool,
    pub taskmgr_default: bool,
    pub taskbar_replaced: bool,
    pub launcher_autostart: bool,
    pub bar_autostart: bool,
    pub elevated: bool,
}

pub fn installed_exe_dir() -> PathBuf {
    if let Ok(cur) = std::env::current_exe()
        && let Some(dir) = cur.parent()
        && dir.join("rust-explorer.exe").exists()
    {
        return dir.to_path_buf();
    }
    std::env::var_os("LOCALAPPDATA")
        .map(|p| PathBuf::from(p).join("Programs\\WinRust"))
        .unwrap_or_else(|| PathBuf::from("C:\\WinRust"))
}

pub fn query_status() -> DefaultsStatus {
    let cfg = AppConfig::load();
    let dir_cmd = reg_read_str(HKEY_CURRENT_USER, "Software\\Classes\\Directory\\shell\\open\\command", "")
        .unwrap_or_default()
        .to_lowercase();
    let drive_cmd = reg_read_str(HKEY_CURRENT_USER, "Software\\Classes\\Drive\\shell\\open\\command", "")
        .unwrap_or_default()
        .to_lowercase();
    let tm_dbg = reg_read_str(HKEY_LOCAL_MACHINE, TASKMGR_IFEO, "Debugger")
        .unwrap_or_default()
        .to_lowercase();

    DefaultsStatus {
        files_default: dir_cmd.contains("rust-explorer.exe") && drive_cmd.contains("rust-explorer.exe"),
        taskmgr_default: tm_dbg.contains("rtaskmgr-win32.exe"),
        taskbar_replaced: cfg.hide_windows_taskbar,
        launcher_autostart: reg_read_str(HKEY_CURRENT_USER, RUN_KEY, "WinRustLaunch").is_some(),
        bar_autostart: reg_read_str(HKEY_CURRENT_USER, RUN_KEY, "WinRustBar").is_some(),
        elevated: is_elevated(),
    }
}

/// Sets or restores `rust-explorer.exe` as the default handler for Folders (`Directory`) and Drives (`Drive`) in HKCU.
pub fn set_files_default(exe_dir: &Path, enable: bool) -> Result<(), String> {
    let exe = exe_dir.join("rust-explorer.exe");
    if enable && !exe.exists() {
        return Err(format!("Missing {}", exe.display()));
    }
    let cmd = format!("\"{}\" \"%1\"", exe.display());

    for cls in CLASS_TARGETS {
        let shell_key = format!("Software\\Classes\\{cls}\\shell");
        let open_key = format!("{shell_key}\\open");
        let cmd_key = format!("{open_key}\\command");
        let backup_name = format!("{cls}OpenCmd");

        if enable {
            if let Some(prev) = reg_read_str(HKEY_CURRENT_USER, &cmd_key, "")
                && !prev.to_lowercase().contains("rust-explorer.exe")
            {
                reg_write_str(HKEY_CURRENT_USER, BACKUP_HKCU, &backup_name, &prev)?;
            }
            reg_write_str(HKEY_CURRENT_USER, &shell_key, "", "open")?;
            reg_write_str(HKEY_CURRENT_USER, &cmd_key, "", &cmd)?;
            // Empty DelegateExecute overrides HKLM's Explorer COM delegate so command runs directly.
            reg_write_str(HKEY_CURRENT_USER, &cmd_key, "DelegateExecute", "")?;
        } else {
            let _ = reg_delete_value(HKEY_CURRENT_USER, &cmd_key, "DelegateExecute");
            if let Some(prev) = reg_read_str(HKEY_CURRENT_USER, BACKUP_HKCU, &backup_name) {
                let _ = reg_write_str(HKEY_CURRENT_USER, &cmd_key, "", &prev);
                let _ = reg_delete_value(HKEY_CURRENT_USER, BACKUP_HKCU, &backup_name);
            } else if reg_read_str(HKEY_CURRENT_USER, &cmd_key, "")
                .is_some_and(|v| v.to_lowercase().contains("rust-explorer.exe"))
            {
                let _ = reg_delete_tree(HKEY_CURRENT_USER, &open_key);
                if reg_read_str(HKEY_CURRENT_USER, &shell_key, "").as_deref() == Some("open") {
                    let _ = reg_delete_value(HKEY_CURRENT_USER, &shell_key, "");
                }
            }
        }
    }
    Ok(())
}

/// Sets or restores `rtaskmgr-win32.exe` as Task Manager replacement via HKLM IFEO `Debugger` (requires Admin).
pub fn set_taskmgr_default(exe_dir: &Path, enable: bool) -> Result<(), String> {
    let exe = exe_dir.join("rtaskmgr-win32.exe");
    if enable && !exe.exists() {
        return Err(format!("Missing {}", exe.display()));
    }
    if enable {
        if let Some(prev) = reg_read_str(HKEY_LOCAL_MACHINE, TASKMGR_IFEO, "Debugger")
            && !prev.to_lowercase().contains("rtaskmgr-win32.exe")
        {
            reg_write_str(HKEY_LOCAL_MACHINE, BACKUP_HKLM, "TaskMgrDebugger", &prev)?;
        }
        reg_write_str(
            HKEY_LOCAL_MACHINE,
            TASKMGR_IFEO,
            "Debugger",
            &format!("\"{}\"", exe.display()),
        )
    } else {
        if let Some(prev) = reg_read_str(HKEY_LOCAL_MACHINE, BACKUP_HKLM, "TaskMgrDebugger") {
            reg_write_str(HKEY_LOCAL_MACHINE, TASKMGR_IFEO, "Debugger", &prev)?;
            let _ = reg_delete_value(HKEY_LOCAL_MACHINE, BACKUP_HKLM, "TaskMgrDebugger");
        } else if reg_read_str(HKEY_LOCAL_MACHINE, TASKMGR_IFEO, "Debugger")
            .is_some_and(|v| v.to_lowercase().contains("rtaskmgr-win32.exe"))
        {
            reg_delete_value(HKEY_LOCAL_MACHINE, TASKMGR_IFEO, "Debugger")?;
        }
        Ok(())
    }
}

pub fn set_autostart(exe_dir: &Path, bar: bool, launch: bool) -> Result<(), String> {
    let _ = reg_delete_value(HKEY_CURRENT_USER, RUN_KEY, "NovaShellBar");
    let _ = reg_delete_value(HKEY_CURRENT_USER, RUN_KEY, "NovaShellLaunch");
    if bar {
        let p = exe_dir.join("topbar.exe");
        reg_write_str(HKEY_CURRENT_USER, RUN_KEY, "WinRustBar", &format!("\"{}\"", p.display()))?;
    } else {
        let _ = reg_delete_value(HKEY_CURRENT_USER, RUN_KEY, "WinRustBar");
    }
    if launch {
        let p = exe_dir.join("rs-launcher.exe");
        reg_write_str(
            HKEY_CURRENT_USER,
            RUN_KEY,
            "WinRustLaunch",
            &format!("\"{}\" --background", p.display()),
        )?;
    } else {
        let _ = reg_delete_value(HKEY_CURRENT_USER, RUN_KEY, "WinRustLaunch");
    }
    Ok(())
}

pub fn set_taskbar_replacement(enable: bool) -> Result<(), String> {
    let mut cfg = AppConfig::load();
    cfg.hide_windows_taskbar = enable;
    cfg.save()?;
    hide_windows_taskbar(enable);
    let _ = if enable {
        reg_write_dword(HKEY_CURRENT_USER, SEARCH_KEY, "SearchboxTaskbarMode", 0)
    } else {
        reg_delete_value(HKEY_CURRENT_USER, SEARCH_KEY, "SearchboxTaskbarMode")
    };
    Ok(())
}

pub fn apply_user_defaults(exe_dir: &Path) -> Vec<String> {
    let mut log = Vec::new();
    match set_files_default(exe_dir, true) {
        Ok(()) => log.push("OK  NovaFiles set as default folder & drive handler (HKCU)".into()),
        Err(e) => log.push(format!("ERR NovaFiles default: {e}")),
    }
    match set_autostart(exe_dir, true, true) {
        Ok(()) => log.push("OK  Autostart enabled for NovaBar & NovaLaunch".into()),
        Err(e) => log.push(format!("ERR Autostart: {e}")),
    }
    match set_taskbar_replacement(true) {
        Ok(()) => log.push("OK  NovaBar configured to replace Windows Taskbar".into()),
        Err(e) => log.push(format!("ERR Taskbar config: {e}")),
    }
    log
}

pub fn apply_all_defaults(exe_dir: &Path) -> Vec<String> {
    let mut log = apply_user_defaults(exe_dir);
    match set_taskmgr_default(exe_dir, true) {
        Ok(()) => log.push("OK  NovaTask set as Task Manager replacement (Ctrl+Shift+Esc)".into()),
        Err(e) => log.push(format!("WARN TaskMgr IFEO skipped (needs Admin): {e}")),
    }
    log
}

pub fn restore_all_defaults() -> Vec<String> {
    let mut log = Vec::new();
    let exe_dir = installed_exe_dir();
    match set_files_default(&exe_dir, false) {
        Ok(()) => log.push("OK  Restored default Windows Explorer folder/drive handler".into()),
        Err(e) => log.push(format!("WARN Restore folders: {e}")),
    }
    if is_elevated() || reg_read_str(HKEY_LOCAL_MACHINE, TASKMGR_IFEO, "Debugger").is_some_and(|v| v.to_lowercase().contains("rtaskmgr-win32.exe")) {
        match set_taskmgr_default(&exe_dir, false) {
            Ok(()) => log.push("OK  Restored default Windows Task Manager".into()),
            Err(e) => log.push(format!("WARN Restore TaskMgr (needs Admin): {e}")),
        }
    }
    let _ = set_autostart(&exe_dir, false, false);
    match set_taskbar_replacement(false) {
        Ok(()) => log.push("OK  Restored Windows Taskbar & Search box".into()),
        Err(e) => log.push(format!("WARN Restore Taskbar: {e}")),
    }
    log
}

fn reg_read_str(root: HKEY, sub: &str, name: &str) -> Option<String> {
    unsafe {
        let mut key: HKEY = ptr::null_mut();
        if RegOpenKeyExW(root, to_wide(sub).as_ptr(), 0, KEY_READ, &mut key) != ERROR_SUCCESS {
            return None;
        }
        let mut ty = 0u32;
        let mut bytes = 0u32;
        let wname = to_wide(name);
        let rc = RegQueryValueExW(key, wname.as_ptr(), ptr::null(), &mut ty, ptr::null_mut(), &mut bytes);
        if rc != ERROR_SUCCESS || (ty != REG_SZ && ty != REG_EXPAND_SZ) || bytes == 0 {
            RegCloseKey(key);
            return None;
        }
        let mut buf = vec![0u16; (bytes as usize / 2) + 1];
        let rc = RegQueryValueExW(key, wname.as_ptr(), ptr::null(), &mut ty, buf.as_mut_ptr() as *mut u8, &mut bytes);
        RegCloseKey(key);
        if rc == ERROR_SUCCESS { Some(from_wide(&buf)) } else { None }
    }
}

fn reg_write_str(root: HKEY, sub: &str, name: &str, val: &str) -> Result<(), String> {
    unsafe {
        let mut key: HKEY = ptr::null_mut();
        let rc = RegCreateKeyExW(root, to_wide(sub).as_ptr(), 0, ptr::null(), 0, KEY_SET_VALUE, ptr::null(), &mut key, ptr::null_mut());
        if rc != ERROR_SUCCESS {
            return Err(format!("Registry write failed ({rc})"));
        }
        let wval = to_wide(val);
        let rc = RegSetValueExW(key, to_wide(name).as_ptr(), 0, REG_SZ, wval.as_ptr() as *const u8, (wval.len() * 2) as u32);
        RegCloseKey(key);
        if rc == ERROR_SUCCESS { Ok(()) } else { Err(format!("RegSetValueExW failed ({rc})")) }
    }
}

fn reg_write_dword(root: HKEY, sub: &str, name: &str, val: u32) -> Result<(), String> {
    unsafe {
        let mut key: HKEY = ptr::null_mut();
        let rc = RegCreateKeyExW(root, to_wide(sub).as_ptr(), 0, ptr::null(), 0, KEY_SET_VALUE, ptr::null(), &mut key, ptr::null_mut());
        if rc != ERROR_SUCCESS {
            return Err(format!("Registry write failed ({rc})"));
        }
        let bytes = val.to_le_bytes();
        let rc = RegSetValueExW(key, to_wide(name).as_ptr(), 0, REG_DWORD, bytes.as_ptr(), 4);
        RegCloseKey(key);
        if rc == ERROR_SUCCESS { Ok(()) } else { Err(format!("RegSetValueExW failed ({rc})")) }
    }
}

fn reg_delete_value(root: HKEY, sub: &str, name: &str) -> Result<(), String> {
    unsafe {
        let mut key: HKEY = ptr::null_mut();
        let rc = RegOpenKeyExW(root, to_wide(sub).as_ptr(), 0, KEY_SET_VALUE, &mut key);
        if rc != ERROR_SUCCESS {
            return Err(format!("RegOpenKeyExW failed ({rc})"));
        }
        let rc = RegDeleteValueW(key, to_wide(name).as_ptr());
        RegCloseKey(key);
        if rc == ERROR_SUCCESS { Ok(()) } else { Err(format!("RegDeleteValueW failed ({rc})")) }
    }
}

fn reg_delete_tree(root: HKEY, sub: &str) -> Result<(), String> {
    unsafe {
        let rc = RegDeleteTreeW(root, to_wide(sub).as_ptr());
        if rc == ERROR_SUCCESS { Ok(()) } else { Err(format!("RegDeleteTreeW failed ({rc})")) }
    }
}
