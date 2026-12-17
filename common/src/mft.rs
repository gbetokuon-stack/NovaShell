use std::collections::HashMap;
use std::mem::size_of;
use std::ptr;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Ioctl::*;

pub const REF_MASK: u64 = 0xFFFF_FFFF_FFFF;
pub const ROOT_REF: u32 = 5;

#[derive(Debug, Clone)]
pub struct VolumeEntry {
    pub parent: u32,
    pub name: String,
    pub dir: bool,
    pub alloc: u64,
    pub logical: u64,
}

#[inline]
fn rd(b: &[u8], o: usize, n: usize) -> Option<u64> {
    let s = b.get(o..o.checked_add(n)?)?;
    Some(s.iter().rev().fold(0u64, |a, &x| (a << 8) | x as u64))
}

fn fixup(b: &mut [u8]) -> Option<()> {
    if b.get(..4)? != b"FILE" {
        return None;
    }
    let uo = rd(b, 4, 2)? as usize;
    let uc = rd(b, 6, 2)? as usize;
    let seq = [*b.get(uo)?, *b.get(uo + 1)?];
    for i in 1..uc {
        let end = i * 512 - 2;
        if end + 2 > b.len() {
            break;
        }
        if b[end..end + 2] != seq {
            return None;
        }
        let x = *b.get(uo + 2 * i)?;
        let y = *b.get(uo + 2 * i + 1)?;
        b[end] = x;
        b[end + 1] = y;
    }
    Some(())
}

fn data_runs(b: &[u8]) -> Option<Vec<(u64, u64)>> {
    let mut o = rd(b, 0x14, 2)? as usize;
    loop {
        let ty = rd(b, o, 4)?;
        let len = rd(b, o + 4, 4)? as usize;
        if ty == 0xFFFF_FFFF || len == 0 {
            return None;
        }
        if ty == 0x80 && rd(b, o + 8, 1)? != 0 && rd(b, o + 9, 1)? == 0 {
            break;
        }
        o += len;
    }
    let mut p = o + rd(b, o + 0x20, 2)? as usize;
    let mut lcn = 0i64;
    let mut runs = Vec::new();
    while let Some(&h) = b.get(p) {
        if h == 0 {
            break;
        }
        let ln = (h & 15) as usize;
        let on = (h >> 4) as usize;
        if ln > 8 || on > 8 {
            return None;
        }
        let clusters = rd(b, p + 1, ln)?;
        let off = rd(b, p + 1 + ln, on)?;
        let shift = 64 - 8 * on as u32;
        let delta = if on == 0 {
            0
        } else {
            ((off << shift) as i64) >> shift
        };
        lcn = lcn.checked_add(delta)?;
        runs.push((if on == 0 { 0 } else { lcn as u64 }, clusters));
        p += 1 + ln + on;
    }
    Some(runs)
}

fn decode_entry(b: &mut [u8]) -> Option<(u64, VolumeEntry)> {
    fixup(b)?;
    let flags = rd(b, 0x16, 2)?;
    if flags & 1 == 0 {
        return None;
    }
    let base = rd(b, 0x20, 8)? & REF_MASK;
    let used = (rd(b, 0x18, 4)? as usize).min(b.len());
    let mut o = rd(b, 0x14, 2)? as usize;
    let mut name: Option<String> = None;
    let mut parent = 0u32;
    let mut ns = 2u64;
    let mut alloc = 0u64;
    let mut logical = 0u64;

    while o + 8 <= used {
        let ty = rd(b, o, 4)?;
        let len = rd(b, o + 4, 4)? as usize;
        if ty == 0xFFFF_FFFF || len == 0 || o + len > used {
            break;
        }
        let nonres = rd(b, o + 8, 1)? != 0;
        if ty == 0x30 && !nonres {
            let c = o + rd(b, o + 0x14, 2)? as usize;
            let n = rd(b, c + 0x41, 1)?;
            if name.is_none() || (ns == 2 && n != 2) {
                let nl = rd(b, c + 0x40, 1)? as usize;
                let u16s: Vec<u16> = (0..nl)
                    .map(|i| rd(b, c + 0x42 + 2 * i, 2).unwrap_or(0) as u16)
                    .collect();
                name = Some(String::from_utf16_lossy(&u16s));
                parent = (rd(b, c, 8)? & REF_MASK) as u32;
                ns = n;
            }
        } else if ty == 0x80 {
            if !nonres {
                logical += rd(b, o + 0x10, 4)?;
            } else if rd(b, o + 0x10, 8)? == 0 {
                alloc += rd(b, o + 0x28, 8)?;
                logical += rd(b, o + 0x30, 8)?;
            }
        }
        o += len;
    }

    Some((
        base,
        VolumeEntry {
            parent,
            name: name.unwrap_or_default(),
            dir: flags & 2 != 0,
            alloc,
            logical,
        },
    ))
}

fn fold_entry(recs: &mut HashMap<u32, VolumeEntry>, id: u32, r: VolumeEntry) {
    match recs.entry(id) {
        std::collections::hash_map::Entry::Vacant(v) => {
            v.insert(r);
        }
        std::collections::hash_map::Entry::Occupied(o) => {
            let e = o.into_mut();
            if e.name.is_empty() {
                e.name = r.name;
                e.parent = r.parent;
            }
            e.dir |= r.dir;
            e.alloc += r.alloc;
            e.logical += r.logical;
        }
    }
}

