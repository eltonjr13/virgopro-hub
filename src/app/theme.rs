use eframe::egui::{self, Color32, CornerRadius, FontId, Margin, RichText, Stroke, TextStyle, Vec2};

pub const BG_DEEP: Color32 = Color32::from_rgb(16,17,19);
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(21,22,24);
pub const BG_SURFACE: Color32 = Color32::from_rgb(26,27,30);
pub const BG_SURFACE_ALT: Color32 = Color32::from_rgb(35,37,40);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(48,50,54);
pub const BORDER_ACTIVE: Color32 = Color32::from_rgb(84,88,93);
pub const ACCENT: Color32 = Color32::from_rgb(191,246,83);
pub const ACCENT_VIOLET: Color32 = Color32::from_rgb(181,173,247);
pub const ACCENT_VIOLET_SOFT: Color32 = Color32::from_rgb(198,193,252);
pub const ACCENT_EMERALD: Color32 = Color32::from_rgb(101,222,170);
pub const ACCENT_AMBER: Color32 = Color32::from_rgb(247,190,104);
pub const ACCENT_ROSE: Color32 = Color32::from_rgb(255,116,120);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(245,246,246);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(198,201,205);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(153,157,165);

pub fn display(size:f32)->FontId {
    FontId::new(size, egui::FontFamily::Name("display".into()))
}

pub fn apply_theme(ctx:&egui::Context){
    let mut fonts=egui::FontDefinitions::default();
    let body=egui::FontFamily::Proportional;
    let title=egui::FontFamily::Name("display".into());
    fonts.families.insert(title.clone(),fonts.families[&body].clone());
    let dir=std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into())).join("Fonts");
    for (family,file) in [(body,"segoeui.ttf"),(title,"segoeuib.ttf")]{
        if let Ok(data)=std::fs::read(dir.join(file)) {
            fonts.font_data.insert(file.into(),egui::FontData::from_owned(data).into());
            fonts.families.get_mut(&family).unwrap().insert(0,file.into());
        }
    }
    ctx.set_fonts(fonts);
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
    style.spacing.slider_width = 170.0;
    style.spacing.interact_size.y = 26.0;

    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = BG_DEEP;
    visuals.panel_fill = BG_DEEP;
    visuals.extreme_bg_color = Color32::from_rgb(15, 16, 17);
    visuals.faint_bg_color = BG_SURFACE_ALT;

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(191, 246, 83, 42);
    visuals.selection.stroke = Stroke::new(1.2_f32, ACCENT);

    visuals.widgets.noninteractive.bg_fill = BG_SURFACE;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(5);

    visuals.widgets.inactive.bg_fill = BG_SURFACE_ALT;
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(37, 39, 42);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(5);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(55, 58, 62);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(48, 51, 54);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, BORDER_ACTIVE);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(5);

    visuals.widgets.active.bg_fill = Color32::from_rgb(57, 72, 40);
    visuals.widgets.active.bg_stroke = Stroke::new(1.2_f32, ACCENT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(5);

    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.popup_shadow.blur = 14;
    visuals.popup_shadow.color = Color32::from_rgba_unmultiplied(0, 0, 0, 140);

    visuals.slider_trailing_fill=true;
    visuals.handle_shape=egui::style::HandleShape::Circle;
    visuals.selection.bg_fill=Color32::from_rgb(63,80,37);
    style.visuals = visuals;
    ctx.set_style(style);
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(BG_SURFACE)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(18))
}

pub fn sub_card_frame(highlighted: bool) -> egui::Frame {
    egui::Frame::new()
        .fill(if highlighted {
            Color32::from_rgb(39, 45, 33)
        } else {
            BG_SURFACE_ALT
        })
        .stroke(Stroke::new(
            1.0_f32,
            if highlighted {
                Color32::from_rgba_unmultiplied(191, 246, 83, 120)
            } else {
                BORDER_SUBTLE
            },
        ))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::same(5))
}

pub fn section_header(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y=3.;
        ui.label(RichText::new(title).font(display(16.0)).color(TEXT_PRIMARY));
        if !subtitle.is_empty(){ ui.label(RichText::new(subtitle).size(12.5).color(TEXT_MUTED)); }
    });
    ui.add_space(3.);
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
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(9, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).strong().color(accent));
        });
}

pub fn primary_button(ui: &mut egui::Ui, enabled: bool, text: &str) -> egui::Response {
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(text).font(display(13.0)).color(BG_DEEP))
            .fill(ACCENT)
            .stroke(Stroke::new(1.0_f32, ACCENT))
            .corner_radius(CornerRadius::same(5))
            .min_size(Vec2::new(0.0, 32.0)),
    )
}

pub fn kpi_box(ui: &mut egui::Ui, label: &str, value: &str, accent: Color32) {
    egui::Frame::new()
        .fill(BG_SURFACE_ALT)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(5))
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
