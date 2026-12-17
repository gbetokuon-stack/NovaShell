//! Native icon extraction (HICON -> RGBA) for windows and files.

use std::collections::HashMap;
use std::sync::Mutex;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL;
use windows_sys::Win32::UI::Shell::{SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_USEFILEATTRIBUTES, SHGetFileInfoW};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub struct Rgba {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

/// Converts an HICON into straight RGBA pixels.
///
/// # Safety
/// `hicon` must be null or a valid Win32 `HICON` handle.
pub unsafe fn hicon_to_rgba(hicon: HICON) -> Option<Rgba> {
    if hicon.is_null() {
        return None;
    }
    unsafe {
        let mut info: ICONINFO = std::mem::zeroed();
        if GetIconInfo(hicon, &mut info) == 0 {
            return None;
        }
        let mut bm: BITMAP = std::mem::zeroed();
        let color = if !info.hbmColor.is_null() { info.hbmColor } else { info.hbmMask };
        GetObjectW(color, std::mem::size_of::<BITMAP>() as i32, &mut bm as *mut _ as *mut _);
        let (w, h) = (bm.bmWidth.max(1) as usize, bm.bmHeight.max(1) as usize);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w as i32;
        bi.bmiHeader.biHeight = -(h as i32);
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB;
        let mut px = vec![0u8; w * h * 4];
        let dc = GetDC(std::ptr::null_mut());
        let ok = GetDIBits(dc, color, 0, h as u32, px.as_mut_ptr() as *mut _, &mut bi, DIB_RGB_COLORS);
        ReleaseDC(std::ptr::null_mut(), dc);
        if !info.hbmColor.is_null() {
            DeleteObject(info.hbmColor);
        }
        if !info.hbmMask.is_null() {
            DeleteObject(info.hbmMask);
        }
        if ok == 0 || info.hbmColor.is_null() {
            return None;
        }
        let has_alpha = px.as_chunks::<4>().0.iter().any(|c| c[3] != 0);
        for c in px.as_chunks_mut::<4>().0 {
            c.swap(0, 2); // BGRA -> RGBA
            if !has_alpha {
                c[3] = 255;
            }
        }
        Some(Rgba { w, h, px })
    }
}

pub fn window_icon(hwnd: isize) -> Option<Rgba> {
    let h = hwnd as HWND;
    unsafe {
        let mut res: usize = 0;
        if SendMessageTimeoutW(h, WM_GETICON, ICON_BIG as usize, 0, SMTO_ABORTIFHUNG, 25, &mut res) != 0 && res != 0 {
            return hicon_to_rgba(res as HICON);
        }
        let cls = GetClassLongPtrW(h, GCLP_HICON) as HICON;
        if !cls.is_null() {
            return hicon_to_rgba(cls);
        }
        if SendMessageTimeoutW(h, WM_GETICON, ICON_SMALL2 as usize, 0, SMTO_ABORTIFHUNG, 25, &mut res) != 0 && res != 0 {
            return hicon_to_rgba(res as HICON);
        }
        None
    }
}

/// Shell icon for a path (or for an extension when `by_ext` is true, without touching the disk).
pub fn file_icon(path: &str, by_ext: bool) -> Option<Rgba> {
    let w = crate::win32::to_wide(path);
    unsafe {
        let mut sfi: SHFILEINFOW = std::mem::zeroed();
        let mut flags = SHGFI_ICON | SHGFI_LARGEICON;
        if by_ext {
            flags |= SHGFI_USEFILEATTRIBUTES;
        }
        let r = SHGetFileInfoW(w.as_ptr(), FILE_ATTRIBUTE_NORMAL, &mut sfi, std::mem::size_of::<SHFILEINFOW>() as u32, flags);
        if r == 0 || sfi.hIcon.is_null() {
            return None;
        }
        let out = hicon_to_rgba(sfi.hIcon);
        DestroyIcon(sfi.hIcon);
        out
    }
}

/// Caches egui textures by key so icons are converted once.
#[derive(Default)]
pub struct IconCache {
    map: Mutex<HashMap<String, Option<egui::TextureHandle>>>,
}

impl IconCache {
    pub fn get(&self, ctx: &egui::Context, key: &str, load: impl FnOnce() -> Option<Rgba>) -> Option<egui::TextureHandle> {
        let mut m = self.map.lock().unwrap();
        if let Some(t) = m.get(key) {
            return t.clone();
        }
        let tex = load().map(|r| {
            let img = egui::ColorImage::from_rgba_unmultiplied([r.w, r.h], &r.px);
            ctx.load_texture(key, img, egui::TextureOptions::LINEAR)
        });
        m.insert(key.to_string(), tex.clone());
        tex
    }
}
