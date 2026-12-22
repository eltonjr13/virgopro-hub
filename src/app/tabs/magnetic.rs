use eframe::egui::{self, RichText};

use crate::app::switch_viz::{render_magnetic_switch_visualizer, SwitchVizParams};
use crate::app::theme::{
    card_frame, pill_badge, primary_button, section_header, ACCENT_AMBER, ACCENT_CYAN,
    ACCENT_EMERALD, ACCENT_VIOLET_SOFT, TEXT_MUTED, TEXT_SECONDARY,
};
use crate::app::worker::WorkerCmd;
use crate::app::VirgoProApp;
use crate::layout::{key_label, VIRGOPRO_KEYS};
use crate::protocol::KeyTravelConfig;

impl VirgoProApp {
    pub(in crate::app) fn render_magnetic_tab(&mut self, ui: &mut egui::Ui) {
        let pr_min = self.device_info.pr_min_mm().max(0.05);
        let pr_max = self.device_info.pr_max_mm().max(pr_min + 0.1);
        let fast_min = self.device_info.fast_pr_min_mm().max(0.01);
        let fast_max = self.device_info.fast_pr_max_mm().max(fast_min + 0.1);
        let dz_max = self.device_info.deadzone_max_mm().max(0.5);
        let max_mm = self.device_info.max_travel_mm().max(3.5);
        let step = self.device_info.key_step_mm as f64;
        let dec = self.device_info.decimals();

        let focus_key = self.selected_keys.iter().min().copied().unwrap_or(17);
        let focus_label = key_label(focus_key);

        ui.columns(2, |cols| {
            // Left card: Actuation & Rapid Trigger Controls
            card_frame().show(&mut cols[0], |ui| {
                ui.horizontal(|ui| {
                    section_header(
                        ui,
                        "Atuação & Rapid Trigger",
                        "Ajuste fino individual ou em lote para as teclas selecionadas",
                    );
                });

                let disabled = !self.connected || self.selected_keys.is_empty();
                ui.add_enabled_ui(!disabled, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Ponto de Atuação (Press)").color(TEXT_SECONDARY));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            pill_badge(
                                ui,
                                &format!("{:.2} mm", self.edit_actuation_mm),
                                ACCENT_CYAN,
                            );
                        });
                    });
                    ui.add(
                        egui::Slider::new(&mut self.edit_actuation_mm, pr_min..=pr_max)
                            .step_by(step)
                            .fixed_decimals(dec)
                            .show_value(false),
                    );

                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Ponto de Liberação (Release)").color(TEXT_SECONDARY));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{:.2} mm", self.edit_release_mm))
                                    .monospace()
                                    .color(TEXT_SECONDARY),
                            );
                        });
                    });
                    ui.add(
                        egui::Slider::new(&mut self.edit_release_mm, pr_min..=pr_max)
                            .step_by(step)
                            .fixed_decimals(dec)
                            .show_value(false),
                    );

                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Deadzone Inferior (Fundo)").color(TEXT_SECONDARY));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{:.2} mm", self.edit_deadzone_mm))
                                    .monospace()
                                    .color(ACCENT_AMBER),
                            );
                        });
                    });
                    ui.add(
                        egui::Slider::new(&mut self.edit_deadzone_mm, 0.0..=dz_max)
                            .step_by(step)
                            .fixed_decimals(dec)
                            .show_value(false),
                    );

                    ui.separator();

                    ui.checkbox(
                        &mut self.edit_rt_enabled,
                        RichText::new("⚡ Ativar Rapid Trigger Contínuo (RT)")
                            .strong()
                            .color(ACCENT_VIOLET_SOFT),
                    );

                    ui.add_enabled_ui(self.edit_rt_enabled, |ui| {
                        ui.add_space(4.0);
                        ui.add(
                            egui::Slider::new(&mut self.edit_rt_press_mm, fast_min..=fast_max)
                                .step_by(step)
                                .fixed_decimals(dec)
                                .suffix(" mm")
                                .text("Sensibilidade Pressionar"),
                        );
                        ui.add(
                            egui::Slider::new(&mut self.edit_rt_release_mm, fast_min..=fast_max)
                                .step_by(step)
                                .fixed_decimals(dec)
                                .suffix(" mm")
                                .text("Sensibilidade Soltar"),
                        );
                    });

                    ui.add_space(10.0);
                    if primary_button(
                        ui,
                        !disabled,
                        &format!(
                            "💾 Aplicar em {} Tecla(s) Selecionada(s)",
                            self.selected_keys.len()
                        ),
                    )
                    .clicked()
                    {
                        self.apply_travel_to_selected();
                    }
                });

                ui.separator();
                ui.label(RichText::new("Presets Rápidos").strong().size(12.5));
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.add_enabled_ui(self.connected, |ui| {
                        let fps_label = format!(
                            "🎯 FPS WASD ({:.2} mm + RT {:.2} mm)",
                            pr_min, fast_min
                        );
                        if ui.button(fps_label).clicked() {
                            self.apply_travel_preset(
                                pr_min,
                                true,
                                fast_min,
                                0.0,
                                &[17, 31, 32, 33],
                            );
                        }
                        if ui.button("🛡 Protection Mode (Esc/Tab/Win 3.0mm)").clicked() {
                            self.apply_travel_preset(
                                pr_max.min(3.0),
                                false,
                                fast_min.max(0.10),
                                0.0,
                                &[0, 15, 30, 61],
                            );
                        }
                        if ui.button("⌨️ Digitação (2.00 mm)").clicked() {
                            let all: Vec<u8> = VIRGOPRO_KEYS.iter().map(|k| k.index).collect();
                            self.apply_travel_preset(
                                2.00,
                                false,
                                fast_min.max(0.10),
                                0.0,
                                &all,
                            );
                        }
                        if ui.button("↩ Padrão de Fábrica").clicked() {
                            let def = KeyTravelConfig::from_defaults(&self.device_info);
                            let step_mm = self.device_info.key_step_mm;
                            let all: Vec<u8> = VIRGOPRO_KEYS.iter().map(|k| k.index).collect();
                            self.apply_travel_preset(
                                def.press_marker as f32 * step_mm,
                                def.rapid_trigger_en,
                                def.rt_press_marker as f32 * step_mm,
                                def.base_deadzone as f32 * step_mm,
                                &all,
                            );
                        }
                    });
                });
            });

            // Right column: Animated Switch Cross-Section + Calibration & Precision
            card_frame().show(&mut cols[1], |ui| {
                let live_mm = if self.live_test_active {
                    self.live_depths.get(&focus_key).copied().unwrap_or(0.0)
                } else {
                    self.preview_depth_mm
                };

                render_magnetic_switch_visualizer(
                    ui,
                    &SwitchVizParams {
                        key_label: &focus_label,
                        max_travel_mm: max_mm,
                        actuation_mm: self.edit_actuation_mm,
                        release_mm: self.edit_release_mm,
                        rapid_trigger_en: self.edit_rt_enabled,
                        rt_press_mm: self.edit_rt_press_mm,
                        rt_release_mm: self.edit_rt_release_mm,
                        deadzone_mm: self.edit_deadzone_mm,
                        live_depth_mm: live_mm,
                        live_active: self.live_test_active,
                    },
                );

                ui.add_space(6.0);
                if !self.live_test_active {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Simular aperto:").size(11.5).color(TEXT_MUTED));
                        ui.add(
                            egui::Slider::new(&mut self.preview_depth_mm, 0.0..=max_mm)
                                .fixed_decimals(2)
                                .suffix(" mm"),
                        );
                    });
                }

                ui.separator();

                // Live Test & Visual Calibration buttons
                ui.horizontal_wrapped(|ui| {
                    let live_btn = if self.live_test_active {
                        "⏹ Parar Monitor ao Vivo"
                    } else {
                        "📡 Testar Curso Real (0x36)"
                    };
                    if ui
                        .add_enabled(
                            self.connected,
                            egui::Button::new(live_btn).selected(self.live_test_active),
                        )
                        .clicked()
                    {
                        self.toggle_live_test(!self.live_test_active);
                    }

                    let cal_btn = if self.calibration_active {
                        "⏹ Finalizar Calibração"
                    } else {
                        "🧲 Calibração Guiada Hall"
                    };
                    if ui
                        .add_enabled(
                            self.connected,
                            egui::Button::new(cal_btn).selected(self.calibration_active),
                        )
                        .clicked()
                    {
                        self.toggle_calibration(!self.calibration_active);
                    }
                });

                if self.calibration_active {
                    ui.add_space(8.0);
                    let done = self.calibrated_keys.len();
                    let total = VIRGOPRO_KEYS.len();
                    let frac = (done as f32 / total.max(1) as f32).clamp(0.0, 1.0);
                    ui.add(
                        egui::ProgressBar::new(frac)
                            .fill(ACCENT_EMERALD)
                            .text(format!("Calibradas: {} / {} teclas", done, total)),
                    );
                    ui.colored_label(
                        ACCENT_AMBER,
                        "Pressione cada tecla até o fundo por ~1s e solte. Teclas confirmadas ficam verdes no mapa.",
                    );
                }

                let modes = self.device_info.performance_modes();
                if !modes.is_empty() {
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Precisão:").size(12.0).color(TEXT_SECONDARY));
                        let cur = self.general.performance_mode();
                        for m in &modes {
                            let sel = cur == m.protocol_value;
                            if ui
                                .add_enabled(
                                    self.connected,
                                    egui::Button::new(m.name).selected(sel).small(),
                                )
                                .clicked()
                            {
                                self.general.set_performance_mode(m.protocol_value);
                                let _ = self
                                    .cmd_tx
                                    .send(WorkerCmd::WriteGeneral(self.general.clone()));
                            }
                        }
                    });
                }
            });
        });
    }
}
