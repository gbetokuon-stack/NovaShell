//! Startup apps from the Run registry keys. Disabling moves the value into
//! HKCU\Software\NovaShell\DisabledRun\<scope> so it can be restored exactly.

use novashell_common::win32::{from_wide, to_wide};
use std::ptr;
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scope {
    User,
    Machine,
}

impl Scope {
    pub fn label(self) -> &'static str {
        match self {
            Scope::User => "HKCU",
            Scope::Machine => "HKLM",
        }
    }
    fn root(self) -> HKEY {
        match self {
            Scope::User => HKEY_CURRENT_USER,
            Scope::Machine => HKEY_LOCAL_MACHINE,
        }
    }
    fn backup_sub(self) -> String {
        format!("Software\\NovaShell\\DisabledRun\\{}", self.label())
    }
}

#[derive(Clone, Debug)]
pub struct StartupItem {
    pub name: String,
    pub command: String,
    pub scope: Scope,
    pub enabled: bool,
}

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

fn read_values(root: HKEY, sub: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    unsafe {
        let mut key: HKEY = ptr::null_mut();
        if RegOpenKeyExW(root, to_wide(sub).as_ptr(), 0, KEY_READ, &mut key) != ERROR_SUCCESS {
            return out;
        }
        for i in 0.. {
            let mut name = vec![0u16; 512];
            let mut name_len = name.len() as u32;
            let mut data = vec![0u16; 2048];
            let mut data_len = (data.len() * 2) as u32;
            let mut ty = 0u32;
            let rc = RegEnumValueW(key, i, name.as_mut_ptr(), &mut name_len, ptr::null(), &mut ty, data.as_mut_ptr() as *mut u8, &mut data_len);
            if rc != ERROR_SUCCESS {
                break;
            }
            if ty == REG_SZ || ty == REG_EXPAND_SZ {
                out.push((from_wide(&name[..name_len as usize]), from_wide(&data[..(data_len as usize / 2)])));
            }
        }
        RegCloseKey(key);
    }
    out
}

fn write_value(root: HKEY, sub: &str, name: &str, val: &str) -> Result<(), String> {
    unsafe {
        let mut key: HKEY = ptr::null_mut();
        let rc = RegCreateKeyExW(root, to_wide(sub).as_ptr(), 0, ptr::null(), 0, KEY_WRITE, ptr::null(), &mut key, ptr::null_mut());
        if rc != ERROR_SUCCESS {
            return Err(format!("Registry access denied ({rc}) — run as administrator for HKLM"));
        }
        let data = to_wide(val);
        let rc = RegSetValueExW(key, to_wide(name).as_ptr(), 0, REG_SZ, data.as_ptr() as *const u8, (data.len() * 2) as u32);
        RegCloseKey(key);
        if rc == ERROR_SUCCESS { Ok(()) } else { Err(format!("RegSetValueEx failed ({rc})")) }
    }
}

fn delete_value(root: HKEY, sub: &str, name: &str) -> Result<(), String> {
    unsafe {
        let mut key: HKEY = ptr::null_mut();
        let rc = RegOpenKeyExW(root, to_wide(sub).as_ptr(), 0, KEY_SET_VALUE, &mut key);
        if rc != ERROR_SUCCESS {
            return Err(format!("Registry access denied ({rc})"));
        }
        let rc = RegDeleteValueW(key, to_wide(name).as_ptr());
        RegCloseKey(key);
        if rc == ERROR_SUCCESS { Ok(()) } else { Err(format!("RegDeleteValue failed ({rc})")) }
    }
}

pub fn list() -> Vec<StartupItem> {
    let mut out = Vec::new();
    for scope in [Scope::User, Scope::Machine] {
        for (name, command) in read_values(scope.root(), RUN) {
            out.push(StartupItem { name, command, scope, enabled: true });
        }
        for (name, command) in read_values(HKEY_CURRENT_USER, &scope.backup_sub()) {
            out.push(StartupItem { name, command, scope, enabled: false });
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

pub fn set_enabled(item: &StartupItem, enable: bool) -> Result<(), String> {
    let backup = item.scope.backup_sub();
    if enable {
        write_value(item.scope.root(), RUN, &item.name, &item.command)?;
        delete_value(HKEY_CURRENT_USER, &backup, &item.name)
    } else {
        // remove first: if that fails (no admin for HKLM) nothing has changed
        delete_value(item.scope.root(), RUN, &item.name)?;
        write_value(HKEY_CURRENT_USER, &backup, &item.name, &item.command)
    }
}
