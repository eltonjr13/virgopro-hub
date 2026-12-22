use eframe::egui::{self, Color32, RichText};

use crate::app::theme::{
    card_frame, pill_badge, primary_button, section_header, sub_card_frame, ACCENT, ACCENT_AMBER,
    ACCENT_EMERALD, ACCENT_ROSE, ACCENT_VIOLET, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::app::worker::WorkerCmd;
use crate::app::VirgoProApp;
use crate::mouse_protocol::{
    MousePollingRate, DPI_MAX, DPI_MIN, DPI_STAGE_COUNT, MOUSE_BUTTON_NAMES, MOUSE_BUTTON_PRESETS,
    SLEEP_OPTIONS_MIN,
};

impl VirgoProApp {
    pub(in crate::app) fn render_mouse_tab(&mut self, ui: &mut egui::Ui) {
        ui.columns(2, |cols| {
            if let Some(button) = crate::app::models::device_view(
                &mut cols[0],
                &mut self.studio.mouse,
                &mut self.studio.cache,
                false,
                Some(self.studio.button),
            ) {
                self.studio.button = button;
            }
            card_frame().show(&mut cols[1], |ui| {
                ui.set_min_height(237.);
                ui.horizontal(|ui| {
                    section_header(ui, "Botões", "Escolha um botão no modelo ou na lista.");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button(if self.mouse_connected {
                                "Sincronizar"
                            } else {
                                "Conectar"
                            })
                            .clicked()
                        {
                            let _ = self.cmd_tx.send(if self.mouse_connected {
                                WorkerCmd::MouseRefresh
                            } else {
                                WorkerCmd::MouseConnect
                            });
                        }
                    });
                });
                let i = self.studio.button;
                ui.horizontal_wrapped(|ui| {
                    egui::ComboBox::from_id_salt("button")
                        .width(165.)
                        .selected_text(MOUSE_BUTTON_NAMES[i])
                        .show_ui(ui, |ui| {
                            for (id, name) in MOUSE_BUTTON_NAMES.iter().enumerate() {
                                if ui
                                    .selectable_value(&mut self.studio.button, id, *name)
                                    .clicked()
                                {
                                    self.studio.mouse = egui::Vec2::ZERO;
                                }
                            }
                        });
                    ui.label("→");
                    let i = self.studio.button;
                    egui::ComboBox::from_id_salt("mapping")
                        .width(161.)
                        .truncate()
                        .selected_text(self.mouse_buttons[i].preset_label())
                        .show_ui(ui, |ui| {
                            for preset in MOUSE_BUTTON_PRESETS {
                                if ui
                                    .selectable_value(
                                        &mut self.mouse_buttons[i],
                                        preset.binding,
                                        preset.label,
                                    )
                                    .changed()
                                    && self.mouse_connected
                                {
                                    let _ = self
                                        .cmd_tx
                                        .send(WorkerCmd::MouseWriteButtons(self.mouse_buttons));
                                }
                            }
                        });
                });
                ui.horizontal_wrapped(|ui| {
                    if primary_button(ui, self.mouse_connected, "Gravar botões").clicked() {
                        let _ = self
                            .cmd_tx
                            .send(WorkerCmd::MouseWriteButtons(self.mouse_buttons));
                    }
                    if ui
                        .add_enabled(self.mouse_connected, egui::Button::new("Restaurar botões"))
                        .clicked()
                    {
                        let _ = self.cmd_tx.send(WorkerCmd::MouseResetButtons);
                    }
                });
                ui.separator();
                let battery = match self.mouse_battery {
                    Some(b) if b.charging => format!("{}% · carregando", b.percent),
                    Some(b) => format!("{}%", b.percent),
                    None => "—".to_string(),
                };
                ui.horizontal_wrapped(|ui| {
                    for (label, value) in [
                        ("Bateria", battery),
                        ("DPI", self.mouse_config.active_dpi().to_string()),
                        (
                            "Frequência",
                            format!("{} Hz", self.mouse_config.polling_rate().hz()),
                        ),
                        ("LOD", format!("{} mm", self.mouse_config.lod_mm())),
                    ] {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.;
                            ui.label(RichText::new(label).color(TEXT_MUTED));
                            ui.label(
                                RichText::new(if self.mouse_connected {
                                    value
                                } else {
                                    "—".into()
                                })
                                .monospace()
                                .size(16.)
                                .color(TEXT_PRIMARY),
                            );
                        });
                        ui.add_space(12.);
                    }
                });
                ui.label(
                    RichText::new(if self.mouse_connected {
                        "As alterações são enviadas ao mouse automaticamente."
                    } else {
                        "Conecte o mouse para enviar alterações."
                    })
                    .size(12.)
                    .color(TEXT_MUTED),
                );
            });
        });
        ui.add_space(8.);
        let mut config_dirty = false;

        ui.columns(2, |cols| {
            // === LEFT COLUMN: DPI STAGES, POLLING RATE & PRO PRESETS ===
            card_frame().show(&mut cols[0], |ui| {
                section_header(
                    ui,
                    "Sensibilidade",
                    "Selecione um estágio para ativá-lo e ajustar o DPI.",
                );

                // Polling rate selector
                ui.label(RichText::new("Frequência de atualização").strong().size(12.5));
                ui.horizontal_wrapped(|ui| {
                    let cur_rate = self.mouse_config.polling_rate();
                    for rate in MousePollingRate::ALL {
                        let sel = cur_rate == rate;
                        if ui
                            .add(egui::Button::new(rate.label()).selected(sel))
                            .clicked()
                        {
                            self.mouse_config.set_polling_rate(rate);
                            config_dirty = true;
                        }
                    }
                });

                ui.add_space(10.0);

                // Number of DPI stages
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Estágios ativos:").strong().size(12.5));
                    let cur_cnt = self.mouse_config.dpi_count();
                    for n in 1..=(DPI_STAGE_COUNT as u8) {
                        if ui
                            .add(egui::Button::new(format!("{}", n)).selected(cur_cnt == n).small())
                            .clicked()
                        {
                            self.mouse_config.set_dpi_count(n);
                            config_dirty = true;
                        }
                    }
                });

                ui.add_space(8.0);
                let active_idx = self.mouse_config.active_dpi_index();
                let count = self.mouse_config.dpi_count() as usize;

                let stage_colors = [
                    ACCENT_ROSE,
                    ACCENT_AMBER,
                    ACCENT_EMERALD,
                    ACCENT,
                    ACCENT_VIOLET,
                    Color32::from_rgb(236, 72, 153),
                ];

                for i in 0..count {
                    let is_active = i == active_idx;
                    let col = stage_colors[i % stage_colors.len()];
                    sub_card_frame(is_active).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.spacing_mut().slider_width=(ui.available_width()-190.).max(120.);
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(format!("D{}", i + 1))
                                            .strong()
                                            .color(if is_active { Color32::WHITE } else { col }),
                                    )
                                    .selected(is_active)
                                    .small(),
                                )
                                .on_hover_text("Ativar este estágio de DPI agora")
                                .clicked()
                            {
                                self.mouse_config.set_active_dpi_index(i);
                                config_dirty = true;
                            }

                            let mut dpi_val = self.mouse_config.dpi(i);
                            let resp = ui.add(
                                egui::Slider::new(&mut dpi_val, DPI_MIN..=DPI_MAX)
                                    .step_by(50.0)
                                    .suffix(" DPI"),
                            );
                            if resp.changed() {
                                self.mouse_config.set_dpi(i, dpi_val);
                            }
                            if resp.drag_stopped() || resp.lost_focus() {
                                config_dirty = true;
                            }

                            if is_active {
                                pill_badge(ui, "ATIVO", ACCENT);
                            }
                        });
                    });
                    ui.add_space(4.0);
                }

                // Quick DPI buttons for active stage
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("Atalho D{}:", active_idx + 1))
                            .size(11.5)
                            .color(TEXT_MUTED),
                    );
                    for preset_dpi in [400u16, 800, 1200, 1600, 2400, 3200] {
                        if ui.small_button(format!("{}", preset_dpi)).clicked() {
                            self.mouse_config.set_dpi(active_idx, preset_dpi);
                            config_dirty = true;
                        }
                    }
                });

                ui.add_space(10.0);
                ui.separator();
                ui.label(RichText::new("Ajustes rápidos").strong().size(12.5));
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button("FPS Pro (800 DPI · 1kHz · LOD 1mm · MS ON)")
                        .clicked()
                    {
                        self.mouse_config.set_polling_rate(MousePollingRate::Hz1000);
                        self.mouse_config.set_dpi(0, 400);
                        self.mouse_config.set_dpi(1, 800);
                        self.mouse_config.set_dpi(2, 1600);
                        self.mouse_config.set_dpi_count(3);
                        self.mouse_config.set_active_dpi_index(1);
                        self.mouse_config.set_lod_mm(1);
                        self.mouse_config.set_motion_sync(true);
                        self.mouse_config.set_ripple_control(false);
                        self.mouse_config.set_angle_snapping(false);
                        self.mouse_config.set_debounce_ms(2);
                        config_dirty = true;
                    }
                    if ui
                        .button("Escritório / Eco (1200 DPI · 250Hz · Sleep 5m)")
                        .clicked()
                    {
                        self.mouse_config.set_polling_rate(MousePollingRate::Hz250);
                        self.mouse_config.set_dpi(self.mouse_config.active_dpi_index(), 1200);
                        self.mouse_config.set_motion_sync(false);
                        self.mouse_config.set_debounce_ms(8);
                        self.mouse_config.set_sleep_minutes(5);
                        self.mouse_config.set_move_to_wake(false);
                        config_dirty = true;
                    }
                });
            });

            // === RIGHT COLUMN: ADVANCED SENSOR, POWER & 8-BUTTON REMAP ===
            card_frame().show(&mut cols[1], |ui| {
                section_header(
                    ui,
                    "Sensor e energia",
                    "Ajuste o rastreamento, a resposta do clique e a hibernação.",
                );

                // LOD selector
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Distância (LOD)").strong());
                    let lod = self.mouse_config.lod_mm();
                    if ui
                        .add(egui::Button::new("1 mm").selected(lod == 1))
                        .clicked()
                    {
                        self.mouse_config.set_lod_mm(1);
                        config_dirty = true;
                    }
                    if ui
                        .add(egui::Button::new("2 mm").selected(lod == 2))
                        .clicked()
                    {
                        self.mouse_config.set_lod_mm(2);
                        config_dirty = true;
                    }
                });

                ui.add_space(6.0);
                // Pro Sensor bit flags (raw[50])
                sub_card_frame(false).show(ui, |ui| {
                    let mut ms = self.mouse_config.motion_sync();
                    if ui
                        .checkbox(&mut ms, "Motion Sync (sincronia de quadros USB)")
                        .on_hover_text("Alinha os pacotes do sensor ao polling USB para rastreamento mais consistente.")
                        .changed()
                    {
                        self.mouse_config.set_motion_sync(ms);
                        config_dirty = true;
                    }

                    let mut ripple = self.mouse_config.ripple_control();
                    if ui
                        .checkbox(&mut ripple, "Ripple Control (suavização em DPI alto)")
                        .on_hover_text("Reduz micro-tremor do sensor acima de 3200 DPI.")
                        .changed()
                    {
                        self.mouse_config.set_ripple_control(ripple);
                        config_dirty = true;
                    }

                    let mut angle = self.mouse_config.angle_snapping();
                    if ui
                        .checkbox(&mut angle, "Angle Snapping (retificação de linha)")
                        .on_hover_text("Auxilia a desenhar linhas retas horizontais/verticais. Recomendado desligado para FPS.")
                        .changed()
                    {
                        self.mouse_config.set_angle_snapping(angle);
                        config_dirty = true;
                    }

                    let mut rev = self.mouse_config.reverse_scroll();
                    if ui
                        .checkbox(&mut rev, "Inverter direção do Scroll")
                        .changed()
                    {
                        self.mouse_config.set_reverse_scroll(rev);
                        config_dirty = true;
                    }
                });

                ui.add_space(8.0);
                // Click Debounce
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Click Debounce:").strong());
                    let mut deb = self.mouse_config.debounce_ms();
                    let r = ui
                        .add(egui::Slider::new(&mut deb, 0..=30).suffix(" ms"))
                        .on_hover_text("Menor valor = cliques mais rápidos; aumente se notar duplo-clique involuntário.");
                    if r.changed() {
                        self.mouse_config.set_debounce_ms(deb);
                    }
                    if r.drag_stopped() || r.lost_focus() {
                        config_dirty = true;
                    }
                });

                ui.add_space(6.0);
                // Sleep timer & wake mode
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Hibernação:").strong());
                    let cur_sleep = self.mouse_config.sleep_minutes();
                    for &mins in SLEEP_OPTIONS_MIN {
                        if ui
                            .add(
                                egui::Button::new(format!("{}m", mins))
                                    .selected(cur_sleep == mins)
                                    .small(),
                            )
                            .clicked()
                        {
                            self.mouse_config.set_sleep_minutes(mins);
                            config_dirty = true;
                        }
                    }
                });

                ui.horizontal(|ui| {
                    ui.label(RichText::new("Despertar:").strong());
                    let move_wake = self.mouse_config.move_to_wake();
                    if ui
                        .add(egui::Button::new("Ao Mover").selected(move_wake).small())
                        .clicked()
                    {
                        self.mouse_config.set_move_to_wake(true);
                        config_dirty = true;
                    }
                    if ui
                        .add(egui::Button::new("Ao Clicar").selected(!move_wake).small())
                        .clicked()
                    {
                        self.mouse_config.set_move_to_wake(false);
                        config_dirty = true;
                    }
                });

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, self.mouse_connected, "Gravar Sensor & DPI no Mouse")
                        .clicked()
                    {
                        let _ = self
                            .cmd_tx
                            .send(WorkerCmd::MouseWriteConfig(self.mouse_config.clone()));
                    }
                });

            });
        });

        if config_dirty && self.mouse_connected {
            let _ = self
                .cmd_tx
                .send(WorkerCmd::MouseWriteConfig(self.mouse_config.clone()));
        }
    }
}
