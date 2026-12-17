//! Disk analyzer: MFT fast scan when elevated, parallel directory walk otherwise.

use novashell_common::{ntfs_index, win32};
use rayon::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
};

#[derive(Clone, Debug)]
pub struct DiskNode {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub is_dir: bool,
    pub file_count: u64,
    pub children: Vec<DiskNode>,
}

#[derive(Clone, Debug)]
pub struct LargeFile {
    pub name: String,
    pub path: String,
    pub size: u64,
}

pub struct ScanResult {
    pub root: DiskNode,
    pub largest_files: Vec<LargeFile>,
    pub used_mft: bool,
    pub elapsed_ms: u128,
}

pub struct ScanProgress {
    pub scanned_items: AtomicU64,
    pub scanned_bytes: AtomicU64,
    pub done: AtomicBool,
}

impl Default for ScanProgress {
    fn default() -> Self {
        Self {
            scanned_items: AtomicU64::new(0),
            scanned_bytes: AtomicU64::new(0),
            done: AtomicBool::new(false),
        }
    }
}

pub fn scan_drive(drive_letter: char, fs_name: &str, prog: Arc<ScanProgress>) -> Result<ScanResult, String> {
    let start = std::time::Instant::now();
    if win32::is_elevated() && fs_name.eq_ignore_ascii_case("NTFS") {
        if let Ok(recs) = ntfs_index::scan_volume(drive_letter) {
            let res = build_tree_from_mft(drive_letter, &recs, &prog);
            prog.done.store(true, Ordering::Relaxed);
            return Ok(ScanResult {
                root: res.0,
                largest_files: res.1,
                used_mft: true,
                elapsed_ms: start.elapsed().as_millis(),
            });
        }
    }

    let root_path = format!("{drive_letter}:\\");
    let root = walk_dir_tree(Path::new(&root_path), 0, &prog);
    let mut large = Vec::new();
    collect_largest(&root, &mut large);
    large.sort_by(|a, b| b.size.cmp(&a.size));
    large.truncate(40);
    prog.done.store(true, Ordering::Relaxed);
    Ok(ScanResult {
        root,
        largest_files: large,
        used_mft: false,
        elapsed_ms: start.elapsed().as_millis(),
    })
}

fn build_tree_from_mft(
    drive: char,
    recs: &HashMap<u32, ntfs_index::VolumeEntry>,
    prog: &ScanProgress,
) -> (DiskNode, Vec<LargeFile>) {
    let mut children_map: HashMap<u32, Vec<u32>> = HashMap::new();
    let mut large_ids: Vec<(u32, u64)> = Vec::new();
    for (&id, r) in recs {
        if id < 24 || r.name.is_empty() || r.name.starts_with('$') || r.name == "." {
            continue;
        }
        prog.scanned_items.fetch_add(1, Ordering::Relaxed);
        if !r.dir {
            let sz = r.alloc.max(r.logical);
            prog.scanned_bytes.fetch_add(sz, Ordering::Relaxed);
            if sz > 10 * 1024 * 1024 {
                large_ids.push((id, sz));
            }
        }
        children_map.entry(r.parent).or_default().push(id);
    }

    fn build_node(
        id: u32,
        name: String,
        path: String,
        recs: &HashMap<u32, ntfs_index::VolumeEntry>,
        children_map: &HashMap<u32, Vec<u32>>,
        depth: u8,
    ) -> DiskNode {
        let mut node = DiskNode {
            name,
            path: path.clone(),
            size: 0,
            is_dir: true,
            file_count: 0,
            children: Vec::new(),
        };
        if depth > 18 {
            return node;
        }
        if let Some(kids) = children_map.get(&id) {
            for &kid in kids {
                let Some(kr) = recs.get(&kid) else { continue };
                let kpath = if path.ends_with('\\') {
                    format!("{path}{}", kr.name)
                } else {
                    format!("{path}\\{}", kr.name)
                };
                if kr.dir {
                    let child = build_node(kid, kr.name.clone(), kpath, recs, children_map, depth + 1);
                    node.size = node.size.saturating_add(child.size);
                    node.file_count = node.file_count.saturating_add(child.file_count);
                    if child.size > 0 {
                        node.children.push(child);
                    }
                } else {
                    let sz = kr.alloc.max(kr.logical);
                    node.size = node.size.saturating_add(sz);
                    node.file_count += 1;
                    if sz > 2 * 1024 * 1024 {
                        node.children.push(DiskNode {
                            name: kr.name.clone(),
                            path: kpath,
                            size: sz,
                            is_dir: false,
                            file_count: 1,
                            children: Vec::new(),
                        });
                    }
                }
            }
        }
        node.children.sort_by(|a, b| b.size.cmp(&a.size));
        node
    }

    let root_path = format!("{drive}:\\");
    let root = build_node(
        ntfs_index::ROOT_REF,
        format!("{drive}:"),
        root_path,
        recs,
        &children_map,
        0,
    );

    large_ids.sort_by(|a, b| b.1.cmp(&a.1));
    large_ids.truncate(40);
    let largest = large_ids
        .into_iter()
        .filter_map(|(id, size)| {
            let r = recs.get(&id)?;
            let mut parts = vec![r.name.clone()];
            let mut cur = r.parent;
            let mut guard = 0;
            while cur != ntfs_index::ROOT_REF && cur != 0 && guard < 40 {
                let p = recs.get(&cur)?;
                parts.push(p.name.clone());
                cur = p.parent;
                guard += 1;
            }
            parts.push(format!("{drive}:"));
            parts.reverse();
            Some(LargeFile {
                name: r.name.clone(),
                path: parts.join("\\"),
                size,
            })
        })
        .collect();

    (root, largest)
}

