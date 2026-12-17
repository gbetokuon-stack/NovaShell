//! File operations for NovaFiles: parallel copy/move, ZIP compress & extract.

use rayon::prelude::*;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

fn unique_dest(dest: &Path) -> PathBuf {
    if !dest.exists() {
        return dest.to_path_buf();
    }
    let stem = dest.file_stem().unwrap_or_default().to_string_lossy().to_string();
    let ext = dest.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (2..).map(|n| dest.with_file_name(format!("{stem} ({n}){ext}"))).find(|p| !p.exists()).unwrap()
}

fn collect(src: &Path, dst: &Path, out: &mut Vec<(PathBuf, PathBuf)>, dirs: &mut Vec<PathBuf>) {
    if src.is_dir() {
        dirs.push(dst.to_path_buf());
        if let Ok(rd) = fs::read_dir(src) {
            for e in rd.flatten() {
                collect(&e.path(), &dst.join(e.file_name()), out, dirs);
            }
        }
    } else {
        out.push((src.to_path_buf(), dst.to_path_buf()));
    }
}

/// Copies (or moves) `sources` into `dest_dir` using all cores. Returns number of top-level items.
pub fn transfer(sources: &[PathBuf], dest_dir: &Path, cut: bool, progress: impl Fn(usize, usize) + Sync) -> Result<usize, String> {
    let mut n = 0;
    for src in sources {
        let name = src.file_name().ok_or("invalid path")?;
        let target = dest_dir.join(name);
        if src.parent() == Some(dest_dir) && cut {
            continue;
        }
        if dest_dir.starts_with(src) {
            return Err("Cannot copy a folder into itself".into());
        }
        let target = unique_dest(&target);
        // Fast path for moves on the same volume
        if cut && fs::rename(src, &target).is_ok() {
            n += 1;
            continue;
        }
        let (mut files, mut dirs) = (Vec::new(), Vec::new());
        collect(src, &target, &mut files, &mut dirs);
        for d in &dirs {
            fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        let done = AtomicUsize::new(0);
        let total = files.len();
        files.par_iter().try_for_each(|(s, d)| {
            fs::copy(s, d).map_err(|e| format!("{}: {e}", s.display()))?;
            let k = done.fetch_add(1, Ordering::Relaxed) + 1;
            if k.is_multiple_of(25) || k == total {
                progress(k, total);
            }
            Ok::<_, String>(())
        })?;
        if cut {
            if src.is_dir() { fs::remove_dir_all(src) } else { fs::remove_file(src) }.map_err(|e| e.to_string())?;
        }
        n += 1;
    }
    Ok(n)
}

pub fn compress_zip(sources: &[PathBuf], dest_dir: &Path) -> Result<PathBuf, String> {
    let base = if sources.len() == 1 {
        sources[0].file_stem().unwrap_or_default().to_string_lossy().to_string()
    } else {
        "Archive".to_string()
    };
    let out_path = unique_dest(&dest_dir.join(format!("{base}.zip")));
    let file = fs::File::create(&out_path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(true);
    let mut buf = Vec::new();
    for src in sources {
        let root = src.parent().unwrap_or(Path::new(""));
        let mut stack = vec![src.clone()];
        while let Some(p) = stack.pop() {
            let rel = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().replace('\\', "/");
            if p.is_dir() {
                zip.add_directory(format!("{rel}/"), opts).map_err(|e| e.to_string())?;
                if let Ok(rd) = fs::read_dir(&p) {
                    stack.extend(rd.flatten().map(|e| e.path()));
                }
            } else {
                zip.start_file(rel, opts).map_err(|e| e.to_string())?;
                buf.clear();
                fs::File::open(&p).and_then(|mut f| f.read_to_end(&mut buf)).map_err(|e| e.to_string())?;
                zip.write_all(&buf).map_err(|e| e.to_string())?;
            }
        }
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok(out_path)
}

pub fn extract_zip(archive: &Path) -> Result<PathBuf, String> {
    let file = fs::File::open(archive).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let stem = archive.file_stem().unwrap_or_default();
    let out = unique_dest(&archive.with_file_name(stem));
    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        // enclosed_name() rejects "../" path traversal
        let Some(rel) = entry.enclosed_name() else { continue };
        let target = out.join(rel);
        if entry.is_dir() {
            fs::create_dir_all(&target).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut f = fs::File::create(&target).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut f).map_err(|e| e.to_string())?;
        }
    }
    Ok(out)
}
