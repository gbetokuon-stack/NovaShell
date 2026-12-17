//! Safely copies an unpacked plugin exe into place, retrying if locked by Windows/antivirus.
use std::{fs, path::Path, thread, time::Duration};

pub fn staged(src: &Path) -> Result<(), String> {
    if src.is_file() {
        return Ok(());
    }
    Err(format!("{}: staged file missing (antivirus may have quarantined it)", src.display()))
}

pub fn put(src: &Path, dst: &Path) -> Result<(), String> {
    staged(src)?;
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut r = fs::copy(src, dst).map(|_| ());
    for _ in 0..30 {
        if !matches!(&r, Err(e) if e.raw_os_error() == Some(32) || e.raw_os_error() == Some(5)) {
            break;
        }
        thread::sleep(Duration::from_millis(200));
        r = fs::copy(src, dst).map(|_| ());
    }
    r.map_err(|e| staged(src).err().unwrap_or_else(|| format!("{}: {e}", dst.display())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn tmp(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("winrust-put-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn copies_staged_exe_and_checks_missing() {
        let d = tmp("copy");
        let (src, dst) = (d.join("a.exe"), d.join("sub").join("b.exe"));
        assert!(staged(&d).is_err());
        fs::write(&src, b"bin").unwrap();
        put(&src, &dst).unwrap();
        assert_eq!(fs::read(&dst).unwrap(), b"bin");
        let _ = fs::remove_dir_all(&d);
    }
}
