use std::collections::HashMap;

use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, RichText, Sense, Stroke, Vec2};

use crate::app::theme::{
    hsv_to_color32, ACCENT_AMBER, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_ROSE, ACCENT_VIOLET_SOFT,
    BG_CHASSIS_INNER, BG_CHASSIS_OUTER, BG_SURFACE, BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY,
    TEXT_SECONDARY,
};
use crate::layout::VIRGOPRO_KEYS;
use crate::protocol::{parse_advanced_keys, AdvancedKeyEntry, KeyTravelConfig};

use super::{ActiveTab, KeyboardViewMode, VirgoProApp};

impl VirgoProApp {
    pub(in crate::app) fn render_keyboard_canvas(&mut self, ui: &mut egui::Ui) {
        let adv_entries = parse_advanced_keys(&self.keymap, &self.advanced_keys);
        let mut adv_badges: HashMap<u8, (&'static str, Color32)> = HashMap::new();
        for entry in &adv_entries {
            let (label, color) = match entry {
                AdvancedKeyEntry::Socd(_) => ("SOCD", ACCENT_AMBER),
                AdvancedKeyEntry::RapidShift(_) => ("RS", Color32::from_rgb(251, 146, 60)),
                AdvancedKeyEntry::Dks(_) => ("DKS", ACCENT_CYAN),
                AdvancedKeyEntry::ModTap(_) => ("MT", ACCENT_EMERALD),
                AdvancedKeyEntry::Toggle(_) => ("TGL", ACCENT_ROSE),
            };
            for k in entry.key_indices() {
                adv_badges.insert(k, (label, color));
            }
        }

        // Toolbar above the aluminum chassis
        egui::Frame::new()
            .fill(BG_SURFACE)
            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(16))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if self.calibration_active {
                        ui.label(
                            RichText::new(format!(
                                "🧲 CALIBRAÇÃO GUIADA  •  {}/{} teclas confirmadas",
                                self.calibrated_keys.len(),
                                VIRGOPRO_KEYS.len()
                            ))
                            .strong()
                            .color(ACCENT_EMERALD),
                        );
                    } else {
                        ui.label(
                            RichText::new("PICHAU VIRGO PRO 65%")
                                .strong()
                                .size(13.0)
                                .color(TEXT_PRIMARY),
                        );
                        ui.label(
                            RichText::new(format!(
                                "• {} selecionada(s)  (clique ou arraste para selecionar)",
                                self.selected_keys.len()
                            ))
                            .size(12.0)
                            .color(TEXT_MUTED),
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // Quick selection pills
                        if ui.small_button("Limpar").clicked() {
                            self.selected_keys.clear();
                        }
                        if ui.small_button("Setas").clicked() {
                            self.selected_keys = [58, 72, 73, 74].into_iter().collect();
                            self.sync_editor_from_selection();
                        }
                        if ui.small_button("Modificadores").clicked() {
                            self.selected_keys =
                                [0, 15, 30, 45, 57, 60, 61, 62, 69, 70, 71].into_iter().collect();
                            self.sync_editor_from_selection();
                        }
                        if ui.small_button("WASD").clicked() {
                            self.selected_keys = [17, 31, 32, 33].into_iter().collect();
                            self.sync_editor_from_selection();
                        }
                        if ui.small_button("Todas").clicked() {
                            self.selected_keys = VIRGOPRO_KEYS.iter().map(|k| k.index).collect();
                            self.sync_editor_from_selection();
                        }

                        ui.separator();

                        // Visual overlay mode switcher
                        for (mode, lbl) in [
                            (KeyboardViewMode::RgbPreview, "🌈 RGB"),
                            (KeyboardViewMode::Heatmap, "🔥 Heatmap"),
                            (KeyboardViewMode::Actuation, "⚡ Atuação"),
                        ] {
                            let active = self.kb_view_mode == mode;
                            if ui
                                .add(egui::Button::new(RichText::new(lbl).size(11.5)).selected(active).small())
                                .clicked()
                            {
                                self.kb_view_mode = mode;
                            }
                        }
                    });
                });

                ui.add_space(10.0);

                // Keyboard geometry calculation
                let avail_w = ui.available_width().clamp(640.0, 1140.0);
                let bezel_pad_x = 18.0f32;
                let bezel_pad_top = 18.0f32;
                let bezel_pad_bot = 26.0f32;
                let inner_w = avail_w - bezel_pad_x * 2.0;
                let gap = 4.5f32;
                let unit_w = (inner_w - gap * 15.0) / 16.0;
                let key_h = (unit_w * 0.94).clamp(40.0, 58.0);
                let keys_h = key_h * 5.0 + gap * 4.0;
                let total_h = keys_h + bezel_pad_top + bezel_pad_bot;

                let (chassis_rect, canvas_resp) =
                    ui.allocate_exact_size(Vec2::new(avail_w, total_h), Sense::click_and_drag());
                let painter = ui.painter_at(chassis_rect);

                // 1. Subtle outer drop shadow & chamfered aluminum chassis
                painter.rect_filled(
                    chassis_rect.translate(Vec2::new(0.0, 3.0)),
                    CornerRadius::same(16),
                    Color32::from_rgba_unmultiplied(0, 0, 0, 130),
                );
                painter.rect(
                    chassis_rect,
                    CornerRadius::same(15),
                    BG_CHASSIS_OUTER,
                    Stroke::new(1.5_f32, Color32::from_rgb(48, 58, 82)),
                    egui::StrokeKind::Inside,
                );
                // Top metallic specular rim highlight
                painter.line_segment(
                    [
                        Pos2::new(chassis_rect.min.x + 16.0, chassis_rect.min.y + 1.5),
                        Pos2::new(chassis_rect.max.x - 16.0, chassis_rect.min.y + 1.5),
                    ],
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 45)),
                );

                // Recessed switch plate
                let plate_rect = Rect::from_min_max(
                    Pos2::new(chassis_rect.min.x + bezel_pad_x - 6.0, chassis_rect.min.y + bezel_pad_top - 6.0),
                    Pos2::new(chassis_rect.max.x - bezel_pad_x + 6.0, chassis_rect.min.y + bezel_pad_top + keys_h + 6.0),
                );
                painter.rect(
                    plate_rect,
                    CornerRadius::same(10),
                    BG_CHASSIS_INNER,
                    Stroke::new(1.0_f32, Color32::from_rgb(16, 20, 30)),
                    egui::StrokeKind::Inside,
                );

                // Bottom bezel etched branding & status LED
                let brand_y = chassis_rect.max.y - 11.0;
                painter.text(
                    Pos2::new(chassis_rect.center().x, brand_y),
                    egui::Align2::CENTER_CENTER,
                    "VIRGO PRO  ·  HALL EFFECT MAGNETIC",
                    egui::FontId::monospace(9.5),
                    Color32::from_rgb(82, 96, 126),
                );
                let led_col = if self.connected { ACCENT_CYAN } else { ACCENT_AMBER };
                painter.circle_filled(
                    Pos2::new(chassis_rect.min.x + 26.0, brand_y),
                    3.2,
                    led_col,
                );
                painter.circle_filled(
                    Pos2::new(chassis_rect.min.x + 26.0, brand_y),
                    7.0,
                    Color32::from_rgba_unmultiplied(led_col.r(), led_col.g(), led_col.b(), 45),
                );

                // Compute key rects first (for both click & drag box-select)
                let origin_x = chassis_rect.min.x + bezel_pad_x;
                let origin_y = chassis_rect.min.y + bezel_pad_top;
                let mut row_x = [0.0f32; 5];
                let mut key_rects: Vec<(u8, Rect)> = Vec::with_capacity(VIRGOPRO_KEYS.len());
                for key in VIRGOPRO_KEYS {
                    let r = key.row as usize;
                    let w = key.width_u * unit_w + (key.width_u - 1.0).max(0.0) * gap;
                    let x = origin_x + row_x[r];
                    let y = origin_y + (r as f32) * (key_h + gap);
                    row_x[r] += w + gap;
                    key_rects.push((key.index, Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, key_h))));
                }

                // Handle click & drag marquee selection
                let ctrl_held = ui.input(|i| i.modifiers.ctrl || i.modifiers.shift);
                if canvas_resp.drag_started() {
                    if let Some(pos) = canvas_resp.interact_pointer_pos() {
                        self.drag_select_start = Some(pos);
                        self.drag_select_current = Some(pos);
                    }
                }
                if canvas_resp.dragged() {
                    if let Some(pos) = canvas_resp.interact_pointer_pos() {
                        self.drag_select_current = Some(pos);
                    }
                }
                if canvas_resp.drag_stopped() {
                    if let (Some(a), Some(b)) = (self.drag_select_start, self.drag_select_current) {
                        let sel_box = Rect::from_two_pos(a, b);
                        if sel_box.width() > 6.0 || sel_box.height() > 6.0 {
                            if !ctrl_held {
                                self.selected_keys.clear();
                            }
                            for &(idx, krect) in &key_rects {
                                if sel_box.intersects(krect) {
                                    self.selected_keys.insert(idx);
                                }
                            }
                            self.sync_editor_from_selection();
                        }
                    }
                    self.drag_select_start = None;
                    self.drag_select_current = None;
                }
                if canvas_resp.clicked() {
                    if let Some(pos) = canvas_resp.interact_pointer_pos() {
                        if let Some(&(idx, _)) = key_rects.iter().find(|(_, r)| r.contains(pos)) {
                            if ctrl_held {
                                if !self.selected_keys.remove(&idx) {
                                    self.selected_keys.insert(idx);
                                }
                            } else {
                                self.selected_keys.clear();
                                self.selected_keys.insert(idx);
                            }
                            self.sync_editor_from_selection();
                        }
                    }
                }

                let pointer_pos = ui.input(|i| i.pointer.hover_pos());
                let time_s = ui.input(|i| i.time) as f32;
                let max_travel = self.device_info.max_travel_mm().max(3.5);
                let step = self.device_info.key_step_mm;
                let show_rgb_mode = self.active_tab == ActiveTab::Lighting
                    || self.kb_view_mode == KeyboardViewMode::RgbPreview;
                let show_heatmap = self.kb_view_mode == KeyboardViewMode::Heatmap;

                if show_rgb_mode && self.general.light_mode() != 18 {
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
                }

                // 2. Render all 68 sculpted 3D keycaps
                for (i, key) in VIRGOPRO_KEYS.iter().enumerate() {
                    let key_rect = key_rects[i].1;
                    let is_hovered = pointer_pos.map(|p| key_rect.contains(p)).unwrap_or(false);
                    let is_selected = self.selected_keys.contains(&key.index);
                    let is_calibrated = self.calibrated_keys.contains(&key.index);

                    let off = (key.index as usize) * 10;
                    let travel_cfg = if off + 10 <= self.key_travels.len() {
                        Some(KeyTravelConfig::decode(&self.key_travels[off..off + 10]))
                    } else {
                        None
                    };

                    let live_depth = self.live_depths.get(&key.index).copied().unwrap_or(0.0);
                    let depth_frac = (live_depth / max_travel).clamp(0.0, 1.0);

                    // Compute per-key RGB underglow color
                    let glow_col = self.compute_key_glow(
                        key.index,
                        (key_rect.center().x - origin_x) / inner_w.max(1.0),
                        key.row as f32 / 4.0,
                        time_s,
                        show_rgb_mode,
                        is_selected,
                        travel_cfg.map(|c| c.rapid_trigger_en).unwrap_or(false),
                    );

                    // Underglow bleed under keycap onto recessed switch plate
                    if glow_col.a() > 0 {
                        painter.rect_filled(
                            key_rect.expand(1.5),
                            CornerRadius::same(7),
                            glow_col,
                        );
                    }

                    // Keycap 3D skirt (darker sides + bottom wall)
                    let is_mod_cap = key.width_u > 1.0 || key.is_modifier || key.index == 0 || key.index == 14 || key.index == 29 || key.index == 44 || key.index == 59 || key.index == 70;
                    let mut skirt_col = if is_mod_cap {
                        Color32::from_rgb(18, 22, 34)
                    } else {
                        Color32::from_rgb(24, 30, 46)
                    };
                    let mut top_col = if is_mod_cap {
                        Color32::from_rgb(28, 34, 52)
                    } else {
                        Color32::from_rgb(38, 46, 68)
                    };

                    // Mode tinting
                    if self.calibration_active {
                        if is_calibrated {
                            skirt_col = Color32::from_rgb(12, 60, 38);
                            top_col = Color32::from_rgb(20, 94, 58);
                        } else if self.live_adc.contains_key(&key.index) {
                            skirt_col = Color32::from_rgb(66, 52, 16);
                            top_col = Color32::from_rgb(96, 76, 22);
                        }
                    } else if show_heatmap {
                        if let Some(cfg) = travel_cfg {
                            let mm = cfg.press_marker as f32 * step;
                            let heat = 1.0 - ((mm - 0.5) / (max_travel - 0.5).max(0.5)).clamp(0.0, 1.0);
                            // Hotter (hair-trigger) -> Cyan/Violet, Deeper -> Calm slate
                            top_col = Color32::from_rgb(
                                (30.0 + heat * 90.0) as u8,
                                (42.0 + (1.0 - heat) * 40.0 + heat * 30.0) as u8,
                                (65.0 + heat * 140.0) as u8,
                            );
                        }
                    } else if show_rgb_mode && self.general.light_mode() == 17 {
                        let base = (key.index as usize) * 3;
                        if base + 2 < self.custom_rgb.len() {
                            let (cr, cg, cb) = (
                                self.custom_rgb[base],
                                self.custom_rgb[base + 1],
                                self.custom_rgb[base + 2],
                            );
                            if cr > 0 || cg > 0 || cb > 0 {
                                top_col = Color32::from_rgb(
                                    ((cr as u16) * 2 / 5 + 26).min(255) as u8,
                                    ((cg as u16) * 2 / 5 + 26).min(255) as u8,
                                    ((cb as u16) * 2 / 5 + 26).min(255) as u8,
                                );
                            }
                        }
                    }

                    if is_hovered && !self.calibration_active {
                        top_col = Color32::from_rgb(
                            top_col.r().saturating_add(14),
                            top_col.g().saturating_add(16),
                            top_col.b().saturating_add(22),
                        );
                    }

                    // Keycap outer skirt border
                    let border = if self.calibration_active && is_calibrated {
                        Stroke::new(2.0_f32, ACCENT_EMERALD)
                    } else if is_selected {
                        Stroke::new(2.0_f32, ACCENT_CYAN)
                    } else if travel_cfg.map(|c| c.rapid_trigger_en).unwrap_or(false) {
                        Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(168, 85, 247, 190))
                    } else {
                        Stroke::new(1.0_f32, Color32::from_rgb(52, 64, 92))
                    };

                    painter.rect(
                        key_rect,
                        CornerRadius::same(6),
                        skirt_col,
                        border,
                        egui::StrokeKind::Inside,
                    );

                    // Sculpted top dish (physically shifts down when pressed in Live Test!)
                    let press_shift = depth_frac * 3.0;
                    let dish_rect = Rect::from_min_max(
                        Pos2::new(key_rect.min.x + 3.0, key_rect.min.y + 2.0 + press_shift),
                        Pos2::new(key_rect.max.x - 3.0, key_rect.max.y - 5.0 + press_shift * 0.4),
                    );
                    painter.rect_filled(dish_rect, CornerRadius::same(4), top_col);

                    // Subtle top bevel catchlight
                    painter.line_segment(
                        [
                            Pos2::new(dish_rect.min.x + 3.0, dish_rect.min.y + 0.8),
                            Pos2::new(dish_rect.max.x - 3.0, dish_rect.min.y + 0.8),
                        ],
                        Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 34)),
                    );

                    // Live Hall depth liquid fill rising inside the keycap dish
                    if live_depth > 0.02 {
                        let fill_h = dish_rect.height() * depth_frac;
                        let fill_rect = Rect::from_min_max(
                            Pos2::new(dish_rect.min.x, dish_rect.max.y - fill_h),
                            dish_rect.max,
                        );
                        painter.rect_filled(
                            fill_rect,
                            CornerRadius::same(4),
                            Color32::from_rgba_unmultiplied(34, 211, 238, 120),
                        );
                    }

                    // Primary PBT double-shot legend (top-left for crisp modern look)
                    painter.text(
                        Pos2::new(dish_rect.min.x + 5.0, dish_rect.min.y + 8.0),
                        egui::Align2::LEFT_CENTER,
                        key.label,
                        egui::FontId::proportional(if key.label.len() > 3 { 10.0 } else { 11.5 }),
                        TEXT_PRIMARY,
                    );

                    // Bottom-right indicator (calibration / advanced badge / actuation mm + RT dot)
                    if self.calibration_active {
                        let (txt, col) = if is_calibrated {
                            ("✓ OK".to_string(), ACCENT_EMERALD)
                        } else if let Some(adc) = self.live_adc.get(&key.index) {
                            (format!("{}", adc), ACCENT_AMBER)
                        } else {
                            ("·".to_string(), TEXT_MUTED)
                        };
                        painter.text(
                            Pos2::new(dish_rect.max.x - 4.0, dish_rect.max.y - 6.0),
                            egui::Align2::RIGHT_CENTER,
                            txt,
                            egui::FontId::monospace(8.5),
                            col,
                        );
                    } else if let Some((badge, col)) = adv_badges.get(&key.index) {
                        painter.text(
                            Pos2::new(dish_rect.max.x - 4.0, dish_rect.max.y - 6.0),
                            egui::Align2::RIGHT_CENTER,
                            *badge,
                            egui::FontId::monospace(8.5),
                            *col,
                        );
                    } else if let Some(cfg) = travel_cfg {
                        let mm = (cfg.press_marker as f32) * step;
                        let (txt, col) = if cfg.rapid_trigger_en {
                            (format!("{:.1} RT", mm), ACCENT_VIOLET_SOFT)
                        } else {
                            (format!("{:.1}", mm), TEXT_SECONDARY)
                        };
                        painter.text(
                            Pos2::new(dish_rect.max.x - 4.0, dish_rect.max.y - 6.0),
                            egui::Align2::RIGHT_CENTER,
                            txt,
                            egui::FontId::monospace(8.5),
                            col,
                        );
                    }
                }

                // 3. Draw active drag marquee box on top
                if let (Some(a), Some(b)) = (self.drag_select_start, self.drag_select_current) {
                    let sel_box = Rect::from_two_pos(a, b);
                    if sel_box.width() > 4.0 || sel_box.height() > 4.0 {
                        painter.rect(
                            sel_box,
                            CornerRadius::same(4),
                            Color32::from_rgba_unmultiplied(34, 211, 238, 36),
                            Stroke::new(1.5_f32, ACCENT_CYAN),
                            egui::StrokeKind::Inside,
                        );
                    }
                }
            });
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
        if is_selected {
            return Color32::from_rgba_unmultiplied(34, 211, 238, 85);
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

        let brightness = (self.general.brightness() as f32 / self.device_info.light_rank_max.max(4) as f32)
            .clamp(0.2, 1.0);
        let speed = 0.25 + (self.general.speed_ui() as f32) * 0.22;
        let dir = if self.general.direction() == 0 { 1.0 } else { -1.0 };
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
                3 => ((norm_x - 0.5).atan2(norm_y - 0.5) / std::f32::consts::TAU) + time_s * speed * 0.3 * dir,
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
