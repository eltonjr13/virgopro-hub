use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke};

use crate::app::worker::WorkerCmd;
use crate::app::VirgoProApp;
use crate::protocol::LIGHT_MODES;

impl VirgoProApp {
    pub(in crate::app) fn render_lighting_tab(&mut self, ui: &mut egui::Ui) {
        let cur_mode_id = self.general.light_mode();
        let cur_mode = LIGHT_MODES
            .iter()
            .find(|m| m.id == cur_mode_id)
            .copied()
            .unwrap_or(LIGHT_MODES[0]);

        ui.columns(2, |cols| {
            // Left: Lighting modes grid
            egui::Frame::new()
                .fill(Color32::from_rgb(18, 22, 34))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 70)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .show(&mut cols[0], |ui| {
                    ui.heading("Efeitos de Iluminação");
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        for m in LIGHT_MODES {
                            let selected = m.id == cur_mode_id;
                            if ui
                                .add_enabled(
                                    self.connected,
                                    egui::Button::new(m.name).selected(selected),
                                )
                                .clicked()
                            {
                                self.general.set_light_mode(m.id);
                                let _ = self
                                    .cmd_tx
                                    .send(WorkerCmd::WriteGeneral(self.general.clone()));
                            }
                        }
                    });
                });

            // Right: Brightness / Speed / Color / Per-key RGB
            egui::Frame::new()
                .fill(Color32::from_rgb(18, 22, 34))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 70)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .show(&mut cols[1], |ui| {
                    ui.heading("Ajustes do Efeito");
                    ui.add_space(6.0);

                    let mut changed = false;
                    ui.add_enabled_ui(self.connected, |ui| {
                        if cur_mode.has_brightness {
                            let mut br = self.general.brightness();
                            let max_br = self.device_info.light_rank_max.max(4);
                            if ui
                                .add(egui::Slider::new(&mut br, 0..=max_br).text("Brilho"))
                                .changed()
                            {
                                self.general.set_brightness(br);
                                changed = true;
                            }
                        }

                        if cur_mode.has_speed {
                            let mut sp = self.general.speed_ui();
                            if ui
                                .add(egui::Slider::new(&mut sp, 0..=4).text("Velocidade"))
                                .changed()
                            {
                                self.general.set_speed_ui(sp);
                                changed = true;
                            }
                        }

                        if cur_mode.has_direction {
                            let mut dir = self.general.direction();
                            ui.horizontal(|ui| {
                                ui.label("Direção:");
                                if ui.radio_value(&mut dir, 0, "← Esquerda / Normal").changed() {
                                    self.general.set_direction(dir);
                                    changed = true;
                                }
                                if ui.radio_value(&mut dir, 1, "→ Direita / Reverso").changed() {
                                    self.general.set_direction(dir);
                                    changed = true;
                                }
                            });
                        }

                        if cur_mode.has_rgb {
                            let mut rainbow = self.general.rainbow();
                            if ui
                                .checkbox(&mut rainbow, "Modo Arco-Íris (RGB dinâmico)")
                                .changed()
                            {
                                self.general.set_rainbow(rainbow);
                                changed = true;
                            }

                            ui.add_enabled_ui(!rainbow, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label("Cor fixa:");
                                    if ui.color_edit_button_srgb(&mut self.rgb_picker).changed() {
                                        self.general.set_rgb(self.rgb_picker);
                                        changed = true;
                                    }
                                });
                            });
                        }

                        if changed {
                            let _ = self
                                .cmd_tx
                                .send(WorkerCmd::WriteGeneral(self.general.clone()));
                        }

                        ui.separator();
                        ui.label(RichText::new("Pintura RGB por Tecla (Modo Custom #17)").strong());
                        ui.horizontal(|ui| {
                            ui.label("Cor das teclas selecionadas:");
                            ui.color_edit_button_srgb(&mut self.per_key_picker);
                            if ui
                                .add_enabled(
                                    !self.selected_keys.is_empty(),
                                    egui::Button::new("🎨 Pintar Selecionadas"),
                                )
                                .clicked()
                            {
                                if self.general.light_mode() != 17 {
                                    self.general.set_light_mode(17);
                                    let _ = self
                                        .cmd_tx
                                        .send(WorkerCmd::WriteGeneral(self.general.clone()));
                                }
                                for &idx in &self.selected_keys {
                                    let base = (idx as usize) * 3;
                                    if base + 2 < self.custom_rgb.len() {
                                        self.custom_rgb[base] = self.per_key_picker[0];
                                        self.custom_rgb[base + 1] = self.per_key_picker[1];
                                        self.custom_rgb[base + 2] = self.per_key_picker[2];
                                    }
                                }
                                let _ = self
                                    .cmd_tx
                                    .send(WorkerCmd::WriteCustomRgb(self.custom_rgb.clone()));
                            }
                        });
                    });
                });
        });
    }
}