fn walk_dir_tree(path: &Path, depth: usize, prog: &ScanProgress) -> DiskNode {
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string_lossy().to_string());
    let mut node = DiskNode {
        name,
        path: path.to_string_lossy().to_string(),
        size: 0,
        is_dir: true,
        file_count: 0,
        children: Vec::new(),
    };
    let Ok(rd) = std::fs::read_dir(path) else {
        return node;
    };
    let entries: Vec<_> = rd.flatten().collect();
    if depth <= 2 {
        let kids: Vec<Option<DiskNode>> = entries
            .par_iter()
            .map(|e| process_entry(e, depth, prog))
            .collect();
        for k in kids.into_iter().flatten() {
            node.size = node.size.saturating_add(k.size);
            node.file_count = node.file_count.saturating_add(k.file_count.max(1));
            if k.is_dir || k.size > 1024 * 1024 {
                node.children.push(k);
            }
        }
    } else {
        for e in entries {
            if let Some(k) = process_entry(&e, depth, prog) {
                node.size = node.size.saturating_add(k.size);
                node.file_count = node.file_count.saturating_add(k.file_count.max(1));
                if k.is_dir || k.size > 2 * 1024 * 1024 {
                    node.children.push(k);
                }
            }
        }
    }
    node.children.sort_by(|a, b| b.size.cmp(&a.size));
    node
}

fn process_entry(e: &std::fs::DirEntry, depth: usize, prog: &ScanProgress) -> Option<DiskNode> {
    let ft = e.file_type().ok()?;
    if ft.is_symlink() {
        return None;
    }
    prog.scanned_items.fetch_add(1, Ordering::Relaxed);
    if ft.is_dir() {
        if depth > 10 {
            return Some(DiskNode {
                name: e.file_name().to_string_lossy().to_string(),
                path: e.path().to_string_lossy().to_string(),
                size: sum_dir_flat(&e.path(), prog),
                is_dir: true,
                file_count: 1,
                children: Vec::new(),
            });
        }
        Some(walk_dir_tree(&e.path(), depth + 1, prog))
    } else {
        let sz = e.metadata().map(|m| m.len()).unwrap_or(0);
        prog.scanned_bytes.fetch_add(sz, Ordering::Relaxed);
        Some(DiskNode {
            name: e.file_name().to_string_lossy().to_string(),
            path: e.path().to_string_lossy().to_string(),
            size: sz,
            is_dir: false,
            file_count: 1,
            children: Vec::new(),
        })
    }
}

fn sum_dir_flat(path: &Path, prog: &ScanProgress) -> u64 {
    let mut sum = 0u64;
    for e in walkdir::WalkDir::new(path).into_iter().flatten() {
        if e.file_type().is_file() {
            let sz = e.metadata().map(|m| m.len()).unwrap_or(0);
            sum = sum.saturating_add(sz);
            prog.scanned_items.fetch_add(1, Ordering::Relaxed);
            prog.scanned_bytes.fetch_add(sz, Ordering::Relaxed);
        }
    }
    sum
}

fn collect_largest(node: &DiskNode, out: &mut Vec<LargeFile>) {
    if !node.is_dir {
        out.push(LargeFile {
            name: node.name.clone(),
            path: node.path.clone(),
            size: node.size,
        });
        return;
    }
    for c in &node.children {
        if c.is_dir {
            collect_largest(c, out);
        } else if c.size > 10 * 1024 * 1024 {
            out.push(LargeFile {
                name: c.name.clone(),
                path: c.path.clone(),
                size: c.size,
            });
        }
    }
}

pub fn find_node<'a>(root: &'a DiskNode, target_path: &str) -> &'a DiskNode {
    if root.path.eq_ignore_ascii_case(target_path) {
        return root;
    }
    for c in &root.children {
        if c.is_dir && target_path.to_lowercase().starts_with(&c.path.to_lowercase()) {
            return find_node(c, target_path);
        }
    }
    root
}

#[allow(dead_code)]
fn _unused_pathbuf(_: PathBuf) {}
