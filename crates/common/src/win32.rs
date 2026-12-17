use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows_sys::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
};
use windows_sys::Win32::System::ProcessStatus::GetModuleBaseNameW;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION, ProcessPowerThrottling,
    SetProcessInformation,
};
use windows_sys::Win32::UI::Shell::{
    FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FO_DELETE, SHFILEOPSTRUCTW,
    SHFileOperationW, ShellExecuteW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain([0]).collect()
}

pub fn from_wide(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

/// Applies Windows 11 rounded corners, immersive dark mode, and Mica/Acrylic backdrop to an HWND.
pub fn apply_dwm_backdrop(hwnd: isize, dark: bool, enable_mica: bool) {
    if hwnd == 0 {
        return;
    }
    let hwnd = hwnd as HWND;
    unsafe {
        let dark_val: i32 = if dark { 1 } else { 0 };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &dark_val as *const _ as *const _,
            4,
        );
        // DWMWCP_ROUND = 2
        let corner: i32 = 2;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            &corner as *const _ as *const _,
            4,
        );
        if enable_mica {
            // DWMSBT_TRANSIENTWINDOW = 3 (Acrylic), DWMSBT_MAINWINDOW = 2 (Mica)
            let backdrop: i32 = 3;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE as u32,
                &backdrop as *const _ as *const _,
                4,
            );
        }
    }
}

pub fn extract_hwnd_from_cc(cc: &eframe::CreationContext<'_>) -> Option<isize> {
    use raw_window_handle::HasWindowHandle;
    let handle = cc.window_handle().ok()?;
    match handle.as_raw() {
        raw_window_handle::RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

#[derive(Debug, Clone)]
pub struct WindowInfo {
    pub hwnd: isize,
    pub pid: u32,
    pub title: String,
    pub exe_name: String,
    pub minimized: bool,
    pub active: bool,
}

pub fn enum_taskbar_windows() -> Vec<WindowInfo> {
    struct Ctx {
        fg: HWND,
        list: Vec<WindowInfo>,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = unsafe { &mut *(lparam as *mut Ctx) };
        if unsafe { IsWindowVisible(hwnd) } == 0 {
            return 1;
        }
        let ex_style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
        if ex_style & WS_EX_TOOLWINDOW != 0 {
            return 1;
        }
        if unsafe { GetWindow(hwnd, GW_OWNER) } != ptr::null_mut() && (ex_style & WS_EX_APPWINDOW == 0) {
            return 1;
        }
        let mut cloak: i32 = 0;
        let _ = unsafe {
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED as u32,
                &mut cloak as *mut _ as *mut _,
                4,
            )
        };
        if cloak != 0 {
            return 1;
        }

        let len = unsafe { GetWindowTextLengthW(hwnd) };
        if len <= 0 {
            return 1;
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        let title = from_wide(&buf);
        if title.is_empty()
            || title == "Program Manager"
            || title == "Windows Input Experience"
            || title.starts_with("NovaBar")
            || title.starts_with("NovaLaunch")
        {
            return 1;
        }

        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        let exe_name = process_exe_name(pid);
        let minimized = unsafe { IsIconic(hwnd) } != 0;

        ctx.list.push(WindowInfo {
            hwnd: hwnd as isize,
            pid,
            title,
            exe_name,
            minimized,
            active: hwnd == ctx.fg,
        });
        1
    }

    let mut ctx = Ctx {
        fg: unsafe { GetForegroundWindow() },
        list: Vec::new(),
    };
    unsafe {
        EnumWindows(Some(enum_proc), &mut ctx as *mut _ as LPARAM);
    }
    ctx.list
}

pub fn process_exe_name(pid: u32) -> String {
    if pid == 0 {
        return String::new();
    }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 260];
        let n = GetModuleBaseNameW(h, ptr::null_mut(), buf.as_mut_ptr(), buf.len() as u32);
        CloseHandle(h);
        if n > 0 {
            String::from_utf16_lossy(&buf[..n as usize])
        } else {
            String::new()
        }
    }
}

