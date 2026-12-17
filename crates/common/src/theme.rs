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
            // Graphite: neutral architectural zinc/charcoal (Linear / Win11 Dark), high contrast, zero neon bloat
            NovaTheme::Midnight => Self {
                bg_window: Color32::from_rgb(20, 21, 24),
                bg_panel: Color32::from_rgb(26, 27, 31),
                bg_card: Color32::from_rgb(33, 35, 40),
                bg_card_hover: Color32::from_rgb(42, 44, 51),
                bg_input: Color32::from_rgb(15, 16, 19),
                border: Color32::from_rgb(46, 48, 56),
                border_strong: Color32::from_rgb(66, 69, 80),
                text_primary: Color32::from_rgb(240, 241, 244),
                text_secondary: Color32::from_rgb(174, 178, 188),
                text_muted: Color32::from_rgb(115, 120, 132),
                accent: Color32::from_rgb(76, 141, 246),
                accent_soft: Color32::from_rgba_unmultiplied(76, 141, 246, 30),
                accent_text: Color32::WHITE,
                success: Color32::from_rgb(62, 184, 125),
                warning: Color32::from_rgb(229, 169, 60),
                danger: Color32::from_rgb(224, 92, 92),
                chart_a: Color32::from_rgb(76, 141, 246),
                chart_b: Color32::from_rgb(62, 184, 125),
                chart_c: Color32::from_rgb(138, 148, 184),
                chart_d: Color32::from_rgb(218, 160, 68),
                radius_sm: 5.0,
                radius_md: 8.0,
                radius_lg: 10.0,
                is_light: false,
            },
            // Alabaster Light: crisp Swiss paper + Windows 11 light surface separation
            NovaTheme::Glacier => Self {
                bg_window: Color32::from_rgb(243, 244, 246),
                bg_panel: Color32::from_rgb(249, 249, 251),
                bg_card: Color32::from_rgb(255, 255, 255),
                bg_card_hover: Color32::from_rgb(237, 239, 243),
                bg_input: Color32::from_rgb(255, 255, 255),
                border: Color32::from_rgb(224, 226, 231),
                border_strong: Color32::from_rgb(196, 200, 208),
                text_primary: Color32::from_rgb(20, 22, 26),
                text_secondary: Color32::from_rgb(76, 82, 94),
                text_muted: Color32::from_rgb(122, 128, 140),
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
                radius_sm: 5.0,
                radius_md: 8.0,
                radius_lg: 10.0,
                is_light: true,
            },
            // Nordic Slate: cool matte charcoal-slate + muted ice-cyan accent
            NovaTheme::Aurora => Self {
                bg_window: Color32::from_rgb(22, 25, 30),
                bg_panel: Color32::from_rgb(28, 32, 38),
                bg_card: Color32::from_rgb(36, 41, 49),
                bg_card_hover: Color32::from_rgb(45, 51, 61),
                bg_input: Color32::from_rgb(17, 20, 24),
                border: Color32::from_rgb(50, 56, 67),
                border_strong: Color32::from_rgb(72, 80, 95),
                text_primary: Color32::from_rgb(236, 240, 245),
                text_secondary: Color32::from_rgb(168, 178, 192),
                text_muted: Color32::from_rgb(110, 120, 135),
                accent: Color32::from_rgb(72, 181, 196),
                accent_soft: Color32::from_rgba_unmultiplied(72, 181, 196, 28),
                accent_text: Color32::from_rgb(12, 18, 22),
                success: Color32::from_rgb(74, 189, 136),
                warning: Color32::from_rgb(226, 178, 72),
                danger: Color32::from_rgb(222, 95, 102),
                chart_a: Color32::from_rgb(72, 181, 196),
                chart_b: Color32::from_rgb(122, 162, 212),
                chart_c: Color32::from_rgb(138, 152, 168),
                chart_d: Color32::from_rgb(218, 168, 78),
                radius_sm: 5.0,
                radius_md: 8.0,
                radius_lg: 10.0,
                is_light: false,
            },
            // Rosewood: warm dark espresso-plum + terracotta coral accent
            NovaTheme::Sakura => Self {
                bg_window: Color32::from_rgb(24, 20, 22),
                bg_panel: Color32::from_rgb(31, 26, 29),
                bg_card: Color32::from_rgb(40, 33, 37),
                bg_card_hover: Color32::from_rgb(51, 42, 47),
                bg_input: Color32::from_rgb(18, 15, 17),
                border: Color32::from_rgb(58, 48, 53),
                border_strong: Color32::from_rgb(82, 68, 75),
                text_primary: Color32::from_rgb(244, 238, 240),
                text_secondary: Color32::from_rgb(188, 172, 178),
                text_muted: Color32::from_rgb(130, 114, 120),
                accent: Color32::from_rgb(217, 102, 118),
                accent_soft: Color32::from_rgba_unmultiplied(217, 102, 118, 30),
                accent_text: Color32::WHITE,
                success: Color32::from_rgb(78, 184, 128),
                warning: Color32::from_rgb(226, 166, 72),
                danger: Color32::from_rgb(229, 88, 98),
                chart_a: Color32::from_rgb(217, 102, 118),
                chart_b: Color32::from_rgb(224, 148, 92),
                chart_c: Color32::from_rgb(162, 134, 156),
                chart_d: Color32::from_rgb(218, 176, 86),
                radius_sm: 5.0,
                radius_md: 8.0,
                radius_lg: 10.0,
                is_light: false,
            },
            // Phosphor Mono: sharp 2px precision technical terminal
            NovaTheme::Matrix => Self {
                bg_window: Color32::from_rgb(13, 15, 14),
                bg_panel: Color32::from_rgb(18, 21, 19),
                bg_card: Color32::from_rgb(24, 28, 25),
                bg_card_hover: Color32::from_rgb(32, 38, 34),
                bg_input: Color32::from_rgb(9, 11, 10),
                border: Color32::from_rgb(39, 46, 42),
                border_strong: Color32::from_rgb(60, 74, 65),
                text_primary: Color32::from_rgb(228, 238, 232),
                text_secondary: Color32::from_rgb(154, 176, 162),
                text_muted: Color32::from_rgb(94, 115, 102),
                accent: Color32::from_rgb(56, 196, 126),
                accent_soft: Color32::from_rgba_unmultiplied(56, 196, 126, 28),
                accent_text: Color32::from_rgb(10, 16, 12),
                success: Color32::from_rgb(56, 196, 126),
                warning: Color32::from_rgb(224, 178, 62),
                danger: Color32::from_rgb(224, 92, 92),
                chart_a: Color32::from_rgb(56, 196, 126),
                chart_b: Color32::from_rgb(84, 178, 196),
                chart_c: Color32::from_rgb(142, 168, 152),
                chart_d: Color32::from_rgb(224, 178, 62),
                radius_sm: 2.0,
                radius_md: 3.0,
                radius_lg: 4.0,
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

pub fn accent_button<'a>(ui: &mut Ui, p: &Palette, text: &'a str) -> egui::Response {
    let btn = egui::Button::new(egui::RichText::new(text).color(p.accent_text).strong())
        .fill(p.accent)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(p.radius_sm as u8));
    ui.add(btn).on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn pill_badge(ui: &mut Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::NONE
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), 40)))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(11.0).color(fg));
        });
}
