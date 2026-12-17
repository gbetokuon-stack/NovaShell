use crate::config::{AppConfig, NovaTheme};
use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Margin, Painter, Rect, Shadow,
    Stroke, Ui, Vec2,
};

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg_window: Color32,
    pub bg_panel: Color32,
    pub bg_card: Color32,
    pub bg_card_hover: Color32,
    pub bg_input: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub accent_text: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub chart_a: Color32,
    pub chart_b: Color32,
    pub chart_c: Color32,
    pub chart_d: Color32,
    pub radius_sm: f32,
    pub radius_md: f32,
    pub radius_lg: f32,
    pub is_light: bool,
}

impl Palette {
    pub fn from_config(cfg: &AppConfig) -> Self {
        let effective = if cfg.auto_follow_windows_theme {
            if crate::win32::windows_uses_light_theme() {
                NovaTheme::Glacier
            } else if cfg.theme.is_light() {
                NovaTheme::Midnight
            } else {
                cfg.theme
            }
        } else {
            cfg.theme
        };
        let mut p = Self::for_theme(effective);
        if let Some([r, g, b]) = cfg.custom_accent_rgb {
            p.accent = Color32::from_rgb(r, g, b);
            p.accent_soft = Color32::from_rgba_unmultiplied(r, g, b, if p.is_light { 24 } else { 32 });
            p.accent_text = if (r as u32 * 299 + g as u32 * 587 + b as u32 * 114) > 155_000 {
                Color32::from_rgb(15, 17, 21)
            } else {
                Color32::WHITE
            };
        }
        p
    }

