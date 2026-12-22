use eframe::egui::{self, Color32, CornerRadius, FontId, Margin, RichText, Stroke, TextStyle, Vec2};

// Core Obsidian Carbon + Electric Cyan + Hall Violet design tokens
pub const BG_DEEP: Color32 = Color32::from_rgb(9, 11, 17);
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(12, 15, 24);
pub const BG_SURFACE: Color32 = Color32::from_rgb(17, 21, 33);
pub const BG_SURFACE_ALT: Color32 = Color32::from_rgb(23, 29, 45);
pub const BG_CHASSIS_OUTER: Color32 = Color32::from_rgb(24, 29, 42);
pub const BG_CHASSIS_INNER: Color32 = Color32::from_rgb(8, 10, 16);

pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(34, 42, 63);
pub const BORDER_ACTIVE: Color32 = Color32::from_rgb(56, 70, 102);

pub const ACCENT_CYAN: Color32 = Color32::from_rgb(34, 211, 238);
pub const ACCENT_CYAN_DARK: Color32 = Color32::from_rgb(14, 116, 144);
pub const ACCENT_VIOLET: Color32 = Color32::from_rgb(168, 85, 247);
pub const ACCENT_VIOLET_SOFT: Color32 = Color32::from_rgb(192, 132, 252);
pub const ACCENT_EMERALD: Color32 = Color32::from_rgb(16, 185, 129);
pub const ACCENT_AMBER: Color32 = Color32::from_rgb(245, 158, 11);
pub const ACCENT_ROSE: Color32 = Color32::from_rgb(244, 63, 94);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(241, 245, 249);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(148, 163, 184);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(100, 116, 139);

pub fn apply_flagship_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();

    // Refined typographic scale
    style.text_styles.insert(TextStyle::Heading, FontId::proportional(17.0));
    style.text_styles.insert(TextStyle::Body, FontId::proportional(13.0));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(13.0));
    style.text_styles.insert(TextStyle::Small, FontId::proportional(11.0));
    style.text_styles.insert(TextStyle::Monospace, FontId::monospace(12.5));

    // Comfortable breathing room
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(10.0, 6.0);
    style.spacing.slider_width = 210.0;
    style.spacing.interact_size.y = 26.0;

    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = BG_DEEP;
    visuals.panel_fill = BG_DEEP;
    visuals.extreme_bg_color = Color32::from_rgb(11, 14, 22);
    visuals.faint_bg_color = BG_SURFACE_ALT;

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(34, 211, 238, 42);
    visuals.selection.stroke = Stroke::new(1.2_f32, ACCENT_CYAN);

    visuals.widgets.noninteractive.bg_fill = BG_SURFACE;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = BG_SURFACE_ALT;
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(20, 25, 39);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(31, 40, 62);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(28, 36, 56);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, BORDER_ACTIVE);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = Color32::from_rgb(22, 78, 99);
    visuals.widgets.active.bg_stroke = Stroke::new(1.2_f32, ACCENT_CYAN);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.popup_shadow.blur = 14;
    visuals.popup_shadow.color = Color32::from_rgba_unmultiplied(0, 0, 0, 140);

    style.visuals = visuals;
    ctx.set_style(style);
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(BG_SURFACE)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(16))
}

pub fn sub_card_frame(highlighted: bool) -> egui::Frame {
    egui::Frame::new()
        .fill(if highlighted {
            Color32::from_rgb(19, 34, 48)
        } else {
            BG_SURFACE_ALT
        })
        .stroke(Stroke::new(
            1.0_f32,
            if highlighted {
                Color32::from_rgba_unmultiplied(34, 211, 238, 120)
            } else {
                BORDER_SUBTLE
            },
        ))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(10))
}

pub fn section_header(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.label(
        RichText::new(title)
            .size(16.0)
            .strong()
            .color(TEXT_PRIMARY),
    );
    if !subtitle.is_empty() {
        ui.label(RichText::new(subtitle).size(11.5).color(TEXT_MUTED));
    }
    ui.add_space(6.0);
}

pub fn pill_badge(ui: &mut egui::Ui, text: &str, accent: Color32) {
    egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(
            accent.r(),
            accent.g(),
            accent.b(),
            28,
        ))
        .stroke(Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 110),
        ))
        .corner_radius(CornerRadius::same(20))
        .inner_margin(Margin::symmetric(9, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).strong().color(accent));
        });
}

pub fn primary_button(ui: &mut egui::Ui, enabled: bool, text: &str) -> egui::Response {
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(text).strong().color(Color32::WHITE))
            .fill(ACCENT_CYAN_DARK)
            .stroke(Stroke::new(1.0_f32, ACCENT_CYAN))
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(0.0, 32.0)),
    )
}

pub fn kpi_box(ui: &mut egui::Ui, label: &str, value: &str, accent: Color32) {
    egui::Frame::new()
        .fill(BG_SURFACE_ALT)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(label).size(11.0).color(TEXT_MUTED));
                ui.label(RichText::new(value).size(17.0).strong().monospace().color(accent));
            });
        });
}

/// Converts HSV (h in 0..1, s in 0..1, v in 0..1) to sRGB Color32 for smooth live RGB previews.
pub fn hsv_to_color32(h: f32, s: f32, v: f32) -> Color32 {
    let h = h.rem_euclid(1.0) * 6.0;
    let i = h.floor() as i32;
    let f = h - i as f32;
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    let (r, g, b) = match i {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
}