pub fn focus_or_toggle_window(hwnd: isize, currently_active: bool) {
    let h = hwnd as HWND;
    unsafe {
        if IsIconic(h) != 0 {
            ShowWindow(h, SW_RESTORE);
            force_foreground(hwnd);
        } else if currently_active {
            ShowWindow(h, SW_MINIMIZE);
        } else {
            ShowWindow(h, SW_SHOW);
            force_foreground(hwnd);
        }
    }
}

/// Brings a window to foreground reliably even when invoked from a background hotkey thread.
pub fn force_foreground(hwnd: isize) {
    let h = hwnd as HWND;
    if h.is_null() {
        return;
    }
    unsafe {
        let fg = GetForegroundWindow();
        let fg_tid = if fg.is_null() { 0 } else { GetWindowThreadProcessId(fg, ptr::null_mut()) };
        let cur_tid = windows_sys::Win32::System::Threading::GetCurrentThreadId();
        let attached = fg_tid != 0 && fg_tid != cur_tid && windows_sys::Win32::System::Threading::AttachThreadInput(cur_tid, fg_tid, 1) != 0;
        ShowWindow(h, SW_SHOW);
        SetForegroundWindow(h);
        BringWindowToTop(h);
        if attached {
            windows_sys::Win32::System::Threading::AttachThreadInput(cur_tid, fg_tid, 0);
        }
    }
}

pub fn close_window(hwnd: isize) {
    unsafe {
        PostMessageW(hwnd as HWND, WM_CLOSE, 0, 0);
    }
}

pub fn hide_windows_taskbar(hide: bool) {
    let cmd = if hide { SW_HIDE } else { SW_SHOW };
    for class in ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"] {
        let w = to_wide(class);
        let h = unsafe { FindWindowW(w.as_ptr(), ptr::null()) };
        if !h.is_null() {
            unsafe { ShowWindow(h, cmd) };
        }
    }
}

pub struct TaskbarGuard {
    pub hid_taskbar: bool,
}

impl Drop for TaskbarGuard {
    fn drop(&mut self) {
        if self.hid_taskbar {
            hide_windows_taskbar(false);
        }
    }
}

pub fn screen_size() -> (f32, f32) {
    unsafe {
        let w = GetSystemMetrics(SM_CXSCREEN) as f32;
        let h = GetSystemMetrics(SM_CYSCREEN) as f32;
        (w.max(800.0), h.max(600.0))
    }
}

pub fn open_shell(target: &str, args: Option<&str>, run_as_admin: bool) -> Result<(), String> {
    let verb = to_wide(if run_as_admin { "runas" } else { "open" });
    let file = to_wide(target);
    let params = args.map(to_wide);
    let params_ptr = params.as_ref().map_or(ptr::null(), |v| v.as_ptr());
    let rc = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            params_ptr,
            ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if (rc as isize) <= 32 {
        Err(format!("Failed to launch {target} (code {})", rc as isize))
    } else {
        Ok(())
    }
}

pub fn open_sib_exe(exe_name: &str, args: Option<&str>) -> Result<(), String> {
    if let Ok(cur) = std::env::current_exe() {
        if let Some(dir) = cur.parent() {
            let candidate = dir.join(exe_name);
            if candidate.exists() {
                return open_shell(&candidate.to_string_lossy(), args, false);
            }
        }
    }
    open_shell(exe_name, args, false)
}

pub fn move_to_recycle_bin(path: &Path) -> Result<(), String> {
    let mut from: Vec<u16> = path.as_os_str().encode_wide().collect();
    from.push(0);
    from.push(0); // double-null terminated
    let mut op = SHFILEOPSTRUCTW {
        hwnd: ptr::null_mut(),
        wFunc: FO_DELETE,
        pFrom: from.as_ptr(),
        pTo: ptr::null(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT) as u16,
        fAnyOperationsAborted: 0,
        hNameMappings: ptr::null_mut(),
        lpszProgressTitle: ptr::null(),
    };
    let rc = unsafe { SHFileOperationW(&mut op) };
    if rc == 0 {
        Ok(())
    } else {
        Err(format!("Recycle Bin move failed (code {rc})"))
    }
}