/// Reads the NTFS $MFT directly for instant scanning (requires Administrator privileges).
pub fn scan_volume(drive: char) -> Result<HashMap<u32, VolumeEntry>, String> {
    let path: Vec<u16> = format!("\\\\.\\{drive}:").encode_utf16().chain([0]).collect();
    let h = unsafe {
        CreateFileW(
            path.as_ptr(),
            GENERIC_READ,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            ptr::null(),
            OPEN_EXISTING,
            0,
            ptr::null_mut(),
        )
    };
    if h == INVALID_HANDLE_VALUE {
        return Err(format!(
            "Cannot open volume {drive}: (admin required), code {}",
            unsafe { GetLastError() }
        ));
    }

    struct HandleGuard(HANDLE);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            unsafe { CloseHandle(self.0) };
        }
    }
    let _guard = HandleGuard(h);

    let mut vd: NTFS_VOLUME_DATA_BUFFER = unsafe { std::mem::zeroed() };
    let mut n = 0u32;
    let ok = unsafe {
        DeviceIoControl(
            h,
            FSCTL_GET_NTFS_VOLUME_DATA,
            ptr::null(),
            0,
            &mut vd as *mut _ as *mut _,
            size_of::<NTFS_VOLUME_DATA_BUFFER>() as u32,
            &mut n,
            ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Err(format!("{drive}: is not NTFS (err {})", unsafe {
            GetLastError()
        }));
    }

    let rs = vd.BytesPerFileRecordSegment as usize;
    let cl = vd.BytesPerCluster as u64;
    let mut out = vec![0u8; 12 + rs];
    let inp = NTFS_FILE_RECORD_INPUT_BUFFER {
        FileReferenceNumber: 0,
    };
    let ok = unsafe {
        DeviceIoControl(
            h,
            FSCTL_GET_NTFS_FILE_RECORD,
            &inp as *const _ as *const _,
            size_of::<NTFS_FILE_RECORD_INPUT_BUFFER>() as u32,
            out.as_mut_ptr() as *mut _,
            out.len() as u32,
            &mut n,
            ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Err(format!("Cannot read $MFT record 0 (err {})", unsafe {
            GetLastError()
        }));
    }

    let rec0 = &out[12..12 + rs];
    let runs = data_runs(rec0).ok_or_else(|| "Invalid $MFT data runs".to_string())?;
    let mut recs = HashMap::with_capacity(64_000);
    let mut idx = 0u32;
    let mut buf = vec![0u8; 1024 * 1024];

    for (lcn, clusters) in runs {
        let mut rem = clusters * cl;
        let mut off = lcn * cl;
        while rem > 0 {
            let want = (rem.min(buf.len() as u64) as usize / rs) * rs;
            if want == 0 {
                break;
            }
            let hi = (off >> 32) as i32;
            let mut hi_mut = hi;
            let lo = (off & 0xFFFF_FFFF) as i32;
            unsafe { SetFilePointer(h, lo, &mut hi_mut, FILE_BEGIN) };
            let mut got = 0u32;
            let read_ok =
                unsafe { ReadFile(h, buf.as_mut_ptr(), want as u32, &mut got, ptr::null_mut()) };
            if read_ok == 0 || got == 0 {
                break;
            }
            let aligned = (got as usize / rs) * rs;
            for chunk in buf[..aligned].chunks_exact_mut(rs) {
                if let Some((base, rec)) = decode_entry(chunk) {
                    let target = if base == 0 { idx } else { base as u32 };
                    fold_entry(&mut recs, target, rec);
                }
                idx = idx.saturating_add(1);
            }
            off += aligned as u64;
            rem -= aligned as u64;
        }
    }

    Ok(recs)
}

/// Reconstructs full paths from an MFT map.
pub fn resolve_paths(drive: char, recs: &HashMap<u32, VolumeEntry>) -> Vec<(String, bool, u64)> {
    let mut cache: HashMap<u32, String> = HashMap::with_capacity(recs.len() / 8);
    cache.insert(ROOT_REF, format!("{drive}:"));

    fn build_path(
        id: u32,
        recs: &HashMap<u32, VolumeEntry>,
        cache: &mut HashMap<u32, String>,
        depth: u8,
    ) -> Option<String> {
        if let Some(p) = cache.get(&id) {
            return Some(p.clone());
        }
        if depth > 48 {
            return None;
        }
        let r = recs.get(&id)?;
        if r.name.is_empty() || r.name == "." {
            return None;
        }
        let parent_path = if r.parent == id || r.parent == 0 {
            return None;
        } else {
            build_path(r.parent, recs, cache, depth + 1)?
        };
        let full = format!("{parent_path}\\{}", r.name);
        if r.dir {
            cache.insert(id, full.clone());
        }
        Some(full)
    }

    let mut out = Vec::with_capacity(recs.len());
    for (&id, r) in recs {
        if id < 24 || r.name.starts_with('$') || r.name.is_empty() {
            continue;
        }
        if let Some(full) = build_path(id, recs, &mut cache, 0) {
            out.push((full, r.dir, r.logical));
        }
    }
    out
}
