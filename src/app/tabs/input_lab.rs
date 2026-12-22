use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Vec2};

use crate::app::theme::{
    card_frame, kpi_box, pill_badge, primary_button, section_header, ACCENT_AMBER, ACCENT_CYAN,
    ACCENT_EMERALD, ACCENT_ROSE, ACCENT_VIOLET_SOFT, BG_DEEP, BORDER_SUBTLE, TEXT_MUTED,
};
use crate::app::VirgoProApp;
use crate::input_lab::StrafeRating;
use crate::layout::{key_label, VIRGOPRO_KEYS};
use crate::protocol::KeyTravelConfig;

impl VirgoProApp {
    pub(in crate::app) fn render_input_lab_tab(&mut self, ui: &mut egui::Ui) {
        // Control bar
        card_frame().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if self.live_test_active {
                    if ui
                        .add_enabled(
                            self.connected,
                            egui::Button::new(RichText::new("⏹ Parar Captura Hall ao Vivo").strong()),
                        )
                        .clicked()
                    {
                        self.toggle_live_test(false);
                    }
                    pill_badge(ui, "● TRANSMITINDO 0x07", ACCENT_EMERALD);
                } else if primary_button(
                    ui,
                    self.connected,
                    "📡 Iniciar Captura Hall ao Vivo (Input Lab)",
                )
                .clicked()
                {
                    self.toggle_live_test(true);
                }

                ui.separator();
                ui.checkbox(
                    &mut self.lab_auto_follow_key,
                    "Seguir última tecla pressionada",
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("🗑 Zerar Estatísticas").clicked() {
                        self.input_lab.clear_stats();
                    }
                });
            });
        });

        ui.add_space(10.0);

        ui.columns(2, |cols| {
            // Left: Live Oscilloscope Waveform Curve
            card_frame().show(&mut cols[0], |ui| {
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
                    section_header(
                        ui,
                        &format!("Osciloscópio Hall — {}", key_label(watched)),
                        "Profundidade em milímetros nos últimos 4 segundos",
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                        pill_badge(
                            ui,
                            &format!("{:.2} mm (pico {:.2})", cur_mm, self.input_lab.peak_mm),
                            ACCENT_CYAN,
                        );
                    });
                });

                let plot_size = Vec2::new(ui.available_width(), 228.0);
                let (rect, _) = ui.allocate_exact_size(plot_size, Sense::hover());
                let painter = ui.painter_at(rect);

                painter.rect(
                    rect,
                    CornerRadius::same(10),
                    BG_DEEP,
                    Stroke::new(1.0_f32, BORDER_SUBTLE),
                    egui::StrokeKind::Inside,
                );

                let y_for_mm = |mm: f32| -> f32 {
                    let frac = (mm / max_mm).clamp(0.0, 1.0);
                    rect.min.y + 14.0 + frac * (rect.height() - 28.0)
                };

                for m in 0..=3 {
                    let y = y_for_mm(m as f32);
                    painter.line_segment(
                        [Pos2::new(rect.min.x + 36.0, y), Pos2::new(rect.max.x - 10.0, y)],
                        Stroke::new(0.7_f32, Color32::from_rgb(28, 36, 54)),
                    );
                    painter.text(
                        Pos2::new(rect.min.x + 7.0, y),
                        egui::Align2::LEFT_CENTER,
                        format!("{}.0", m),
                        egui::FontId::monospace(9.5),
                        TEXT_MUTED,
                    );
                }

                if let Some(cfg) = travel_cfg {
                    let act_mm = cfg.press_marker as f32 * step;
                    let act_y = y_for_mm(act_mm);
                    painter.line_segment(
                        [
                            Pos2::new(rect.min.x + 36.0, act_y),
                            Pos2::new(rect.max.x - 10.0, act_y),
                        ],
                        Stroke::new(1.5_f32, ACCENT_CYAN),
                    );
                    painter.text(
                        Pos2::new(rect.max.x - 12.0, act_y - 9.0),
                        egui::Align2::RIGHT_CENTER,
                        format!("Atuação {:.2} mm", act_mm),
                        egui::FontId::proportional(10.0),
                        ACCENT_CYAN,
                    );

                    if cfg.base_deadzone > 0 {
                        let dz_mm = (max_mm - cfg.base_deadzone as f32 * step).max(0.0);
                        let dz_y = y_for_mm(dz_mm);
                        painter.rect_filled(
                            Rect::from_min_max(
                                Pos2::new(rect.min.x + 36.0, dz_y),
                                Pos2::new(rect.max.x - 10.0, rect.max.y - 4.0),
                            ),
                            CornerRadius::ZERO,
                            Color32::from_rgba_unmultiplied(245, 158, 11, 32),
                        );
                    }
                }

                if self.input_lab.waveform.len() >= 2 {
                    let latest_t = self.input_lab.waveform.back().map(|p| p.0).unwrap_or(0.0);
                    let window_secs = 4.0f64;
                    let left_x = rect.min.x + 36.0;
                    let right_x = rect.max.x - 10.0;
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
                        // Subtle translucent ribbon below the curve
                        let top_y = y_for_mm(0.0);
                        for win in pts.windows(2) {
                            let quad = vec![
                                Pos2::new(win[0].x, top_y),
                                Pos2::new(win[1].x, top_y),
                                win[1],
                                win[0],
                            ];
                            painter.add(egui::Shape::convex_polygon(
                                quad,
                                Color32::from_rgba_unmultiplied(168, 85, 247, 36),
                                Stroke::NONE,
                            ));
                        }
                        painter.add(egui::Shape::line(
                            pts.clone(),
                            Stroke::new(2.2_f32, ACCENT_VIOLET_SOFT),
                        ));
                        if let Some(&last_pt) = pts.last() {
                            painter.circle_filled(last_pt, 4.0, ACCENT_CYAN);
                        }
                    }
                } else {
                    painter.text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "Inicie a captura ao vivo e pressione teclas para ver a curva em tempo real",
                        egui::FontId::proportional(12.0),
                        TEXT_MUTED,
                    );
                }
            });

            // Right: Counter-Strafe Trainer
            card_frame().show(&mut cols[1], |ui| {
                section_header(
                    ui,
                    "🎯 Counter-Strafe Trainer",
                    "Meça overlap e gap em milissegundos para calibrar Rapid Trigger e SOCD",
                );

                ui.horizontal(|ui| {
                    ui.label("Par:");
                    egui::ComboBox::from_id_salt("lab_strafe_a")
                        .selected_text(key_label(self.input_lab.strafe_key_a))
                        .width(62.0)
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
                        .width(62.0)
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

                ui.add_space(8.0);
                // KPI summary strip
                ui.horizontal(|ui| {
                    kpi_box(
                        ui,
                        "Perfeitos",
                        &format!("{:.0}%", self.input_lab.clean_percent()),
                        ACCENT_EMERALD,
                    );
                    kpi_box(
                        ui,
                        "Média Overlap",
                        &format!("{:.1} ms", self.input_lab.avg_overlap_ms()),
                        ACCENT_ROSE,
                    );
                    kpi_box(
                        ui,
                        "Média Gap",
                        &format!("{:.1} ms", self.input_lab.avg_gap_ms()),
                        ACCENT_AMBER,
                    );
                });

                ui.add_space(8.0);
                // Live opposing key state strip
                ui.horizontal(|ui| {
                    pill_badge(
                        ui,
                        &format!(
                            "{}  {:.1} mm",
                            key_label(self.input_lab.strafe_key_a),
                            self.input_lab.a_depth_mm
                        ),
                        if self.input_lab.a_down {
                            ACCENT_CYAN
                        } else {
                            TEXT_MUTED
                        },
                    );
                    if self.input_lab.a_down && self.input_lab.b_down {
                        pill_badge(ui, "⚠ OVERLAP", ACCENT_ROSE);
                    } else {
                        ui.label(RichText::new("↔").color(TEXT_MUTED));
                    }
                    pill_badge(
                        ui,
                        &format!(
                            "{}  {:.1} mm",
                            key_label(self.input_lab.strafe_key_b),
                            self.input_lab.b_depth_mm
                        ),
                        if self.input_lab.b_down {
                            ACCENT_VIOLET_SOFT
                        } else {
                            TEXT_MUTED
                        },
                    );
                });

                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("strafe_hist_scroll")
                    .max_height(120.0)
                    .show(ui, |ui| {
                        if self.input_lab.history.is_empty() {
                            ui.label(
                                RichText::new("Alterne entre A e D com a captura ao vivo ligada para medir overlap/gap em ms.")
                                    .color(TEXT_MUTED),
                            );
                        }
                        for s in &self.input_lab.history {
                            ui.horizontal(|ui| {
                                let (badge, col) = match s.rating {
                                    StrafeRating::Perfect => ("PERFEITO", ACCENT_EMERALD),
                                    StrafeRating::Good => ("BOM", ACCENT_AMBER),
                                    StrafeRating::Slow => ("LENTO", ACCENT_ROSE),
                                };
                                pill_badge(ui, badge, col);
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
                                        ACCENT_ROSE,
                                        format!("Overlap {:.1} ms", s.overlap_ms),
                                    );
                                } else if s.gap_ms > 0.0 {
                                    ui.colored_label(
                                        ACCENT_AMBER,
                                        format!("Gap {:.1} ms", s.gap_ms),
                                    );
                                } else {
                                    ui.colored_label(ACCENT_EMERALD, "Troca 0.0 ms!");
                                }
                            });
                            ui.add_space(2.0);
                        }
                    });
            });
        });
    }
}
