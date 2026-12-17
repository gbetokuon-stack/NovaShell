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
        let mut p = Self::for_theme(cfg.theme);
        if let Some([r, g, b]) = cfg.custom_accent_rgb {
            p.accent = Color32::from_rgb(r, g, b);
            p.accent_soft = Color32::from_rgba_unmultiplied(r, g, b, 38);
        }
        p
    }

    pub fn for_theme(theme: NovaTheme) -> Self {
        match theme {
            NovaTheme::Midnight => Self {
                bg_window: Color32::from_rgba_unmultiplied(15, 18, 26, 236),
                bg_panel: Color32::from_rgba_unmultiplied(22, 26, 37, 230),
                bg_card: Color32::from_rgba_unmultiplied(31, 36, 50, 215),
                bg_card_hover: Color32::from_rgba_unmultiplied(43, 50, 69, 230),
                bg_input: Color32::from_rgba_unmultiplied(13, 16, 23, 240),
                border: Color32::from_rgba_unmultiplied(255, 255, 255, 22),
                border_strong: Color32::from_rgba_unmultiplied(255, 255, 255, 45),
                text_primary: Color32::from_rgb(241, 245, 249),
                text_secondary: Color32::from_rgb(176, 187, 206),
                text_muted: Color32::from_rgb(112, 124, 146),
                accent: Color32::from_rgb(94, 155, 255),
                accent_soft: Color32::from_rgba_unmultiplied(94, 155, 255, 42),
                accent_text: Color32::WHITE,
                success: Color32::from_rgb(52, 211, 153),
                warning: Color32::from_rgb(251, 191, 36),
                danger: Color32::from_rgb(248, 113, 113),
                chart_a: Color32::from_rgb(94, 155, 255),
                chart_b: Color32::from_rgb(52, 211, 153),
                chart_c: Color32::from_rgb(167, 139, 250),
                chart_d: Color32::from_rgb(251, 191, 36),
                radius_sm: 6.0,
                radius_md: 10.0,
                radius_lg: 14.0,
                is_light: false,
            },
            NovaTheme::Glacier => Self {
                bg_window: Color32::from_rgba_unmultiplied(243, 246, 251, 242),
                bg_panel: Color32::from_rgba_unmultiplied(250, 251, 254, 240),
                bg_card: Color32::from_rgba_unmultiplied(255, 255, 255, 235),
                bg_card_hover: Color32::from_rgba_unmultiplied(236, 242, 252, 245),
                bg_input: Color32::from_rgb(255, 255, 255),
                border: Color32::from_rgba_unmultiplied(15, 23, 42, 22),
                border_strong: Color32::from_rgba_unmultiplied(15, 23, 42, 48),
                text_primary: Color32::from_rgb(15, 23, 42),
                text_secondary: Color32::from_rgb(71, 85, 105),
                text_muted: Color32::from_rgb(120, 134, 154),
                accent: Color32::from_rgb(0, 103, 192),
                accent_soft: Color32::from_rgba_unmultiplied(0, 103, 192, 28),
                accent_text: Color32::WHITE,
                success: Color32::from_rgb(16, 155, 99),
                warning: Color32::from_rgb(217, 119, 6),
                danger: Color32::from_rgb(220, 38, 38),
                chart_a: Color32::from_rgb(0, 103, 192),
                chart_b: Color32::from_rgb(16, 185, 129),
                chart_c: Color32::from_rgb(124, 58, 237),
                chart_d: Color32::from_rgb(245, 158, 11),
                radius_sm: 6.0,
                radius_md: 10.0,
                radius_lg: 14.0,
                is_light: true,
            },
            NovaTheme::Aurora => Self {
                bg_window: Color32::from_rgba_unmultiplied(13, 14, 28, 238),
                bg_panel: Color32::from_rgba_unmultiplied(20, 22, 42, 232),
                bg_card: Color32::from_rgba_unmultiplied(29, 32, 58, 220),
                bg_card_hover: Color32::from_rgba_unmultiplied(40, 44, 80, 235),
                bg_input: Color32::from_rgba_unmultiplied(10, 11, 22, 242),
                border: Color32::from_rgba_unmultiplied(167, 139, 250, 35),
                border_strong: Color32::from_rgba_unmultiplied(45, 212, 191, 80),
                text_primary: Color32::from_rgb(243, 244, 255),
                text_secondary: Color32::from_rgb(185, 190, 225),
                text_muted: Color32::from_rgb(125, 130, 170),
                accent: Color32::from_rgb(45, 212, 191),
                accent_soft: Color32::from_rgba_unmultiplied(45, 212, 191, 38),
                accent_text: Color32::from_rgb(10, 15, 25),
                success: Color32::from_rgb(52, 211, 153),
                warning: Color32::from_rgb(250, 204, 21),
                danger: Color32::from_rgb(251, 113, 133),
                chart_a: Color32::from_rgb(45, 212, 191),
                chart_b: Color32::from_rgb(167, 139, 250),
                chart_c: Color32::from_rgb(56, 189, 248),
                chart_d: Color32::from_rgb(244, 114, 182),
                radius_sm: 7.0,
                radius_md: 11.0,
                radius_lg: 16.0,
                is_light: false,
            },
            NovaTheme::Sakura => Self {
                bg_window: Color32::from_rgba_unmultiplied(28, 18, 30, 240),
                bg_panel: Color32::from_rgba_unmultiplied(38, 24, 41, 232),
                bg_card: Color32::from_rgba_unmultiplied(52, 33, 56, 220),
                bg_card_hover: Color32::from_rgba_unmultiplied(69, 44, 74, 235),
                bg_input: Color32::from_rgba_unmultiplied(20, 13, 22, 242),
                border: Color32::from_rgba_unmultiplied(249, 168, 212, 36),
                border_strong: Color32::from_rgba_unmultiplied(249, 168, 212, 85),
                text_primary: Color32::from_rgb(253, 242, 248),
                text_secondary: Color32::from_rgb(230, 190, 214),
                text_muted: Color32::from_rgb(168, 128, 152),
                accent: Color32::from_rgb(244, 114, 182),
                accent_soft: Color32::from_rgba_unmultiplied(244, 114, 182, 42),
                accent_text: Color32::WHITE,
                success: Color32::from_rgb(52, 211, 153),
                warning: Color32::from_rgb(251, 191, 36),
                danger: Color32::from_rgb(251, 113, 133),
                chart_a: Color32::from_rgb(244, 63, 94),
                chart_b: Color32::from_rgb(251, 146, 60),
                chart_c: Color32::from_rgb(232, 121, 249),
                chart_d: Color32::from_rgb(250, 204, 21),
                radius_sm: 6.0,
                radius_md: 10.0,
                radius_lg: 14.0,
                is_light: false,
            },
            NovaTheme::Matrix => Self {
                bg_window: Color32::from_rgba_unmultiplied(7, 11, 9, 245),
                bg_panel: Color32::from_rgba_unmultiplied(11, 17, 14, 242),
                bg_card: Color32::from_rgba_unmultiplied(16, 25, 20, 235),
                bg_card_hover: Color32::from_rgba_unmultiplied(22, 36, 28, 245),
                bg_input: Color32::from_rgb(5, 8, 7),
                border: Color32::from_rgba_unmultiplied(52, 211, 153, 45),
                border_strong: Color32::from_rgba_unmultiplied(52, 211, 153, 120),
                text_primary: Color32::from_rgb(212, 255, 232),
                text_secondary: Color32::from_rgb(134, 212, 173),
                text_muted: Color32::from_rgb(76, 135, 106),
                accent: Color32::from_rgb(52, 211, 153),
                accent_soft: Color32::from_rgba_unmultiplied(52, 211, 153, 38),
                accent_text: Color32::from_rgb(6, 14, 10),
                success: Color32::from_rgb(52, 211, 153),
                warning: Color32::from_rgb(250, 204, 21),
                danger: Color32::from_rgb(248, 113, 113),
                chart_a: Color32::from_rgb(52, 211, 153),
                chart_b: Color32::from_rgb(34, 211, 238),
                chart_c: Color32::from_rgb(163, 230, 53),
                chart_d: Color32::from_rgb(250, 204, 21),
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

    // Load only the exact Windows system fonts needed (avoids embedding/rasterizing megabytes of fallback fonts).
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
    visuals.window_stroke = Stroke::new(1.0_f32, p.border_strong);
    visuals.window_shadow = Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, if p.is_light { 35 } else { 110 }),
    };

    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = Stroke::new(1.2_f32, p.accent);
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
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.2_f32, p.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(p.radius_sm as u8);

    visuals.widgets.active.bg_fill = p.accent_soft;
    visuals.widgets.active.weak_bg_fill = p.accent_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.2_f32, p.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.4_f32, p.text_primary);
    visuals.widgets.active.corner_radius = CornerRadius::same(p.radius_sm as u8);

    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 7.0);
    style.spacing.window_margin = Margin::same(12);
    style.spacing.interact_size.y = 28.0;
    style.animation_time = 0.14;

    ctx.set_style(style);
}