#[derive(Debug, Clone)]
pub struct DriveInfo {
    pub letter: char,
    pub root: String,
    pub label: String,
    pub fs_name: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub removable: bool,
}

pub fn list_drives() -> Vec<DriveInfo> {
    let mask = unsafe { GetLogicalDrives() };
    let mut out = Vec::new();
    for i in 0..26u32 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let letter = (b'A' + i as u8) as char;
        let root = format!("{letter}:\\");
        let root_w = to_wide(&root);
        let dtype = unsafe { GetDriveTypeW(root_w.as_ptr()) };
        if dtype != 2 && dtype != 3 && dtype != 4 {
            continue;
        }
        let mut free_avail = 0u64;
        let mut total = 0u64;
        let mut total_free = 0u64;
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                root_w.as_ptr(),
                &mut free_avail,
                &mut total,
                &mut total_free,
            )
        };
        if ok == 0 || total == 0 {
            continue;
        }
        let mut vol_buf = [0u16; 128];
        let mut fs_buf = [0u16; 64];
        unsafe {
            GetVolumeInformationW(
                root_w.as_ptr(),
                vol_buf.as_mut_ptr(),
                vol_buf.len() as u32,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                fs_buf.as_mut_ptr(),
                fs_buf.len() as u32,
            );
        }
        out.push(DriveInfo {
            letter,
            root,
            label: from_wide(&vol_buf),
            fs_name: from_wide(&fs_buf),
            total_bytes: total,
            free_bytes: total_free,
            removable: dtype == 2,
        });
    }
    out
}

pub fn set_process_efficiency_mode(pid: u32, enable: bool) -> Result<(), String> {
    unsafe {
        let h = OpenProcess(PROCESS_SET_INFORMATION, 0, pid);
        if h.is_null() {
            return Err(format!("OpenProcess failed ({})", GetLastError()));
        }
        let state = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            StateMask: if enable {
                PROCESS_POWER_THROTTLING_EXECUTION_SPEED
            } else {
                0
            },
        };
        let ok = SetProcessInformation(
            h,
            ProcessPowerThrottling,
            &state as *const _ as *const _,
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        );
        CloseHandle(h);
        if ok == 0 {
            Err(format!("SetProcessInformation failed ({})", GetLastError()))
        } else {
            Ok(())
        }
    }
}

pub fn is_elevated() -> bool {
    unsafe {
        let mut token: HANDLE = ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elev = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut ret_len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elev as *mut _ as *mut _,
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        );
        CloseHandle(token);
        ok != 0 && elev.TokenIsElevated != 0
    }
}

pub fn lock_workstation() {
    unsafe {
        windows_sys::Win32::System::Shutdown::LockWorkStation();
    }
}

/// Checks Windows Personalize `AppsUseLightTheme` (false = dark mode, true = light mode).
pub fn windows_uses_light_theme() -> bool {
    use windows_sys::Win32::System::Registry::*;
    unsafe {
        let mut key: HKEY = ptr::null_mut();
        let sub = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        if RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_READ, &mut key) != ERROR_SUCCESS {
            return false;
        }
        let mut val = 0u32;
        let mut sz = 4u32;
        let mut ty = 0u32;
        let rc = RegQueryValueExW(
            key,
            to_wide("AppsUseLightTheme").as_ptr(),
            ptr::null(),
            &mut ty,
            &mut val as *mut _ as *mut u8,
            &mut sz,
        );
        RegCloseKey(key);
        rc == ERROR_SUCCESS && ty == REG_DWORD && val != 0
    }
}

/// Fast Toolhelp32 check whether any process matching `exe_name` (case-insensitive) is currently running.
pub fn is_process_running(exe_name: &str) -> bool {
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return false;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut found = false;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                if name.eq_ignore_ascii_case(exe_name) {
                    found = true;
                    break;
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
        found
    }
}
