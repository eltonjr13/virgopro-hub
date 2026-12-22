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
        // Draw any 4-corner wall as 2 explicit triangles to guarantee zero non-convex spikes
        let tri_quad = |q: Quad, fill: Color32| {
            let mut m = egui::Mesh::default();
            for pt in q {
                m.colored_vertex(pt, fill);
            }
            m.add_triangle(0, 1, 2);
            m.add_triangle(0, 2, 3);
            p.add(Shape::mesh(m));
        };
        // Deep grounded contact shadow under the case
        for i in (0..10).rev() {
            let shade = cam
                .face(board.expand(i as f32 * 0.030), -0.34)
                .map(|pt| pt + vec2(0., 7.));
            solid(shade, 10., Color32::from_black_alpha(28), Stroke::NONE);
        }

        // Iconic Virgo Pro left-side woven strap with dark bracket & 2 metallic rivets
        {
            let bx = board.left();
            let strap_y0 = -1.22;
            let strap_y1 = -0.14;
            // Dark mounting bracket jutting slightly off the left case wall
            let br_rect = Rect::from_min_max(
                pos2(bx - 0.24, strap_y0 - 0.06),
                pos2(bx + 0.06, strap_y1 + 0.06),
            );
            for j in (0..=4).rev() {
                let z = -0.14 + j as f32 * 0.032;
                solid(
                    cam.face(br_rect, z),
                    3.0,
                    Color32::from_rgb(24 + j * 4, 26 + j * 4, 30 + j * 4),
                    Stroke::NONE,
                );
            }
            // Lower folded shadow side of the strap loop
            let strap_bot = [
                cam.project([bx - 0.14, strap_y0 + 0.08, -0.11]),
                cam.project([bx - 0.88, strap_y0 + 0.14, -0.17]),
                cam.project([bx - 0.88, strap_y1 - 0.14, -0.17]),
                cam.project([bx - 0.14, strap_y1 - 0.08, -0.11]),
            ];
            solid(
                strap_bot,
                4.0,
                Color32::from_rgb(108, 112, 120),
                Stroke::NONE,
            );
            // Upper light-gray / off-white woven strap loop
            let strap_top = [
                cam.project([bx - 0.14, strap_y0 + 0.04, -0.02]),
                cam.project([bx - 0.86, strap_y0 + 0.12, -0.09]),
                cam.project([bx - 0.86, strap_y1 - 0.12, -0.09]),
                cam.project([bx - 0.14, strap_y1 - 0.04, -0.02]),
            ];
            solid(
                strap_top,
                4.5,
                Color32::from_rgb(188, 192, 198),
                Stroke::new(0.8_f32, Color32::from_rgb(225, 228, 234)),
            );
            // Inner stitch/fold shadow line
            p.line_segment(
                [
                    cam.project([bx - 0.22, strap_y0 + 0.10, -0.02]),
                    cam.project([bx - 0.78, strap_y0 + 0.17, -0.08]),
                ],
                Stroke::new(0.8_f32, Color32::from_black_alpha(45)),
            );
            // Two metallic rivets/studs on the strap
            for ry in [strap_y0 + 0.30, strap_y1 - 0.30] {
                let c_pt = cam.project([bx - 0.50, ry, -0.04]);
                p.circle_filled(c_pt + vec2(0., 1.), 3.4, Color32::from_black_alpha(110));
                p.circle_filled(c_pt, 3.1, Color32::from_rgb(142, 147, 156));
                p.circle_filled(c_pt - vec2(0.7, 0.7), 1.3, Color32::from_rgb(218, 222, 230));
            }
        }

        // Stacked obsidian-black extruded aluminum/ABS case body with crisp chamfered walls
        for j in (0..=14).rev() {
            let v = if j == 13 {
                44
            } else if j == 0 {
                34
            } else {
                14 + (14 - j) as u8
            };
            solid(
                cam.face(board, -0.021 * j as f32),
                6.5,
                Color32::from_rgb(v, v + 1, v + 3),
                Stroke::NONE,
            );
        }
        // Top satin-obsidian case bezel with crisp subtle anodized specular edge
        solid(
            cam.face(board, 0.),
            6.5,
            Color32::from_rgb(26, 28, 33),
            Stroke::new(1.1_f32, Color32::from_rgb(76, 82, 92)),
        );
        // Inner frosted switch plate well with signature icy-cyan backlight bleed
        let plate_rect = board.shrink(0.118);
        solid(
            cam.face(plate_rect, 0.01),
            4.5,
            Color32::from_rgb(12, 19, 24),
            Stroke::new(1.4_f32, Color32::from_rgba_unmultiplied(92, 220, 255, 130)),
        );
        let time = ui.input(|i| i.time) as f32;
        let rgb = self.active_tab == ActiveTab::Lighting
            || self.kb_view_mode == KeyboardViewMode::RgbPreview;
        let heat = !rgb && self.kb_view_mode == KeyboardViewMode::Heatmap;
        // Subtle front-lip cyan underglow reflection along the inside bezel (as in real photo!)
        if !heat {
            let plate_q = cam.face(plate_rect.shrink(0.015), 0.018);
            let lip_glow = if rgb {
                self.compute_key_glow(0, 0.5, 1.0, time, true, false, false)
            } else {
                Color32::from_rgba_unmultiplied(110, 228, 255, 145)
            };
            p.line_segment([plate_q[3], plate_q[2]], Stroke::new(2.2_f32, lip_glow));
            p.line_segment(
                [plate_q[3], plate_q[2]],
                Stroke::new(
                    5.5_f32,
                    Color32::from_rgba_unmultiplied(lip_glow.r(), lip_glow.g(), lip_glow.b(), 38),
                ),
            );
        }
        if rgb && self.general.light_mode() != 18 && ui.is_rect_visible(area) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(33));
        }
        for (i, (key, &(r, _q, face, depth))) in VIRGOPRO_KEYS.iter().zip(&key_faces).enumerate() {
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
            let base = cam.face(r.expand(0.012), 0.020);
            // Switch-plate ambient ice-cyan LED bleed around each black keycap skirt
            let under_glow = if glow.a() > 0 {
                glow
            } else if !heat && !self.calibration_active {
                Color32::from_rgba_unmultiplied(100, 226, 255, 76)
            } else {
                Color32::TRANSPARENT
            };
            if under_glow.a() > 0 {
                solid(
                    cam.face(r.expand(0.052), 0.036),
                    3.5,
                    under_glow,
                    Stroke::NONE,
                );
            }
            // Deep obsidian/graphite black keycaps matching the real Virgo Pro photo
            let modifier =
                key.width_u > 1. || key.is_modifier || matches!(idx, 0 | 14 | 29 | 44 | 59 | 70);
            let mut color = if modifier {
                Color32::from_rgb(29, 32, 37)
            } else {
                Color32::from_rgb(38, 41, 48)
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
                color = color.lerp_to_gamma(glow.to_opaque(), if glow.a() > 0 { 0.34 } else { 0. });
            } else if sel {
                color = ACCENT;
            }
            if hot {
                color = color.lerp_to_gamma(Color32::WHITE, 0.16);
            }
            let ink = if sel && !rgb && !heat && !self.calibration_active {
                BG_DEEP
            } else if !sel && !heat && !self.calibration_active {
                Color32::from_rgb(220, 238, 248)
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
                color.lerp_to_gamma(Color32::from_rgb(148, 170, 186), 0.24)
            };
            let dark = |v| color.lerp_to_gamma(Color32::BLACK, v);
            let top_cap = cam.face(
                r.shrink(0.036),
                0.245 - 0.136 * (depth / max_travel).clamp(0., 1.),
            );
            // True 3D sculpted keycap walls rendered via explicit triangle pairs (zero artifacts!)
            solid(base, 2.5, dark(0.76), Stroke::NONE);
            tri_quad([base[0], base[1], top_cap[1], top_cap[0]], dark(0.42));
            tri_quad([base[0], base[3], top_cap[3], top_cap[0]], dark(0.36));
            tri_quad([base[1], base[2], top_cap[2], top_cap[1]], dark(0.56));
            tri_quad([top_cap[3], top_cap[2], base[2], base[3]], dark(0.62));
            // Subtle cyan/RGB light catch along the very bottom front skirt of the keycap
            if !sel && !heat && !self.calibration_active {
                let rim_col = if rgb && glow.a() > 0 {
                    Color32::from_rgba_unmultiplied(glow.r(), glow.g(), glow.b(), 130)
                } else {
                    Color32::from_rgba_unmultiplied(116, 232, 255, 108)
                };
                p.line_segment([base[3], base[2]], Stroke::new(1.0_f32, rim_col));
            }
            // Keycap crown & subtly recessed cylindrical top dish
            solid(
                top_cap,
                3.0,
                dark(0.14),
                Stroke::new(if sel { 1.5 } else { 0.65_f32 }, edge),
            );
            solid(face, 2.4, color, Stroke::NONE);
            // Crisp top specular ridge catching studio overhead light
            p.line_segment(
                [face[0] + vec2(2.5, 0.5), face[1] - vec2(2.5, -0.5)],
                Stroke::new(
                    0.95_f32,
                    Color32::from_white_alpha(if sel { 95 } else { 58 }),
                ),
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