    pub fn for_theme(theme: NovaTheme) -> Self {
        match theme {
            // WinRust Normal: Graphite surfaces rgb(22,22,24) / rgb(24,24,24) with Apple system blue rgb(10,132,255)
            NovaTheme::Midnight => Self {
                bg_window: Color32::from_rgb(24, 24, 24),
                bg_panel: Color32::from_rgb(22, 22, 24),
                bg_card: Color32::from_rgb(28, 28, 31),
                bg_card_hover: Color32::from_rgb(38, 38, 42),
                bg_input: Color32::from_rgb(16, 16, 18),
                border: Color32::from_rgb(46, 46, 50),
                border_strong: Color32::from_rgb(68, 68, 74),
                text_primary: Color32::from_rgb(245, 245, 247),
                text_secondary: Color32::from_rgb(192, 192, 198),
                text_muted: Color32::from_rgb(142, 142, 147),
                accent: Color32::from_rgb(10, 132, 255),
                accent_soft: Color32::from_rgba_unmultiplied(10, 132, 255, 28),
                accent_text: Color32::WHITE,
                success: Color32::from_rgb(48, 209, 88),
                warning: Color32::from_rgb(255, 214, 10),
                danger: Color32::from_rgb(255, 69, 58),
                chart_a: Color32::from_rgb(10, 132, 255),
                chart_b: Color32::from_rgb(48, 209, 88),
                chart_c: Color32::from_rgb(100, 210, 255),
                chart_d: Color32::from_rgb(255, 159, 10),
                radius_sm: 3.0,
                radius_md: 3.0,
                radius_lg: 4.0,
                is_light: false,
            },
            // WinRust Light / Road
            NovaTheme::Glacier => Self {
                bg_window: Color32::from_rgb(243, 243, 243),
                bg_panel: Color32::from_rgb(248, 248, 248),
                bg_card: Color32::from_rgb(255, 255, 255),
                bg_card_hover: Color32::from_rgb(234, 234, 234),
                bg_input: Color32::from_rgb(255, 255, 255),
                border: Color32::from_rgb(225, 225, 228),
                border_strong: Color32::from_rgb(192, 192, 198),
                text_primary: Color32::from_rgb(26, 26, 26),
                text_secondary: Color32::from_rgb(76, 76, 82),
                text_muted: Color32::from_rgb(112, 112, 118),
                accent: Color32::from_rgb(0, 103, 192),
                accent_soft: Color32::from_rgba_unmultiplied(0, 103, 192, 22),
                accent_text: Color32::WHITE,
                success: Color32::from_rgb(16, 137, 82),
                warning: Color32::from_rgb(194, 114, 14),
                danger: Color32::from_rgb(196, 43, 43),
                chart_a: Color32::from_rgb(0, 103, 192),
                chart_b: Color32::from_rgb(24, 148, 92),
                chart_c: Color32::from_rgb(95, 108, 132),
                chart_d: Color32::from_rgb(202, 128, 28),
                radius_sm: 3.0,
                radius_md: 3.0,
                radius_lg: 4.0,
                is_light: true,
            },
            // WinRust Dock: Midnight ink + indigo accent
            NovaTheme::Aurora => Self {
                bg_window: Color32::from_rgb(17, 18, 25),
                bg_panel: Color32::from_rgb(20, 22, 30),
                bg_card: Color32::from_rgb(29, 31, 42),
                bg_card_hover: Color32::from_rgb(37, 40, 54),
                bg_input: Color32::from_rgb(14, 15, 21),
                border: Color32::from_rgb(40, 42, 56),
                border_strong: Color32::from_rgb(64, 68, 88),
                text_primary: Color32::from_rgb(240, 241, 246),
                text_secondary: Color32::from_rgb(176, 180, 196),
                text_muted: Color32::from_rgb(138, 142, 160),
                accent: Color32::from_rgb(124, 134, 255),
                accent_soft: Color32::from_rgba_unmultiplied(124, 134, 255, 28),
                accent_text: Color32::WHITE,
                success: Color32::from_rgb(48, 209, 88),
                warning: Color32::from_rgb(255, 214, 10),
                danger: Color32::from_rgb(255, 69, 58),
                chart_a: Color32::from_rgb(124, 134, 255),
                chart_b: Color32::from_rgb(100, 210, 255),
                chart_c: Color32::from_rgb(138, 142, 160),
                chart_d: Color32::from_rgb(245, 182, 82),
                radius_sm: 3.0,
                radius_md: 3.0,
                radius_lg: 4.0,
                is_light: false,
            },
            // WinRust Ruby: deep garnet + bright ruby accent
            NovaTheme::Sakura => Self {
                bg_window: Color32::from_rgb(26, 7, 13),
                bg_panel: Color32::from_rgb(31, 9, 16),
                bg_card: Color32::from_rgb(46, 13, 24),
                bg_card_hover: Color32::from_rgb(60, 17, 31),
                bg_input: Color32::from_rgb(20, 5, 10),
                border: Color32::from_rgb(72, 22, 36),
                border_strong: Color32::from_rgb(98, 30, 50),
                text_primary: Color32::from_rgb(252, 238, 241),
                text_secondary: Color32::from_rgb(212, 166, 176),
                text_muted: Color32::from_rgb(178, 126, 139),
                accent: Color32::from_rgb(232, 52, 84),
                accent_soft: Color32::from_rgba_unmultiplied(232, 52, 84, 30),
                accent_text: Color32::WHITE,
                success: Color32::from_rgb(48, 209, 88),
                warning: Color32::from_rgb(255, 214, 10),
                danger: Color32::from_rgb(255, 69, 58),
                chart_a: Color32::from_rgb(232, 52, 84),
                chart_b: Color32::from_rgb(255, 159, 10),
                chart_c: Color32::from_rgb(178, 126, 139),
                chart_d: Color32::from_rgb(255, 214, 10),
                radius_sm: 3.0,
                radius_md: 3.0,
                radius_lg: 4.0,
                is_light: false,
            },
            // WinRust Terminal: green on obsidian, square 2px corners
            NovaTheme::Matrix => Self {
                bg_window: Color32::from_rgb(8, 11, 9),
                bg_panel: Color32::from_rgb(11, 15, 12),
                bg_card: Color32::from_rgb(16, 24, 19),
                bg_card_hover: Color32::from_rgb(22, 34, 26),
                bg_input: Color32::from_rgb(6, 8, 7),
                border: Color32::from_rgb(30, 48, 35),
                border_strong: Color32::from_rgb(46, 78, 56),
                text_primary: Color32::from_rgb(204, 232, 212),
                text_secondary: Color32::from_rgb(142, 182, 154),
                text_muted: Color32::from_rgb(98, 132, 108),
                accent: Color32::from_rgb(74, 222, 128),
                accent_soft: Color32::from_rgba_unmultiplied(74, 222, 128, 28),
                accent_text: Color32::from_rgb(8, 11, 9),
                success: Color32::from_rgb(74, 222, 128),
                warning: Color32::from_rgb(255, 214, 10),
                danger: Color32::from_rgb(255, 69, 58),
                chart_a: Color32::from_rgb(74, 222, 128),
                chart_b: Color32::from_rgb(100, 210, 255),
                chart_c: Color32::from_rgb(98, 132, 108),
                chart_d: Color32::from_rgb(255, 214, 10),
                radius_sm: 1.0,
                radius_md: 2.0,
                radius_lg: 2.0,
                is_light: false,
            },
        }
    }
}

