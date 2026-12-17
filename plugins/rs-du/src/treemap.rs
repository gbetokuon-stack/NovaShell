//! Pure treemap squarified split layout (testable without UI/Win32).

use crate::scanner::DiskNode;
use eframe::egui;

pub fn squarify_layout<'a>(
    items: &[&'a DiskNode],
    rect: egui::Rect,
    total: u64,
    out: &mut Vec<(egui::Rect, &'a DiskNode)>,
) {
    if items.is_empty() || rect.width() < 2.0 || rect.height() < 2.0 {
        return;
    }
    if items.len() == 1 {
        out.push((rect, items[0]));
        return;
    }
    let half = total / 2;
    let mut acc = 0u64;
    let mut split = 1usize;
    for (i, it) in items.iter().enumerate() {
        acc += it.size;
        if acc >= half || i + 1 == items.len() - 1 {
            split = (i + 1).min(items.len() - 1);
            break;
        }
    }
    let left_sum: u64 = items[..split].iter().map(|i| i.size).sum();
    let right_sum = total.saturating_sub(left_sum).max(1);
    let frac = (left_sum as f32 / total.max(1) as f32).clamp(0.05, 0.95);
    let (r1, r2) = if rect.width() >= rect.height() {
        let mid = rect.left() + rect.width() * frac;
        (
            egui::Rect::from_min_max(rect.min, egui::pos2(mid, rect.bottom())),
            egui::Rect::from_min_max(egui::pos2(mid, rect.top()), rect.max),
        )
    } else {
        let mid = rect.top() + rect.height() * frac;
        (
            egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), mid)),
            egui::Rect::from_min_max(egui::pos2(rect.left(), mid), rect.max),
        )
    };
    squarify_layout(&items[..split], r1, left_sum.max(1), out);
    squarify_layout(&items[split..], r2, right_sum, out);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_non_overlapping_cells() {
        let a = DiskNode { name: "A".into(), path: "C:\\A".into(), size: 70, is_dir: true, file_count: 1, children: vec![] };
        let b = DiskNode { name: "B".into(), path: "C:\\B".into(), size: 30, is_dir: true, file_count: 1, children: vec![] };
        let items = vec![&a, &b];
        let mut out = Vec::new();
        let root = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(200.0, 100.0));
        squarify_layout(&items, root, 100, &mut out);
        assert_eq!(out.len(), 2);
        assert!((out[0].0.area() + out[1].0.area() - root.area()).abs() < 0.01);
    }
}
