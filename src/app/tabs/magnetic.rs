use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke};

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
        let step = self.device_info.key_step_mm as f64;
        let dec = self.device_info.decimals();

        ui.columns(2, |cols| {
            // Left column: Actuation + Rapid Trigger
            egui::Frame::new()
                .fill(Color32::from_rgb(18, 22, 34))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 70)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .show(&mut cols[0], |ui| {
                    ui.heading("Atuação & Rapid Trigger");
                    ui.add_space(6.0);

                    let disabled = !self.connected || self.selected_keys.is_empty();
                    ui.add_enabled_ui(!disabled, |ui| {
                        ui.label("Ponto de Atuação (Press):");
                        ui.add(
                            egui::Slider::new(&mut self.edit_actuation_mm, pr_min..=pr_max)
                                .step_by(step)
                                .fixed_decimals(dec)
                                .suffix(" mm"),
                        );

                        ui.label("Ponto de Liberação (Release):");
                        ui.add(
                            egui::Slider::new(&mut self.edit_release_mm, pr_min..=pr_max)
                                .step_by(step)
                                .fixed_decimals(dec)
                                .suffix(" mm"),
                        );

                        ui.label("Deadzone Inferior (Fundo):");
                        ui.add(
                            egui::Slider::new(&mut self.edit_deadzone_mm, 0.0..=dz_max)
                                .step_by(step)
                                .fixed_decimals(dec)
                                .suffix(" mm"),
                        );

                        ui.separator();

                        ui.checkbox(
                            &mut self.edit_rt_enabled,
                            RichText::new("Ativar Rapid Trigger Contínuo (RT)")
                                .strong()
                                .color(Color32::from_rgb(192, 132, 252)),
                        );

                        ui.add_enabled_ui(self.edit_rt_enabled, |ui| {
                            ui.label("Sensibilidade RT (Pressionar):");
                            ui.add(
                                egui::Slider::new(&mut self.edit_rt_press_mm, fast_min..=fast_max)
                                    .step_by(step)
                                    .fixed_decimals(dec)
                                    .suffix(" mm"),
                            );

                            ui.label("Sensibilidade RT (Soltar):");
                            ui.add(
                                egui::Slider::new(&mut self.edit_rt_release_mm, fast_min..=fast_max)
                                    .step_by(step)
                                    .fixed_decimals(dec)
                                    .suffix(" mm"),
                            );
                        });

                        ui.add_space(8.0);
                        if ui
                            .button(
                                RichText::new("💾 Aplicar às Teclas Selecionadas")
                                    .strong()
                                    .size(14.0),
                            )
                            .clicked()
                        {
                            self.apply_travel_to_selected();
                        }
                    });

                    ui.separator();
                    ui.label(RichText::new("Presets Rápidos").strong());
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
                            if ui.button("🛡 Protection Mode (Esc/Tab/Win 3.0 mm)").clicked() {
                                self.apply_travel_preset(
                                    pr_max.min(3.0),
                                    false,
                                    fast_min.max(0.10),
                                    0.0,
                                    &[0, 15, 30, 61],
                                );
                            }
                            if ui.button("⌨️ Digitação Geral (2.00 mm)").clicked() {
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

            // Right column: Precision mode + Live Telemetry + Visual Calibration
            egui::Frame::new()
                .fill(Color32::from_rgb(18, 22, 34))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 70)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .show(&mut cols[1], |ui| {
                    ui.heading("Calibração Visual & Telemetria Hall");
                    ui.add_space(6.0);

                    let modes = self.device_info.performance_modes();
                    if !modes.is_empty() {
                        ui.label("Modo de Precisão do Sensor:");
                        ui.horizontal_wrapped(|ui| {
                            let cur = self.general.performance_mode();
                            for m in &modes {
                                let sel = cur == m.protocol_value;
                                if ui
                                    .add_enabled(
                                        self.connected,
                                        egui::Button::new(m.name).selected(sel),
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
                        ui.separator();
                    }

                    ui.horizontal(|ui| {
                        let btn_text = if self.live_test_active {
                            "⏹ Parar Monitor ao Vivo"
                        } else {
                            "📡 Iniciar Monitor ao Vivo"
                        };
                        if ui
                            .add_enabled(self.connected, egui::Button::new(btn_text))
                            .clicked()
                        {
                            self.toggle_live_test(!self.live_test_active);
                        }

                        let cal_text = if self.calibration_active {
                            "⏹ Finalizar Calibração"
                        } else {
                            "🧲 Calibração Guiada Hall"
                        };
                        if ui
                            .add_enabled(self.connected, egui::Button::new(cal_text))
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
                            egui::ProgressBar::new(frac).text(format!(
                                "Progresso da Calibração: {} / {} teclas",
                                done, total
                            )),
                        );
                        ui.add_space(4.0);
                        ui.colored_label(
                            Color32::from_rgb(250, 204, 21),
                            "Pressione cada tecla até o fundo por ~1s e solte. As teclas confirmadas pelo sensor ficam VERDES no mapa acima.",
                        );
                    } else {
                        ui.add_space(8.0);
                        ui.label(RichText::new("Leitura em Tempo Real (mm):").strong());
                        if !self.live_test_active {
                            ui.label(
                                RichText::new("Ative o Monitor ao Vivo (ou abra a aba 📊 Input Lab) para ver curvas de atuação e treinar Counter-Strafe.")
                                    .weak(),
                            );
                        } else if self.recent_pressed.is_empty() {
                            ui.label(RichText::new("Pressione qualquer tecla no teclado...").weak());
                        } else {
                            let max_mm = self.device_info.max_travel_mm().max(3.5);
                            for (k_idx, depth) in &self.recent_pressed {
                                let cur_mm = self.live_depths.get(k_idx).copied().unwrap_or(*depth);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("{:>6}", key_label(*k_idx)))
                                            .monospace()
                                            .strong(),
                                    );
                                    let frac = (cur_mm / max_mm).clamp(0.0, 1.0);
                                    ui.add(
                                        egui::ProgressBar::new(frac)
                                            .desired_width(220.0)
                                            .text(format!("{:.2} mm", cur_mm)),
                                    );
                                });
                            }
                        }
                    }
                });
        });
    }
}
