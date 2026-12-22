use eframe::egui::{self, Color32, CornerRadius, RichText, Sense, Stroke, Vec2};

use crate::app::theme::{
    card_frame, pill_badge, primary_button, section_header, ACCENT_CYAN, ACCENT_ROSE,
    BORDER_ACTIVE, TEXT_MUTED, TEXT_SECONDARY,
};
use crate::app::worker::WorkerCmd;
use crate::app::VirgoProApp;
use crate::protocol::LIGHT_MODES;

const QUICK_SWATCHES: [([u8; 3], &str); 8] = [
    ([34, 211, 238], "Ciano"),
    ([168, 85, 247], "Violeta"),
    ([238, 0, 255], "Magenta"),
    ([16, 185, 129], "Esmeralda"),
    ([245, 158, 11], "Âmbar"),
    ([244, 63, 94], "Rubi"),
    ([255, 255, 255], "Branco"),
    ([0, 0, 0], "Apagar"),
];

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
            card_frame().show(&mut cols[0], |ui| {
                ui.horizontal(|ui| {
                    section_header(
                        ui,
                        "Efeitos de Iluminação",
                        "O brilho RGB sob as teclas acima acompanha o efeito selecionado",
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                        pill_badge(ui, cur_mode.name, ACCENT_ROSE);
                    });
                });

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
            card_frame().show(&mut cols[1], |ui| {
                section_header(
                    ui,
                    "Ajustes & Pintura por Tecla",
                    "Configure brilho, velocidade, cor fixa ou pinte teclas individuais",
                );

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
                            ui.label(RichText::new("Direção:").color(TEXT_SECONDARY));
                            if ui.radio_value(&mut dir, 0, "← Normal").changed() {
                                self.general.set_direction(dir);
                                changed = true;
                            }
                            if ui.radio_value(&mut dir, 1, "→ Reverso").changed() {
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
                                for (rgb, tip) in QUICK_SWATCHES {
                                    if color_swatch(ui, rgb, tip).clicked() {
                                        self.rgb_picker = rgb;
                                        self.general.set_rgb(rgb);
                                        changed = true;
                                    }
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
                    ui.label(
                        RichText::new("🎨 Pintura RGB por Tecla (Modo Custom #17)")
                            .strong()
                            .color(ACCENT_CYAN),
                    );
                    ui.label(
                        RichText::new("Selecione teclas no teclado (clique ou arraste) e aplique a cor escolhida.")
                            .size(11.5)
                            .color(TEXT_MUTED),
                    );
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.color_edit_button_srgb(&mut self.per_key_picker);
                        for (rgb, tip) in QUICK_SWATCHES {
                            if color_swatch(ui, rgb, tip).clicked() {
                                self.per_key_picker = rgb;
                            }
                        }
                    });
                    ui.add_space(6.0);
                    if primary_button(
                        ui,
                        !self.selected_keys.is_empty(),
                        &format!(
                            "🎨 Pintar {} Tecla(s) Selecionada(s)",
                            self.selected_keys.len()
                        ),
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
    }
}

fn color_swatch(ui: &mut egui::Ui, rgb: [u8; 3], tooltip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(20.0, 20.0), Sense::click());
    let c = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
    let stroke = if resp.hovered() {
        Stroke::new(1.6_f32, Color32::WHITE)
    } else {
        Stroke::new(1.0_f32, BORDER_ACTIVE)
    };
    ui.painter()
        .rect(rect, CornerRadius::same(5), c, stroke, egui::StrokeKind::Inside);
    resp.on_hover_text(tooltip)
}