pub fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::empty();

    let segoe = std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf").ok();
    let icons = std::fs::read("C:\\Windows\\Fonts\\SegoeIcons.ttf")
        .or_else(|_| std::fs::read("C:\\Windows\\Fonts\\segmdl2.ttf"))
        .ok();
    let consola = std::fs::read("C:\\Windows\\Fonts\\consola.ttf").ok();

    let mut prop = Vec::new();
    let mut mono = Vec::new();

    if let Some(bytes) = segoe {
        fonts.font_data.insert("segoe_ui".into(), FontData::from_owned(bytes).into());
        prop.push("segoe_ui".into());
    }
    if let Some(bytes) = icons {
        fonts.font_data.insert("segoe_icons".into(), FontData::from_owned(bytes).into());
        prop.push("segoe_icons".into());
    }
    if let Some(bytes) = consola {
        fonts.font_data.insert("consolas".into(), FontData::from_owned(bytes).into());
        mono.push("consolas".into());
    } else if let Some(first) = prop.first().cloned() {
        mono.push(first);
    }

    fonts.families.insert(FontFamily::Proportional, prop);
    fonts.families.insert(FontFamily::Monospace, mono);
    ctx.set_fonts(fonts);
}

pub fn apply_novashell_style(ctx: &egui::Context, p: &Palette) {
    let mut style = (*ctx.style()).clone();
    let mut visuals = if p.is_light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };

    visuals.panel_fill = p.bg_panel;
    visuals.window_fill = p.bg_window;
    visuals.extreme_bg_color = p.bg_input;
    visuals.faint_bg_color = p.bg_card;
    visuals.code_bg_color = p.bg_input;
    visuals.window_corner_radius = CornerRadius::same(p.radius_lg as u8);
    visuals.menu_corner_radius = CornerRadius::same(p.radius_md as u8);
    visuals.window_stroke = Stroke::new(1.0_f32, p.border);
    visuals.window_shadow = Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, if p.is_light { 24 } else { 88 }),
    };

    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.accent);
    visuals.hyperlink_color = p.accent;

    visuals.widgets.noninteractive.bg_fill = p.bg_card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(p.radius_sm as u8);

    visuals.widgets.inactive.bg_fill = p.bg_card;
    visuals.widgets.inactive.weak_bg_fill = p.bg_card;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(p.radius_sm as u8);

    visuals.widgets.hovered.bg_fill = p.bg_card_hover;
    visuals.widgets.hovered.weak_bg_fill = p.bg_card_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.border_strong);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(p.radius_sm as u8);

    visuals.widgets.active.bg_fill = p.accent_soft;
    visuals.widgets.active.weak_bg_fill = p.accent_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.2_f32, p.text_primary);
    visuals.widgets.active.corner_radius = CornerRadius::same(p.radius_sm as u8);

    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.button_padding = Vec2::new(10.0, 5.0);
    style.spacing.window_margin = Margin::same(12);
    style.spacing.interact_size.y = 26.0;
    style.animation_time = 0.12;

    ctx.set_style(style);
}

/// Architectural surface container with subtle 1px border (no heavy padding bloat).
pub fn card_frame(p: &Palette) -> egui::Frame {
    egui::Frame::NONE
        .fill(p.bg_card)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(p.radius_md as u8))
        .inner_margin(Margin::same(12))
}

/// Flat Windows-Settings-style grouped panel with tight padding for row lists separated by 1px dividers.
pub fn group_frame(p: &Palette) -> egui::Frame {
    egui::Frame::NONE
        .fill(p.bg_card)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(p.radius_md as u8))
        .inner_margin(Margin::symmetric(14, 8))
}

/// Subtle 1px horizontal divider inside grouped containers.
pub fn hairline(ui: &mut Ui, p: &Palette) {
    let (_, rect) = ui.allocate_space(Vec2::new(ui.available_width(), 1.0));
    ui.painter().line_segment(
        [egui::pos2(rect.left(), rect.center().y), egui::pos2(rect.right(), rect.center().y)],
        Stroke::new(1.0_f32, p.border),
    );
}

