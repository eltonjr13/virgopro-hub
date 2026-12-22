use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Vec2};

use crate::app::theme::{
    ACCENT_AMBER, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_VIOLET, ACCENT_VIOLET_SOFT, BG_DEEP,
    BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};

pub struct SwitchVizParams<'a> {
    pub key_label: &'a str,
    pub max_travel_mm: f32,
    pub actuation_mm: f32,
    pub release_mm: f32,
    pub rapid_trigger_en: bool,
    pub rt_press_mm: f32,
    pub rt_release_mm: f32,
    pub deadzone_mm: f32,
    pub live_depth_mm: f32,
    pub live_active: bool,
}

/// Renders an interactive Wootility-style cross-section diagram of a Hall Effect magnetic switch:
/// - Keycap top & MX cross stem that physically depresses in real time
/// - Compressing coil spring & bottom neodymium magnet
/// - PCB & glowing Hall Effect sensor IC when actuated
/// - Travel ruler (0.0mm .. max_mm) with Actuation, Release, Rapid Trigger band, and Deadzone
pub fn render_magnetic_switch_visualizer(ui: &mut egui::Ui, p: &SwitchVizParams<'_>) {
    let max_mm = p.max_travel_mm.max(3.5);
    let depth = p.live_depth_mm.clamp(0.0, max_mm);
    let frac = (depth / max_mm).clamp(0.0, 1.0);
    let actuated = depth >= p.actuation_mm && depth > 0.05;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("Corte do Switch — {}", p.key_label))
                .strong()
                .size(14.0)
                .color(TEXT_PRIMARY),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let status_txt = if p.live_active {
                if actuated {
                    format!("● ACIONADO ({:.2} mm)", depth)
                } else {
                    format!("○ {:.2} mm", depth)
                }
            } else {
                format!("Atuação {:.2} mm", p.actuation_mm)
            };
            let col = if actuated {
                ACCENT_EMERALD
            } else if p.live_active {
                ACCENT_CYAN
            } else {
                TEXT_SECONDARY
            };
            ui.label(RichText::new(status_txt).size(11.5).monospace().color(col));
        });
    });
    ui.add_space(6.0);

    let desired = Vec2::new(ui.available_width().max(220.0), 255.0);
    let (rect, _) = ui.allocate_exact_size(desired, Sense::hover());
    let painter = ui.painter_at(rect);

    // Background container
    painter.rect(
        rect,
        CornerRadius::same(10),
        BG_DEEP,
        Stroke::new(1.0_f32, BORDER_SUBTLE),
        egui::StrokeKind::Inside,
    );

    // Travel coordinate mapping: y_top = 0.0 mm (resting), y_bot = max_mm (bottomed out)
    let travel_top = rect.min.y + 56.0;
    let travel_bot = rect.max.y - 54.0;
    let travel_span = (travel_bot - travel_top).max(40.0);
    let y_for_mm = |mm: f32| -> f32 {
        travel_top + (mm / max_mm).clamp(0.0, 1.0) * travel_span
    };

    let switch_cx = rect.min.x + rect.width() * 0.36;
    let ruler_x = rect.min.x + rect.width() * 0.66;

    // 1. PCB & Hall Sensor IC at bottom
    let pcb_rect = Rect::from_min_max(
        Pos2::new(switch_cx - 64.0, travel_bot + 16.0),
        Pos2::new(switch_cx + 64.0, travel_bot + 28.0),
    );
    painter.rect_filled(pcb_rect, CornerRadius::same(3), Color32::from_rgb(16, 42, 34));
    painter.rect_stroke(
        pcb_rect,
        CornerRadius::same(3),
        Stroke::new(1.0_f32, Color32::from_rgb(30, 88, 68)),
        egui::StrokeKind::Inside,
    );

    // Hall sensor chip
    let hall_rect = Rect::from_center_size(
        Pos2::new(switch_cx, pcb_rect.min.y - 3.0),
        Vec2::new(22.0, 8.0),
    );
    let hall_glow = if actuated {
        Color32::from_rgba_unmultiplied(16, 185, 129, 95)
    } else {
        Color32::from_rgba_unmultiplied(34, 211, 238, 45)
    };
    painter.circle_filled(hall_rect.center(), 18.0 + frac * 8.0, hall_glow);
    painter.rect_filled(hall_rect, CornerRadius::same(2), Color32::from_rgb(28, 34, 48));
    painter.rect_stroke(
        hall_rect,
        CornerRadius::same(2),
        Stroke::new(1.0_f32, if actuated { ACCENT_EMERALD } else { ACCENT_CYAN }),
        egui::StrokeKind::Inside,
    );
    painter.text(
        Pos2::new(switch_cx, pcb_rect.max.y + 10.0),
        egui::Align2::CENTER_CENTER,
        "SENSOR HALL",
        egui::FontId::monospace(9.5),
        TEXT_MUTED,
    );

    // 2. Switch outer housing (smoked translucent polycarbonate)
    let housing_rect = Rect::from_min_max(
        Pos2::new(switch_cx - 48.0, travel_top + 6.0),
        Pos2::new(switch_cx + 48.0, travel_bot + 15.0),
    );
    painter.rect(
        housing_rect,
        CornerRadius::same(7),
        Color32::from_rgba_unmultiplied(30, 38, 56, 150),
        Stroke::new(1.2_f32, Color32::from_rgb(64, 78, 110)),
        egui::StrokeKind::Inside,
    );
    // Inner cavity
    let cavity_rect = Rect::from_min_max(
        Pos2::new(switch_cx - 34.0, travel_top + 14.0),
        Pos2::new(switch_cx + 34.0, travel_bot + 10.0),
    );
    painter.rect_filled(cavity_rect, CornerRadius::same(4), Color32::from_rgb(13, 17, 27));

    // 3. Animated stem + keycap + compressing spring + magnet
    let stem_offset = frac * (travel_span * 0.62);
    let cap_top_y = rect.min.y + 16.0 + stem_offset;

    // Keycap silhouette
    let cap_rect = Rect::from_center_size(
        Pos2::new(switch_cx, cap_top_y + 13.0),
        Vec2::new(76.0, 26.0),
    );
    painter.rect(
        cap_rect,
        CornerRadius::same(6),
        Color32::from_rgb(35, 44, 66),
        Stroke::new(
            1.4_f32,
            if actuated {
                ACCENT_EMERALD
            } else {
                ACCENT_CYAN
            },
        ),
        egui::StrokeKind::Inside,
    );
    painter.text(
        cap_rect.center(),
        egui::Align2::CENTER_CENTER,
        p.key_label,
        egui::FontId::proportional(12.0),
        TEXT_PRIMARY,
    );

    // Stem shaft + slider block
    let stem_rect = Rect::from_min_max(
        Pos2::new(switch_cx - 8.0, cap_rect.max.y),
        Pos2::new(switch_cx + 8.0, cap_rect.max.y + 22.0),
    );
    painter.rect_filled(stem_rect, CornerRadius::same(2), ACCENT_VIOLET);

    let slider_top = stem_rect.max.y - 2.0;
    let slider_bot = slider_top + 28.0;
    let slider_rect = Rect::from_min_max(
        Pos2::new(switch_cx - 22.0, slider_top),
        Pos2::new(switch_cx + 22.0, slider_bot),
    );
    painter.rect(
        slider_rect,
        CornerRadius::same(4),
        Color32::from_rgb(124, 58, 237),
        Stroke::new(1.0_f32, ACCENT_VIOLET_SOFT),
        egui::StrokeKind::Inside,
    );

    // Compressing coil spring between slider_bot and cavity bottom
    let spring_top = slider_bot + 2.0;
    let spring_bot = cavity_rect.max.y - 2.0;
    let coils = 6;
    if spring_bot > spring_top + 6.0 {
        let mut pts = Vec::with_capacity(coils * 2 + 2);
        pts.push(Pos2::new(switch_cx, spring_top));
        for i in 0..coils {
            let t0 = (i as f32 + 0.25) / coils as f32;
            let t1 = (i as f32 + 0.75) / coils as f32;
            let y0 = spring_top + t0 * (spring_bot - spring_top);
            let y1 = spring_top + t1 * (spring_bot - spring_top);
            pts.push(Pos2::new(switch_cx - 12.0, y0));
            pts.push(Pos2::new(switch_cx + 12.0, y1));
        }
        pts.push(Pos2::new(switch_cx, spring_bot));
        painter.add(egui::Shape::line(
            pts,
            Stroke::new(1.5_f32, Color32::from_rgb(202, 165, 92)),
        ));
    }

    // Neodymium magnet embedded at the tip of the stem
    let magnet_rect = Rect::from_center_size(
        Pos2::new(switch_cx, slider_bot + 4.0),
        Vec2::new(14.0, 12.0),
    );
    painter.rect_filled(
        magnet_rect,
        CornerRadius::same(2),
        Color32::from_rgb(203, 213, 225),
    );
    painter.rect_filled(
        Rect::from_min_max(
            Pos2::new(magnet_rect.min.x, magnet_rect.center().y),
            magnet_rect.max,
        ),
        CornerRadius::same(1),
        ACCENT_CYAN,
    );

    // 4. Right-side precision travel ruler & zone overlays
    let bar_rect = Rect::from_min_max(
        Pos2::new(ruler_x, travel_top),
        Pos2::new(ruler_x + 16.0, travel_bot),
    );
    painter.rect(
        bar_rect,
        CornerRadius::same(6),
        Color32::from_rgb(18, 23, 36),
        Stroke::new(1.0_f32, BORDER_SUBTLE),
        egui::StrokeKind::Inside,
    );

    // Bottom deadzone band
    if p.deadzone_mm > 0.01 {
        let dz_top = y_for_mm((max_mm - p.deadzone_mm).max(0.0));
        painter.rect_filled(
            Rect::from_min_max(
                Pos2::new(bar_rect.min.x + 1.0, dz_top),
                Pos2::new(bar_rect.max.x - 1.0, bar_rect.max.y - 1.0),
            ),
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(245, 158, 11, 100),
        );
    }

    // Rapid Trigger active zone band (below actuation point)
    let act_y = y_for_mm(p.actuation_mm);
    if p.rapid_trigger_en {
        let rt_end_y = y_for_mm((max_mm - p.deadzone_mm).max(p.actuation_mm));
        painter.rect_filled(
            Rect::from_min_max(
                Pos2::new(bar_rect.min.x + 2.0, act_y),
                Pos2::new(bar_rect.max.x - 2.0, rt_end_y),
            ),
            CornerRadius::same(3),
            Color32::from_rgba_unmultiplied(168, 85, 247, 85),
        );
    }

    // Live depth fill inside ruler
    if depth > 0.02 {
        let cur_y = y_for_mm(depth);
        painter.rect_filled(
            Rect::from_min_max(
                Pos2::new(bar_rect.min.x + 3.0, travel_top + 2.0),
                Pos2::new(bar_rect.max.x - 3.0, cur_y),
            ),
            CornerRadius::same(3),
            if actuated { ACCENT_EMERALD } else { ACCENT_CYAN },
        );
    }

    // Actuation line & callout
    painter.line_segment(
        [
            Pos2::new(bar_rect.min.x - 10.0, act_y),
            Pos2::new(bar_rect.max.x + 10.0, act_y),
        ],
        Stroke::new(2.0_f32, ACCENT_CYAN),
    );
    painter.text(
        Pos2::new(bar_rect.max.x + 14.0, act_y - 6.0),
        egui::Align2::LEFT_CENTER,
        format!("Atuação {:.2}mm", p.actuation_mm),
        egui::FontId::proportional(10.5),
        ACCENT_CYAN,
    );

    // Release line if distinct
    if (p.release_mm - p.actuation_mm).abs() > 0.04 {
        let rel_y = y_for_mm(p.release_mm);
        painter.line_segment(
            [
                Pos2::new(bar_rect.min.x - 6.0, rel_y),
                Pos2::new(bar_rect.max.x + 6.0, rel_y),
            ],
            Stroke::new(1.4_f32, Color32::from_rgb(96, 165, 250)),
        );
        painter.text(
            Pos2::new(bar_rect.max.x + 14.0, rel_y + 7.0),
            egui::Align2::LEFT_CENTER,
            format!("Soltar {:.2}mm", p.release_mm),
            egui::FontId::proportional(10.0),
            Color32::from_rgb(96, 165, 250),
        );
    }

    // RT badge callout
    if p.rapid_trigger_en {
        painter.text(
            Pos2::new(bar_rect.max.x + 14.0, act_y + 12.0),
            egui::Align2::LEFT_CENTER,
            format!("RT ↓{:.2} / ↑{:.2}", p.rt_press_mm, p.rt_release_mm),
            egui::FontId::proportional(10.0),
            ACCENT_VIOLET_SOFT,
        );
    }

    // Deadzone label
    if p.deadzone_mm > 0.01 {
        painter.text(
            Pos2::new(bar_rect.max.x + 14.0, travel_bot - 6.0),
            egui::Align2::LEFT_CENTER,
            format!("DZ {:.2}mm", p.deadzone_mm),
            egui::FontId::proportional(10.0),
            ACCENT_AMBER,
        );
    }

    // Top / Bottom mm labels
    painter.text(
        Pos2::new(bar_rect.center().x, travel_top - 10.0),
        egui::Align2::CENTER_CENTER,
        "0.0 mm",
        egui::FontId::monospace(9.5),
        TEXT_MUTED,
    );
    painter.text(
        Pos2::new(bar_rect.center().x, travel_bot + 11.0),
        egui::Align2::CENTER_CENTER,
        format!("{:.1} mm", max_mm),
        egui::FontId::monospace(9.5),
        TEXT_MUTED,
    );
}
