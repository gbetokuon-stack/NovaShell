//! Pure bar placement and sizing geometry (no Win32 calls; testable anywhere).

use winrust_common::DockPosition;

pub const ISLAND_GAP: f32 = 10.0;

pub fn bar_geometry(
    pos: DockPosition,
    screen_w: f32,
    screen_h: f32,
    height: f32,
    item_count: usize,
    hide_windows_taskbar: bool,
) -> ((f32, f32), (f32, f32)) {
    match pos {
        DockPosition::Bottom => ((0.0, screen_h - height), (screen_w, height)),
        DockPosition::Top => ((0.0, 0.0), (screen_w, height)),
        DockPosition::Island => {
            let w = (item_count as f32 * (height - 6.0) + 380.0).clamp(480.0, (screen_w - 40.0).max(480.0));
            let bottom_margin = if hide_windows_taskbar { ISLAND_GAP } else { ISLAND_GAP + 40.0 };
            (((screen_w - w) / 2.0, screen_h - height - bottom_margin), (w, height))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn island_sits_at_bottom_when_taskbar_hidden() {
        let ((_, y_hidden), _) = bar_geometry(DockPosition::Island, 1920.0, 1080.0, 50.0, 6, true);
        let ((_, y_shown), _) = bar_geometry(DockPosition::Island, 1920.0, 1080.0, 50.0, 6, false);
        assert_eq!(y_hidden, 1080.0 - 50.0 - ISLAND_GAP);
        assert_eq!(y_shown, 1080.0 - 50.0 - ISLAND_GAP - 40.0);
    }
}