pub fn card_frame(p: &Palette) -> egui::Frame {
    egui::Frame::NONE
        .fill(p.bg_card)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(p.radius_md as u8))
        .inner_margin(Margin::same(12))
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

    // Subtle grid lines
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
    let inner = rect.shrink2(Vec2::new(3.0, 4.0));
    let n = samples.len();
    let mut pts = Vec::with_capacity(n);
    for (idx, &v) in samples.iter().enumerate() {
        let x = inner.left() + inner.width() * (idx as f32 / (n - 1) as f32);
        let t = (v / denom).clamp(0.0, 1.0);
        let y = inner.bottom() - inner.height() * t;
        pts.push(egui::pos2(x, y));
    }

    // Translucent area under curve using vertical strips
    let fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 36);
    for pair in pts.windows(2) {
        let mesh_pts = vec![
            pair[0],
            pair[1],
            egui::pos2(pair[1].x, inner.bottom()),
            egui::pos2(pair[0].x, inner.bottom()),
        ];
        painter.add(egui::Shape::convex_polygon(mesh_pts, fill, Stroke::NONE));
    }

    painter.add(egui::Shape::line(pts, Stroke::new(2.0_f32, color)));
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
    ui.add(btn)
}

pub fn pill_badge(ui: &mut Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::NONE
        .fill(bg)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(11.5).color(fg).strong());
        });
}
