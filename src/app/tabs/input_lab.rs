use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, RichText, Sense, Stroke, Vec2};

use crate::app::VirgoProApp;
use crate::input_lab::StrafeRating;
use crate::layout::{key_label, VIRGOPRO_KEYS};
use crate::protocol::KeyTravelConfig;

impl VirgoProApp {
    pub(in crate::app) fn render_input_lab_tab(&mut self, ui: &mut egui::Ui) {
        egui::Frame::new()
            .fill(Color32::from_rgb(18, 22, 34))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 70)))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let btn_label = if self.live_test_active {
                        "⏹ Parar Captura Hall ao Vivo"
                    } else {
                        "📡 Iniciar Captura Hall ao Vivo (Input Lab)"
                    };
                    if ui
                        .add_enabled(
                            self.connected,
                            egui::Button::new(RichText::new(btn_label).strong()),
                        )
                        .clicked()
                    {
                        self.toggle_live_test(!self.live_test_active);
                    }
                    ui.separator();
                    ui.checkbox(
                        &mut self.lab_auto_follow_key,
                        "Seguir última tecla pressionada",
                    );
                    if ui.small_button("🗑 Zerar Estatísticas").clicked() {
                        self.input_lab.clear_stats();
                    }
                });
            });

        ui.add_space(10.0);

        ui.columns(2, |cols| {
            // Left: Live Oscilloscope Waveform Curve
            egui::Frame::new()
                .fill(Color32::from_rgb(18, 22, 34))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 70)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .show(&mut cols[0], |ui| {
                    let watched = self.input_lab.watched_key;
                    let cur_mm = self.live_depths.get(&watched).copied().unwrap_or(0.0);
                    let off = (watched as usize) * 10;
                    let travel_cfg = if off + 10 <= self.key_travels.len() {
                        Some(KeyTravelConfig::decode(&self.key_travels[off..off + 10]))
                    } else {
                        None
                    };
                    let step = self.device_info.key_step_mm;
                    let max_mm = self.device_info.max_travel_mm().max(3.5);

                    ui.horizontal(|ui| {
                        ui.heading(format!("Curva Analógica — Tecla {}", key_label(watched)));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "Atual: {:.2} mm | Pico: {:.2} mm",
                                    cur_mm, self.input_lab.peak_mm
                                ))
                                .monospace()
                                .color(Color32::from_rgb(56, 217, 245)),
                            );
                        });
                    });
                    ui.add_space(6.0);

                    let plot_size = Vec2::new(ui.available_width(), 220.0);
                    let (rect, _) = ui.allocate_exact_size(plot_size, Sense::hover());
                    let painter = ui.painter_at(rect);

                    painter.rect(
                        rect,
                        CornerRadius::same(8),
                        Color32::from_rgb(11, 14, 22),
                        Stroke::new(1.0_f32, Color32::from_rgb(40, 50, 72)),
                        egui::StrokeKind::Inside,
                    );

                    let y_for_mm = |mm: f32| -> f32 {
                        let frac = (mm / max_mm).clamp(0.0, 1.0);
                        rect.min.y + 12.0 + frac * (rect.height() - 24.0)
                    };

                    for m in 0..=3 {
                        let y = y_for_mm(m as f32);
                        painter.line_segment(
                            [Pos2::new(rect.min.x + 34.0, y), Pos2::new(rect.max.x - 8.0, y)],
                            Stroke::new(0.6_f32, Color32::from_rgb(32, 40, 58)),
                        );
                        painter.text(
                            Pos2::new(rect.min.x + 6.0, y),
                            egui::Align2::LEFT_CENTER,
                            format!("{}.0", m),
                            egui::FontId::monospace(9.5),
                            Color32::from_rgb(110, 126, 154),
                        );
                    }

                    if let Some(cfg) = travel_cfg {
                        let act_mm = cfg.press_marker as f32 * step;
                        let act_y = y_for_mm(act_mm);
                        painter.line_segment(
                            [
                                Pos2::new(rect.min.x + 34.0, act_y),
                                Pos2::new(rect.max.x - 8.0, act_y),
                            ],
                            Stroke::new(1.4_f32, Color32::from_rgb(56, 217, 245)),
                        );
                        painter.text(
                            Pos2::new(rect.max.x - 10.0, act_y - 8.0),
                            egui::Align2::RIGHT_CENTER,
                            format!("Atuação {:.2} mm", act_mm),
                            egui::FontId::proportional(10.0),
                            Color32::from_rgb(56, 217, 245),
                        );

                        if cfg.base_deadzone > 0 {
                            let dz_mm = (max_mm - cfg.base_deadzone as f32 * step).max(0.0);
                            let dz_y = y_for_mm(dz_mm);
                            painter.rect_filled(
                                Rect::from_min_max(
                                    Pos2::new(rect.min.x + 34.0, dz_y),
                                    Pos2::new(rect.max.x - 8.0, rect.max.y - 4.0),
                                ),
                                CornerRadius::ZERO,
                                Color32::from_rgba_unmultiplied(245, 158, 11, 35),
                            );
                        }
                    }

                    if self.input_lab.waveform.len() >= 2 {
                        let latest_t = self.input_lab.waveform.back().map(|p| p.0).unwrap_or(0.0);
                        let window_secs = 4.0f64;
                        let left_x = rect.min.x + 34.0;
                        let right_x = rect.max.x - 8.0;
                        let span_x = (right_x - left_x).max(1.0);

                        let pts: Vec<Pos2> = self
                            .input_lab
                            .waveform
                            .iter()
                            .filter(|(t, _)| latest_t - *t <= window_secs)
                            .map(|(t, mm)| {
                                let frac_x = (1.0 - (latest_t - *t) / window_secs) as f32;
                                Pos2::new(left_x + frac_x * span_x, y_for_mm(*mm))
                            })
                            .collect();

                        if pts.len() >= 2 {
                            painter.add(egui::Shape::line(
                                pts,
                                Stroke::new(2.2_f32, Color32::from_rgb(192, 132, 252)),
                            ));
                        }
                    } else {
                        painter.text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "Inicie a captura ao vivo e pressione teclas para ver a curva em tempo real",
                            egui::FontId::proportional(12.0),
                            Color32::from_rgb(120, 135, 160),
                        );
                    }
                });

            // Right: Counter-Strafe Trainer (A <-> D)
            egui::Frame::new()
                .fill(Color32::from_rgb(18, 22, 34))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 70)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .show(&mut cols[1], |ui| {
                    ui.heading("🎯 Counter-Strafe Trainer");
                    ui.add_space(4.0);

                    ui.horizontal(|ui| {
                        ui.label("Par:");
                        egui::ComboBox::from_id_salt("lab_strafe_a")
                            .selected_text(key_label(self.input_lab.strafe_key_a))
                            .width(60.0)
                            .show_ui(ui, |ui| {
                                for k in VIRGOPRO_KEYS {
                                    ui.selectable_value(
                                        &mut self.input_lab.strafe_key_a,
                                        k.index,
                                        k.label,
                                    );
                                }
                            });
                        ui.label("↔");
                        egui::ComboBox::from_id_salt("lab_strafe_b")
                            .selected_text(key_label(self.input_lab.strafe_key_b))
                            .width(60.0)
                            .show_ui(ui, |ui| {
                                for k in VIRGOPRO_KEYS {
                                    ui.selectable_value(
                                        &mut self.input_lab.strafe_key_b,
                                        k.index,
                                        k.label,
                                    );
                                }
                            });
                        ui.label("Limiar:");
                        ui.add(
                            egui::DragValue::new(&mut self.input_lab.trigger_threshold_mm)
                                .speed(0.05)
                                .range(0.1..=3.3)
                                .suffix(" mm"),
                        );
                    });

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let a_col = if self.input_lab.a_down {
                            Color32::from_rgb(56, 217, 245)
                        } else {
                            Color32::from_rgb(60, 72, 95)
                        };
                        let b_col = if self.input_lab.b_down {
                            Color32::from_rgb(192, 132, 252)
                        } else {
                            Color32::from_rgb(60, 72, 95)
                        };
                        ui.colored_label(
                            a_col,
                            RichText::new(format!(
                                "[ {} {:.1}mm ]",
                                key_label(self.input_lab.strafe_key_a),
                                self.input_lab.a_depth_mm
                            ))
                            .strong()
                            .monospace(),
                        );
                        if self.input_lab.a_down && self.input_lab.b_down {
                            ui.colored_label(
                                Color32::from_rgb(248, 113, 113),
                                RichText::new("⚠ OVERLAP").strong(),
                            );
                        } else {
                            ui.label("↔");
                        }
                        ui.colored_label(
                            b_col,
                            RichText::new(format!(
                                "[ {} {:.1}mm ]",
                                key_label(self.input_lab.strafe_key_b),
                                self.input_lab.b_depth_mm
                            ))
                            .strong()
                            .monospace(),
                        );
                    });

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "Perfeitos: {:.0}%",
                                self.input_lab.clean_percent()
                            ))
                            .strong()
                            .color(Color32::from_rgb(74, 222, 128)),
                        );
                        ui.separator();
                        ui.label(format!(
                            "Média Overlap: {:.1} ms",
                            self.input_lab.avg_overlap_ms()
                        ));
                        ui.separator();
                        ui.label(format!("Média Gap: {:.1} ms", self.input_lab.avg_gap_ms()));
                    });

                    ui.separator();
                    egui::ScrollArea::vertical()
                        .id_salt("strafe_hist_scroll")
                        .max_height(135.0)
                        .show(ui, |ui| {
                            if self.input_lab.history.is_empty() {
                                ui.label(
                                    RichText::new("Alterne entre A e D com a captura ao vivo ligada para medir overlap/gap em ms.")
                                        .weak(),
                                );
                            }
                            for s in &self.input_lab.history {
                                ui.horizontal(|ui| {
                                    let (badge, col) = match s.rating {
                                        StrafeRating::Perfect => {
                                            ("PERFEITO", Color32::from_rgb(74, 222, 128))
                                        }
                                        StrafeRating::Good => {
                                            ("BOM", Color32::from_rgb(250, 204, 21))
                                        }
                                        StrafeRating::Slow => {
                                            ("LENTO", Color32::from_rgb(248, 113, 113))
                                        }
                                    };
                                    ui.label(
                                        RichText::new(format!("{:<8}", badge))
                                            .strong()
                                            .color(col)
                                            .monospace(),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "{} → {}",
                                            key_label(s.from_key),
                                            key_label(s.to_key)
                                        ))
                                        .monospace(),
                                    );
                                    if s.overlap_ms > 0.0 {
                                        ui.colored_label(
                                            Color32::from_rgb(248, 113, 113),
                                            format!("Overlap {:.1} ms", s.overlap_ms),
                                        );
                                    } else if s.gap_ms > 0.0 {
                                        ui.colored_label(
                                            Color32::from_rgb(250, 204, 21),
                                            format!("Gap {:.1} ms", s.gap_ms),
                                        );
                                    } else {
                                        ui.colored_label(
                                            Color32::from_rgb(74, 222, 128),
                                            "Troca 0.0 ms!",
                                        );
                                    }
                                });
                            }
                        });
                });
        });
    }
}
