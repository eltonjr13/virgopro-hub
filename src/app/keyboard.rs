use super::{
    studio::{stage, Camera},
    theme::*,
    ActiveTab, KeyboardViewMode, VirgoProApp,
};
use crate::layout::{key_label, VIRGOPRO_KEYS};
use crate::protocol::{parse_advanced_keys, AdvancedKeyEntry, KeyTravelConfig};
use egui::{
    pos2, vec2, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind,
    Vec2,
};
use std::collections::HashMap;

type Quad = [Pos2; 4];

fn inside(q: Quad, p: Pos2) -> bool {
    (0..4).all(|i| (q[(i + 1) % 4] - q[i]).rot90().dot(p - q[i]) <= 0.001)
}

// A separating axis test keeps the marquee aligned to rotated keys.
fn intersects(q: Quad, r: Rect) -> bool {
    if !r.intersects(Rect::from_points(&q)) {
        return false;
    }
    (0..4).all(|i| {
        let n = (q[(i + 1) % 4] - q[i]).rot90();
        [
            r.left_top(),
            r.right_top(),
            r.left_bottom(),
            r.right_bottom(),
        ]
        .iter()
        .any(|&p| n.dot(p - q[i]) <= 0.)
    })
}

fn bevel(q: Quad, k: f32) -> Vec<Pos2> {
    let mut out = Vec::with_capacity(8);
    for i in 0..4 {
        for j in [(i + 3) % 4, (i + 1) % 4] {
            out.push(q[i] + (q[j] - q[i]).normalized() * k);
        }
    }
    out
}

fn keyboard_camera(r: Rect, top: bool, offset: Vec2) -> Camera {
    let (yaw, tilt) = if top {
        (0., 0.)
    } else {
        (-0.074 + offset.x, 0.79 + offset.y)
    };
    let distance = if top { 10000. } else { 32. };
    let cam = Camera::new(Pos2::ZERO, 1., yaw, tilt, distance);
    let board = Rect::from_center_size(Pos2::ZERO, vec2(16.75, 5.75));
    let mut bounds = Rect::NOTHING;
    for z in [-0.34, 0.27] {
        for p in cam.face(board, z) {
            bounds.extend_with(p);
        }
    }
    let scale = ((r.width() - 58.) / bounds.width())
        .min((r.height() - 38.) / bounds.height())
        .max(1.);
    Camera::new(
        r.center() - bounds.center().to_vec2() * scale,
        scale,
        yaw,
        tilt,
        distance,
    )
}

fn keys() -> impl Iterator<Item = Rect> {
    let mut x = [-8.; 5];
    VIRGOPRO_KEYS.iter().map(move |k| {
        let left = &mut x[k.row as usize];
        let r = Rect::from_min_size(pos2(*left, k.row as f32 - 2.5), vec2(k.width_u, 1.));
        *left += k.width_u;
        r.shrink(0.032)
    })
}

