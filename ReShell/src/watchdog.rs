//! ReShell safety net: watches `topbar.exe` when the Windows taskbar is hidden.
//! If `topbar` disappears twice in a row (~6s), restores the Windows taskbar immediately.

use std::{thread, time::Duration};
use winrust_common::{AppConfig, win32};

pub fn run() {
    let mut missed = 0u8;
    loop {
        thread::sleep(Duration::from_secs(3));
        let cfg = AppConfig::load();
        if !cfg.hide_windows_taskbar {
            missed = 0;
            continue;
        }
        if win32::is_process_running("topbar.exe") {
            missed = 0;
        } else {
            missed = missed.saturating_add(1);
            if missed >= 2 {
                win32::hide_windows_taskbar(false);
                // Try restarting topbar once if installed next to reshell.exe
                if let Ok(cur) = std::env::current_exe()
                    && let Some(dir) = cur.parent()
                {
                    let bar = dir.join("topbar.exe");
                    if bar.is_file() {
                        let _ = win32::open_shell(&bar.to_string_lossy(), None, false);
                    }
                }
                missed = 0;
            }
        }
    }
}