/// Clean navigation row with left active indicator bar (Windows 11 NavigationView style).
pub fn nav_item(ui: &mut Ui, p: &Palette, icon: &str, label: &str, selected: bool) -> egui::Response {
    let h = 32.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), egui::Sense::click());
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, p.radius_sm, p.bg_card_hover);
        let pill = Rect::from_min_size(
            egui::pos2(rect.left() + 2.0, rect.top() + 8.0),
            Vec2::new(3.0, h - 16.0),
        );
        painter.rect_filled(pill, 1.5, p.accent);
    } else if resp.hovered() {
        painter.rect_filled(rect, p.radius_sm, Color32::from_rgba_unmultiplied(p.bg_card_hover.r(), p.bg_card_hover.g(), p.bg_card_hover.b(), 150));
    }
    painter.text(
        egui::pos2(rect.left() + 14.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        icon,
        egui::FontId::proportional(14.0),
        if selected { p.accent } else { p.text_secondary },
    );
    painter.text(
        egui::pos2(rect.left() + 36.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.0),
        if selected { p.text_primary } else { p.text_secondary },
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn draw_progress_bar(ui: &mut Ui, p: &Palette, fraction: f32, color: Color32, height: f32) {
    let frac = fraction.clamp(0.0, 1.0);
    let desired = Vec2::new(ui.available_width().max(40.0), height);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let painter = ui.painter();
    let r = (height / 2.0).min(p.radius_sm);
    painter.rect_filled(rect, r, p.bg_input);
    if frac > 0.01 {
        let fill_rect = Rect::from_min_size(
            rect.min,
            Vec2::new((rect.width() * frac).max(height), rect.height()),
        );
        painter.rect_filled(fill_rect, r, color);
    }
}

pub fn draw_sparkline(
    painter: &Painter,
    rect: Rect,
    samples: &[f32],
    max_val: f32,
    color: Color32,
    p: &Palette,
) {
    painter.rect_filled(rect, CornerRadius::same(p.radius_sm as u8), p.bg_input);
    painter.rect_stroke(
        rect,
        CornerRadius::same(p.radius_sm as u8),
        Stroke::new(1.0_f32, p.border),
        egui::StrokeKind::Inside,
    );

    for i in 1..4 {
        let y = rect.top() + rect.height() * (i as f32 / 4.0);
        painter.line_segment(
            [egui::pos2(rect.left() + 1.0, y), egui::pos2(rect.right() - 1.0, y)],
            Stroke::new(0.6_f32, p.border),
        );
    }

    if samples.len() < 2 {
        return;
    }

    let denom = max_val.max(0.001);
    let inner = rect.shrink2(Vec2::new(2.0, 3.0));
    let n = samples.len();
    let mut pts = Vec::with_capacity(n);
    for (idx, &v) in samples.iter().enumerate() {
        let x = inner.left() + inner.width() * (idx as f32 / (n - 1) as f32);
        let t = (v / denom).clamp(0.0, 1.0);
        let y = inner.bottom() - inner.height() * t;
        pts.push(egui::pos2(x, y));
    }

    let fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 26);
    for pair in pts.windows(2) {
        let mesh_pts = vec![
            pair[0],
            pair[1],
            egui::pos2(pair[1].x, inner.bottom()),
            egui::pos2(pair[0].x, inner.bottom()),
        ];
        painter.add(egui::Shape::convex_polygon(mesh_pts, fill, Stroke::NONE));
    }

    painter.add(egui::Shape::line(pts, Stroke::new(1.75_f32, color)));
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut val = bytes as f64;
    let mut idx = 0usize;
    while val >= 1024.0 && idx < UNITS.len() - 1 {
        val /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{bytes} B")
    } else if val >= 100.0 {
        format!("{val:.0} {}", UNITS[idx])
    } else if val >= 10.0 {
        format!("{val:.1} {}", UNITS[idx])
    } else {
        format!("{val:.2} {}", UNITS[idx])
    }
}

pub fn accent_button(ui: &mut Ui, p: &Palette, text: &str) -> egui::Response {
    let btn = egui::Button::new(egui::RichText::new(text).color(p.accent_text).strong())
        .fill(p.accent)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(p.radius_sm as u8));
    ui.add(btn).on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn tile_color(name: &str) -> Color32 {
    match name {
        "rust-search" => Color32::from_rgb(10, 132, 255),
        "rtaskmgr-win32" => Color32::from_rgb(48, 209, 88),
        "topbar" => Color32::from_rgb(94, 92, 230),
        "rust-explorer" => Color32::from_rgb(255, 214, 10),
        "rs-du" => Color32::from_rgb(255, 159, 10),
        "rust-settings" => Color32::from_rgb(100, 210, 255),
        _ => Color32::from_rgb(142, 142, 147),
    }
}

pub fn pill_badge(ui: &mut Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::NONE
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), 40)))
        .corner_radius(CornerRadius::same(3))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(11.0).color(fg));
        });
}
