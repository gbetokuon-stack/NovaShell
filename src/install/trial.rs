//! Trial mode: runs `topbar.exe` from a temporary directory, then closes it and restores the Windows taskbar.
use crate::install::*;
use std::process::Command;

pub(crate) fn trial_minutes(arg: Option<&str>) -> Option<u64> {
    match arg {
        None => Some(15),
        Some(a) => a.parse().ok().filter(|m| (1..=120).contains(m)),
    }
}

pub(crate) fn trial(minutes: u64) -> Result<String, String> {
    if topbar_installed() || winrust_common::win32::is_process_running("topbar.exe") {
        return Err("topbar is already installed or running".into());
    }
    with_payload(&["topbar.exe"], |d| {
        let bar = d.join("topbar.exe");
        if !winrust_common::win32::open_shell(&bar.to_string_lossy(), None, false).is_ok() {
            return Err("could not launch topbar".into());
        }
        std::thread::sleep(std::time::Duration::from_secs(minutes.min(1) * 2));
        kill_exe("topbar.exe");
        let _ = Command::new(&bar).arg("--restore").status();
        winrust_common::win32::hide_windows_taskbar(false);
        Ok(format!("Trial ran ({minutes} min cap) and restored Windows taskbar"))
    })
}