impl VirgoProApp {
    fn keyboard_tools(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if self.calibration_active {
                ui.colored_label(
                    ACCENT_EMERALD,
                    format!(
                        "Calibração  {}/{}",
                        self.calibrated_keys.len(),
                        VIRGOPRO_KEYS.len()
                    ),
                );
            } else {
                let text = match self.selected_keys.len() {
                    0 => "Sem seleção".into(),
                    1 => format!(
                        "Tecla  {}",
                        key_label(*self.selected_keys.iter().next().unwrap())
                    ),
                    n => format!("{n} teclas"),
                };
                ui.label(RichText::new(text).font(display(13.)).color(ACCENT));
            }
            ui.separator();
            for (label, preset) in [
                ("Todas", &[][..]),
                ("WASD", &[17, 31, 32, 33]),
                ("Setas", &[58, 72, 73, 74]),
                (
                    "Modificadores",
                    &[0, 15, 30, 45, 57, 60, 61, 62, 69, 70, 71],
                ),
                ("Limpar", &[]),
            ] {
                if ui.small_button(label).clicked() {
                    self.selected_keys = if label == "Todas" {
                        VIRGOPRO_KEYS.iter().map(|k| k.index).collect()
                    } else {
                        preset.iter().copied().collect()
                    };
                    self.sync_editor_from_selection();
                }
            }
            ui.separator();
            if self.active_tab != ActiveTab::Lighting {
                egui::ComboBox::from_id_salt("overlay")
                    .width(91.)
                    .selected_text(match self.kb_view_mode {
                        KeyboardViewMode::Actuation => "Atuação",
                        KeyboardViewMode::Heatmap => "Mapa",
                        KeyboardViewMode::RgbPreview => "RGB",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.kb_view_mode,
                            KeyboardViewMode::Actuation,
                            "Atuação",
                        );
                        ui.selectable_value(
                            &mut self.kb_view_mode,
                            KeyboardViewMode::Heatmap,
                            "Mapa de atuação",
                        );
                        ui.selectable_value(
                            &mut self.kb_view_mode,
                            KeyboardViewMode::RgbPreview,
                            "RGB",
                        );
                    });
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.selectable_label(self.studio.top, "Topo").clicked() {
                    self.studio.top = true;
                    self.studio.orbit = false;
                }
                if ui
                    .selectable_label(!self.studio.top && !self.studio.orbit, "3D")
                    .on_hover_text("Restaurar perspectiva e selecionar teclas")
                    .clicked()
                {
                    self.studio.top = false;
                    self.studio.orbit = false;
                    self.studio.keyboard = Vec2::ZERO;
                }
                if ui
                    .selectable_label(self.studio.orbit, "Girar")
                    .on_hover_text(
                        "Arraste para ajustar o ângulo. Clique em Girar de novo para selecionar.",
                    )
                    .clicked()
                {
                    self.studio.top = false;
                    self.studio.orbit = !self.studio.orbit;
                }
            });
        });
    }

    pub(super) fn render_keyboard_canvas(&mut self, ui: &mut egui::Ui) {
        let adv_entries = parse_advanced_keys(&self.keymap, &self.advanced_keys);
        let mut badges = HashMap::new();
        for entry in &adv_entries {
            let badge = match entry {
                AdvancedKeyEntry::Socd(_) => ("SOCD", ACCENT_AMBER),
                AdvancedKeyEntry::RapidShift(_) => ("RS", ACCENT_AMBER),
                AdvancedKeyEntry::Dks(_) => ("DKS", ACCENT),
                AdvancedKeyEntry::ModTap(_) => ("MT", ACCENT_EMERALD),
                AdvancedKeyEntry::Toggle(_) => ("TGL", ACCENT_ROSE),
            };
            for k in entry.key_indices() {
                badges.insert(k, badge);
            }
        }

        let width = ui.available_width();
        let height = (width * 0.354).clamp(290., 420.);
        let (area, response) = ui.allocate_exact_size(vec2(width, height), Sense::click_and_drag());
        let p = ui.painter_at(area);
        stage(&p, area);

        let orbit = self.studio.orbit || response.dragged_by(egui::PointerButton::Secondary);
        if orbit && response.dragged() {
            let delta = response.drag_delta();
            self.studio.keyboard =
                (self.studio.keyboard + delta * 0.003).clamp(vec2(-0.16, -0.48), vec2(0.30, 0.19));
            self.studio.top = false;
        }
        let cam = keyboard_camera(area, self.studio.top, self.studio.keyboard);
        let board = Rect::from_center_size(Pos2::ZERO, vec2(16.65, 5.67));
        let max_travel = self.device_info.max_travel_mm().max(3.5);
        let key_faces: Vec<_> = keys()
            .zip(VIRGOPRO_KEYS)
            .map(|(r, k)| {
                let depth = self.live_depths.get(&k.index).copied().unwrap_or(0.);
                let z = 0.245 - 0.136 * (depth / max_travel).clamp(0., 1.);
                (r, cam.face(r, z), cam.face(r.shrink(0.057), z), depth)
            })
            .collect();
        let hover = response
            .hover_pos()
            .and_then(|pt| key_faces.iter().rposition(|(_, q, _, _)| inside(*q, pt)));
        if !orbit {
            if hover.is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let additive = ui.input(|i| i.modifiers.ctrl || i.modifiers.shift);
            if response.drag_started() {
                self.drag_select_start = ui.input(|i| i.pointer.press_origin());
            }
            if response.dragged() || response.drag_stopped() {
                self.drag_select_current =
                    response.interact_pointer_pos().or(self.drag_select_current);
            }
            if response.drag_stopped() {
                if let (Some(a), Some(b)) = (
                    self.drag_select_start.take(),
                    self.drag_select_current.take(),
                ) {
                    let r = Rect::from_two_pos(a, b);
                    if !additive {
                        self.selected_keys.clear();
                    }
                    for (key, (_, q, _, _)) in VIRGOPRO_KEYS.iter().zip(&key_faces) {
                        if intersects(*q, r) {
                            self.selected_keys.insert(key.index);
                        }
                    }
                    self.sync_editor_from_selection();
                }
            }
            if response.clicked() {
                if let Some(pt) = response.interact_pointer_pos() {
                    if let Some(i) = key_faces.iter().rposition(|(_, q, _, _)| inside(*q, pt)) {
                        let idx = VIRGOPRO_KEYS[i].index;
                        if !additive {
                            self.selected_keys.clear();
                        }
                        if !self.selected_keys.remove(&idx) {
                            self.selected_keys.insert(idx);
                        }
                        self.sync_editor_from_selection();
                    }
                }
            }
        } else {
            self.drag_select_start = None;
            self.drag_select_current = None;
            if response.hovered() || response.dragged() {
                ui.ctx().set_cursor_icon(if response.dragged() {
                    egui::CursorIcon::Grabbing
                } else {
                    egui::CursorIcon::Grab
                });
            }
        }
        let solid = |q: Quad, k: f32, fill, edge| {
            p.add(Shape::convex_polygon(bevel(q, k), fill, edge));
        };
        for i in (0..10).rev() {
            let shade = cam
                .face(board.expand(i as f32 * 0.027), -0.33)
                .map(|pt| pt + vec2(0., 6.));
            solid(shade, 10., Color32::from_black_alpha(26), Stroke::NONE);
        }
        for j in (0..=12).rev() {
            let v = if j == 11 { 58 } else { 23 + (12 - j) * 2 };
            solid(
                cam.face(board, -0.022 * j as f32),
                7.,
                Color32::from_rgb(v, v + 2, v + 5),
                Stroke::NONE,
            );
        }
        solid(
            cam.face(board, 0.),
            7.,
            Color32::from_rgb(55, 58, 62),
            Stroke::new(1.2_f32, Color32::from_gray(117)),
        );
        solid(
            cam.face(board.shrink(0.109), 0.01),
            5.,
            Color32::from_rgb(10, 11, 13),
            Stroke::new(1.0_f32, Color32::from_gray(26)),
        );
        let time = ui.input(|i| i.time) as f32;
        let rgb = self.active_tab == ActiveTab::Lighting
            || self.kb_view_mode == KeyboardViewMode::RgbPreview;
        let heat = !rgb && self.kb_view_mode == KeyboardViewMode::Heatmap;
        if rgb && self.general.light_mode() != 18 && ui.is_rect_visible(area) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(33));
        }
        for (i, (key, &(r, q, face, depth))) in VIRGOPRO_KEYS.iter().zip(&key_faces).enumerate() {
            let idx = key.index;
            let sel = self.selected_keys.contains(&idx);
            let hot = hover == Some(i) && !orbit;
            let off = idx as usize * 10;
            let cfg = self
                .key_travels
                .get(off..off + 10)
                .filter(|_| self.connected)
                .map(KeyTravelConfig::decode);
            let rt = cfg.is_some_and(|c| c.rapid_trigger_en);
            let mm = cfg.map_or(0., |c| c.press_marker as f32 * self.device_info.key_step_mm);
            let glow = self.compute_key_glow(
                idx,
                r.center().x / 16. + 0.5,
                key.row as f32 / 4.,
                time,
                rgb,
                sel,
                rt,
            );
            let base = cam.face(r, 0.024);
            if glow.a() > 0 {
                solid(cam.face(r.expand(0.052), 0.06), 4., glow, Stroke::NONE);
            }
            let modifier =
                key.width_u > 1. || key.is_modifier || matches!(idx, 0 | 14 | 29 | 44 | 59 | 70);
            let mut color = if modifier {
                Color32::from_rgb(54, 57, 63)
            } else {
                Color32::from_rgb(85, 89, 96)
            };
            if self.calibration_active {
                if self.calibrated_keys.contains(&idx) {
                    color = Color32::from_rgb(26, 104, 77);
                } else if self.live_adc.contains_key(&idx) {
                    color = Color32::from_rgb(110, 79, 32);
                }
            } else if heat && cfg.is_some() {
                let t = (mm / max_travel).clamp(0., 1.);
                color = Color32::from_rgb(
                    (138. - t * 93.) as u8,
                    (67. + t * 27.) as u8,
                    (50. + t * 95.) as u8,
                );
            } else if rgb {
                color = color.gamma_multiply(0.72).to_opaque();
                color = color.lerp_to_gamma(glow.to_opaque(), if glow.a() > 0 { 0.42 } else { 0. });
            } else if sel {
                color = ACCENT;
            }
            if hot {
                color = color.lerp_to_gamma(Color32::WHITE, 0.16);
            }
            let ink = if sel && !rgb && !heat && !self.calibration_active {
                BG_DEEP
            } else {
                TEXT_PRIMARY
            };
            let edge = if sel {
                ACCENT
            } else if hot {
                Color32::WHITE
            } else if rt {
                ACCENT_VIOLET
            } else {
                color.lerp_to_gamma(Color32::WHITE, 0.15)
            };
            let dark = |v| color.lerp_to_gamma(Color32::BLACK, v);
            solid(base, 3., dark(0.69), Stroke::NONE);
            solid([q[0], q[1], base[2], base[3]], 3., dark(0.58), Stroke::NONE);
            solid(
                q,
                3.5,
                dark(0.33),
                Stroke::new(if sel { 1.5 } else { 0.65_f32 }, edge),
            );
            solid(face, 2.6, color, Stroke::NONE);
            p.line_segment(
                [face[0] + vec2(3., 0.), face[1] - vec2(3., 0.)],
                Stroke::new(1.0_f32, Color32::from_white_alpha(53)),
            );
            if depth > 0.02 {
                let f = (depth / max_travel).clamp(0., 1.);
                solid(
                    [
                        face[3].lerp(face[0], f),
                        face[2].lerp(face[1], f),
                        face[2],
                        face[3],
                    ],
                    1.,
                    Color32::from_rgba_unmultiplied(96, 235, 173, 149),
                    Stroke::NONE,
                );
            }
            let bounds = Rect::from_points(&face);
            let note = if self.calibration_active {
                if self.calibrated_keys.contains(&idx) {
                    Some(("OK".into(), ACCENT_EMERALD))
                } else {
                    self.live_adc
                        .get(&idx)
                        .map(|adc| (adc.to_string(), ACCENT_AMBER))
                }
            } else if let Some(&(badge, col)) = badges.get(&idx) {
                Some((badge.to_string(), col))
            } else if cfg.is_some() && (heat || rt || hot || sel) && !rgb {
                Some((format!("{mm:.1}{}", if rt { " RT" } else { "" }), ink))
            } else {
                None
            };
            let center = bounds.center();
            let fs = (bounds.height() * 0.43)
                .clamp(10., 15.)
                .min(if key.label.len() > 3 { 11.5 } else { 15. });
            let mut offset = 0.;
            if let Some((text, col)) = note {
                if bounds.height() > 22. {
                    offset = -5.;
                    p.text(
                        center + vec2(0., 6.),
                        Align2::CENTER_CENTER,
                        text,
                        FontId::monospace(9.),
                        if ink == BG_DEEP { ink } else { col },
                    );
                }
            }
            p.text(
                center + vec2(0., offset),
                Align2::CENTER_CENTER,
                key.label,
                display(fs),
                ink,
            );
        }
        if let (Some(a), Some(b)) = (self.drag_select_start, self.drag_select_current) {
            p.rect(
                Rect::from_two_pos(a, b),
                2,
                Color32::from_rgba_unmultiplied(191, 246, 83, 37),
                Stroke::new(1.0_f32, ACCENT),
                StrokeKind::Inside,
            );
        }
        if orbit {
            p.text(
                area.left_bottom() + vec2(24., -10.),
                Align2::LEFT_BOTTOM,
                "Arraste para girar",
                FontId::proportional(12.),
                ACCENT,
            );
        }
        self.keyboard_tools(ui);
    }
    #[allow(clippy::too_many_arguments)]
    fn compute_key_glow(
        &self,
        key_idx: u8,
        norm_x: f32,
        norm_y: f32,
        time_s: f32,
        show_rgb_mode: bool,
        is_selected: bool,
        rt_en: bool,
    ) -> Color32 {
        if is_selected && !show_rgb_mode {
            return Color32::from_rgba_unmultiplied(191, 246, 83, 112);
        }
        if !show_rgb_mode {
            return if rt_en {
                Color32::from_rgba_unmultiplied(168, 85, 247, 45)
            } else {
                Color32::TRANSPARENT
            };
        }

        let mode = self.general.light_mode();
        if mode == 18 {
            return Color32::TRANSPARENT;
        }

        let brightness = (self.general.brightness() as f32
            / self.device_info.light_rank_max.max(4) as f32)
            .clamp(0.2, 1.0);
        let speed = 0.25 + (self.general.speed_ui() as f32) * 0.22;
        let dir = if self.general.direction() == 0 {
            1.0
        } else {
            -1.0
        };
        let alpha = (95.0 * brightness) as u8;

        if mode == 17 {
            let base = (key_idx as usize) * 3;
            if base + 2 < self.custom_rgb.len() {
                let (r, g, b) = (
                    self.custom_rgb[base],
                    self.custom_rgb[base + 1],
                    self.custom_rgb[base + 2],
                );
                if r > 0 || g > 0 || b > 0 {
                    return Color32::from_rgba_unmultiplied(r, g, b, alpha);
                }
            }
            return Color32::TRANSPARENT;
        }

        let c = if self.general.rainbow() || matches!(mode, 0 | 1 | 2 | 4 | 8 | 14 | 16) {
            let hue = match mode {
                8 => time_s * speed * 0.25,
                3 => {
                    ((norm_x - 0.5).atan2(norm_y - 0.5) / std::f32::consts::TAU)
                        + time_s * speed * 0.3 * dir
                }
                _ => norm_x * 0.85 + norm_y * 0.15 - time_s * speed * 0.35 * dir,
            };
            hsv_to_color32(hue, 0.9, 1.0)
        } else {
            let [r, g, b] = self.general.rgb();
            let pulse = if mode == 9 {
                0.35 + 0.65 * ((time_s * speed * 2.5).sin() * 0.5 + 0.5)
            } else {
                1.0
            };
            Color32::from_rgb(
                (r as f32 * pulse) as u8,
                (g as f32 * pulse) as u8,
                (b as f32 * pulse) as u8,
            )
        };

        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn projected_key_centers_select_one_physical_key_in_every_view() {
        let area = Rect::from_min_size(pos2(13., 26.), vec2(842., 298.));
        for (top, offset) in [
            (true, Vec2::ZERO),
            (false, Vec2::ZERO),
            (false, vec2(0.3, 0.19)),
            (false, vec2(-0.16, -0.48)),
        ] {
            let cam = keyboard_camera(area, top, offset);
            let faces: Vec<_> = keys().map(|r| cam.face(r, 0.245)).collect();
            assert_eq!(faces.len(), VIRGOPRO_KEYS.len());
            for (i, r) in keys().enumerate() {
                let pt = cam.project([r.center().x, r.center().y, 0.245]);
                assert!(area.contains(pt));
                let box_at_center = Rect::from_center_size(pt, vec2(4., 4.));
                for (j, &q) in faces.iter().enumerate() {
                    assert_eq!(inside(q, pt), i == j, "click {i} against {j}");
                    assert_eq!(intersects(q, box_at_center), i == j, "drag {i} against {j}");
                }
            }
        }
    }
}
