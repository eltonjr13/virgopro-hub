use std::collections::HashMap;

use eframe::egui::{self, Color32, CornerRadius, Margin, Rect, RichText, Sense, Stroke, Vec2};

use crate::layout::VIRGOPRO_KEYS;
use crate::protocol::{parse_advanced_keys, AdvancedKeyEntry, KeyTravelConfig};

use super::{ActiveTab, VirgoProApp};

impl VirgoProApp {
    pub(in crate::app) fn render_keyboard_canvas(&mut self, ui: &mut egui::Ui) {
        let adv_entries = parse_advanced_keys(&self.keymap, &self.advanced_keys);
        let mut adv_badges: HashMap<u8, (&'static str, Color32)> = HashMap::new();
        for entry in &adv_entries {
            let (label, color) = match entry {
                AdvancedKeyEntry::Socd(_) => ("SOCD", Color32::from_rgb(250, 204, 21)),
                AdvancedKeyEntry::RapidShift(_) => ("RS", Color32::from_rgb(251, 146, 60)),
                AdvancedKeyEntry::Dks(_) => ("DKS", Color32::from_rgb(56, 217, 245)),
                AdvancedKeyEntry::ModTap(_) => ("MT", Color32::from_rgb(52, 211, 153)),
                AdvancedKeyEntry::Toggle(_) => ("TGL", Color32::from_rgb(244, 114, 182)),
            };
            for k in entry.key_indices() {
                adv_badges.insert(k, (label, color));
            }
        }

        egui::Frame::new()
            .fill(Color32::from_rgb(14, 18, 27))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 70)))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if self.calibration_active {
                        ui.label(
                            RichText::new(format!(
                                "🧲 MODO CALIBRAÇÃO ATIVO  •  {}/{} teclas confirmadas pelo sensor Hall",
                                self.calibrated_keys.len(),
                                VIRGOPRO_KEYS.len()
                            ))
                            .strong()
                            .color(Color32::from_rgb(74, 222, 128)),
                        );
                    } else {
                        ui.label(
                            RichText::new(format!(
                                "Pichau Virgo Pro 65%  •  {} tecla(s) selecionada(s)",
                                self.selected_keys.len()
                            ))
                            .strong()
                            .color(Color32::from_rgb(200, 212, 232)),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Limpar").clicked() {
                            self.selected_keys.clear();
                        }
                        if ui.small_button("Setas").clicked() {
                            self.selected_keys = [58, 72, 73, 74].into_iter().collect();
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
                    });
                });
                ui.add_space(8.0);

                let avail_w = ui.available_width().clamp(620.0, 1120.0);
                let gap = 4.0f32;
                let unit_w = (avail_w - gap * 15.0) / 16.0;
                let key_h = (unit_w * 0.92).clamp(38.0, 56.0);
                let total_h = key_h * 5.0 + gap * 4.0;

                let (rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, total_h), Sense::hover());
                let painter = ui.painter_at(rect);

                let ctrl_held = ui.input(|i| i.modifiers.ctrl || i.modifiers.shift);
                let max_travel = self.device_info.max_travel_mm().max(3.5);
                let step = self.device_info.key_step_mm;
                let show_custom_rgb = self.active_tab == ActiveTab::Lighting;

                let mut row_x = [0.0f32; 5];
                let mut clicked_key: Option<u8> = None;

                for key in VIRGOPRO_KEYS {
                    let r = key.row as usize;
                    let w = key.width_u * unit_w + (key.width_u - 1.0).max(0.0) * gap;
                    let x = rect.min.x + row_x[r];
                    let y = rect.min.y + (r as f32) * (key_h + gap);
                    row_x[r] += w + gap;

                    let key_rect = Rect::from_min_size(egui::pos2(x, y), Vec2::new(w, key_h));
                    let resp =
                        ui.interact(key_rect, ui.id().with(("vkey", key.index)), Sense::click());
                    if resp.clicked() {
                        clicked_key = Some(key.index);
                    }

                    let is_selected = self.selected_keys.contains(&key.index);
                    let is_calibrated = self.calibrated_keys.contains(&key.index);
                    let off = (key.index as usize) * 10;
                    let travel_cfg = if off + 10 <= self.key_travels.len() {
                        Some(KeyTravelConfig::decode(&self.key_travels[off..off + 10]))
                    } else {
                        None
                    };

                    let mut bg = Color32::from_rgb(27, 33, 48);
                    if self.calibration_active {
                        if is_calibrated {
                            bg = Color32::from_rgb(18, 72, 46);
                        } else if self.live_adc.contains_key(&key.index) {
                            bg = Color32::from_rgb(48, 56, 26);
                        }
                    } else if show_custom_rgb
                        && ((key.index as usize) * 3 + 2) < self.custom_rgb.len()
                    {
                        let base = (key.index as usize) * 3;
                        let cr = self.custom_rgb[base];
                        let cg = self.custom_rgb[base + 1];
                        let cb = self.custom_rgb[base + 2];
                        if cr > 0 || cg > 0 || cb > 0 {
                            bg = Color32::from_rgb(
                                (cr as u16 / 2 + 24).min(255) as u8,
                                (cg as u16 / 2 + 24).min(255) as u8,
                                (cb as u16 / 2 + 24).min(255) as u8,
                            );
                        }
                    } else if resp.hovered() {
                        bg = Color32::from_rgb(38, 48, 68);
                    }

                    let border = if self.calibration_active && is_calibrated {
                        Stroke::new(2.0_f32, Color32::from_rgb(34, 197, 94))
                    } else if is_selected {
                        Stroke::new(2.0_f32, Color32::from_rgb(56, 217, 245))
                    } else if travel_cfg.map(|c| c.rapid_trigger_en).unwrap_or(false) {
                        Stroke::new(1.2_f32, Color32::from_rgb(168, 85, 247))
                    } else {
                        Stroke::new(1.0_f32, Color32::from_rgb(54, 65, 90))
                    };

                    painter.rect(
                        key_rect,
                        CornerRadius::same(6),
                        bg,
                        border,
                        egui::StrokeKind::Inside,
                    );

                    // Live Hall depth bar overlay
                    if let Some(&depth) = self.live_depths.get(&key.index) {
                        if depth > 0.02 {
                            let frac = (depth / max_travel).clamp(0.0, 1.0);
                            let fill_h = key_rect.height() * frac;
                            let fill_rect = Rect::from_min_max(
                                egui::pos2(key_rect.min.x + 2.0, key_rect.max.y - fill_h),
                                egui::pos2(key_rect.max.x - 2.0, key_rect.max.y - 2.0),
                            );
                            painter.rect_filled(
                                fill_rect,
                                CornerRadius::same(4),
                                Color32::from_rgba_unmultiplied(56, 217, 245, 110),
                            );
                        }
                    }

                    painter.text(
                        egui::pos2(key_rect.center().x, key_rect.min.y + 13.0),
                        egui::Align2::CENTER_CENTER,
                        key.label,
                        egui::FontId::proportional(11.5),
                        Color32::from_rgb(235, 242, 255),
                    );

                    if self.calibration_active {
                        let (txt, col) = if is_calibrated {
                            ("✓ OK".to_string(), Color32::from_rgb(74, 222, 128))
                        } else if let Some(adc) = self.live_adc.get(&key.index) {
                            (format!("{}", adc), Color32::from_rgb(250, 204, 21))
                        } else {
                            ("...".to_string(), Color32::from_rgb(110, 122, 146))
                        };
                        painter.text(
                            egui::pos2(key_rect.center().x, key_rect.max.y - 9.0),
                            egui::Align2::CENTER_CENTER,
                            txt,
                            egui::FontId::proportional(9.0),
                            col,
                        );
                    } else if let Some((badge, col)) = adv_badges.get(&key.index) {
                        painter.text(
                            egui::pos2(key_rect.center().x, key_rect.max.y - 9.0),
                            egui::Align2::CENTER_CENTER,
                            *badge,
                            egui::FontId::proportional(9.0),
                            *col,
                        );
                    } else if let Some(cfg) = travel_cfg {
                        let mm = (cfg.press_marker as f32) * step;
                        let txt = if cfg.rapid_trigger_en {
                            format!("{:.2} RT", mm)
                        } else {
                            format!("{:.2}", mm)
                        };
                        let col = if cfg.rapid_trigger_en {
                            Color32::from_rgb(192, 132, 252)
                        } else {
                            Color32::from_rgb(130, 148, 178)
                        };
                        painter.text(
                            egui::pos2(key_rect.center().x, key_rect.max.y - 9.0),
                            egui::Align2::CENTER_CENTER,
                            txt,
                            egui::FontId::proportional(9.0),
                            col,
                        );
                    }
                }

                if let Some(idx) = clicked_key {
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
            });
    }
}
