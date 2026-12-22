use eframe::egui::{self, Color32, CornerRadius, Rect, RichText, Sense, Stroke, Vec2};

use crate::app::theme::{
    card_frame, kpi_box, pill_badge, primary_button, section_header, sub_card_frame, ACCENT_AMBER,
    ACCENT_CYAN, ACCENT_EMERALD, ACCENT_ROSE, ACCENT_VIOLET, BG_SURFACE_ALT, BORDER_SUBTLE,
    TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use crate::app::worker::WorkerCmd;
use crate::app::VirgoProApp;
use crate::mouse_protocol::{
    DPI_MAX, DPI_MIN, DPI_STAGE_COUNT, MOUSE_BUTTON_NAMES, MOUSE_BUTTON_PRESETS,
    MousePollingRate, SLEEP_OPTIONS_MIN,
};

impl VirgoProApp {
    pub(in crate::app) fn render_mouse_tab(&mut self, ui: &mut egui::Ui) {
        // Top status & KPI card
        card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&self.mouse_info.product_string)
                                .size(17.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        if self.mouse_connected {
                            pill_badge(ui, &self.mouse_info.connection_mode, ACCENT_EMERALD);
                            pill_badge(
                                ui,
                                &format!("FW v{}", self.mouse_info.firmware_version),
                                ACCENT_CYAN,
                            );
                            if !self.mouse_info.online {
                                pill_badge(ui, "STANDBY", ACCENT_AMBER);
                            }
                        } else {
                            pill_badge(ui, "OFFLINE", ACCENT_AMBER);
                        }
                    });
                    ui.label(
                        RichText::new(if self.mouse_connected {
                            "AJAZZ AJ139 V2 MC · Controle nativo via HID 0xFF01 (DPI, Sensor Pro, LOD, Debounce e Botões)"
                        } else {
                            &self.mouse_status
                        })
                        .size(11.5)
                        .color(TEXT_MUTED),
                    );
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("↻ Sincronizar").clicked() {
                        let _ = self.cmd_tx.send(WorkerCmd::MouseRefresh);
                    }
                    if !self.mouse_connected && ui.button("🔌 Conectar Mouse").clicked() {
                        let _ = self.cmd_tx.send(WorkerCmd::MouseConnect);
                    }
                });
            });

            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                let bat_text = match self.mouse_battery {
                    Some(b) if b.charging => format!("⚡ {}%", b.percent),
                    Some(b) => format!("{}%", b.percent),
                    None => "--".to_string(),
                };
                let bat_col = match self.mouse_battery {
                    Some(b) if b.charging => ACCENT_CYAN,
                    Some(b) if b.percent <= 20 => ACCENT_ROSE,
                    Some(b) if b.percent <= 45 => ACCENT_AMBER,
                    Some(_) => ACCENT_EMERALD,
                    None => TEXT_MUTED,
                };
                kpi_box(ui, "Bateria", &bat_text, bat_col);
                kpi_box(
                    ui,
                    "DPI Ativo",
                    &format!("{} DPI", self.mouse_config.active_dpi()),
                    ACCENT_CYAN,
                );
                kpi_box(
                    ui,
                    "Polling Rate",
                    &format!("{} Hz", self.mouse_config.polling_rate().hz()),
                    ACCENT_VIOLET,
                );
                kpi_box(
                    ui,
                    "LOD / Debounce",
                    &format!(
                        "{}.0mm · {}ms",
                        self.mouse_config.lod_mm(),
                        self.mouse_config.debounce_ms()
                    ),
                    ACCENT_EMERALD,
                );
            });

            // Visual battery bar when connected
            if let Some(bat) = self.mouse_battery {
                ui.add_space(8.0);
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 8.0), Sense::hover());
                let p = ui.painter_at(rect);
                p.rect_filled(rect, CornerRadius::same(4), BG_SURFACE_ALT);
                let frac = (bat.percent as f32 / 100.0).clamp(0.0, 1.0);
                let fill_col = if bat.charging {
                    ACCENT_CYAN
                } else if bat.percent <= 20 {
                    ACCENT_ROSE
                } else if bat.percent <= 45 {
                    ACCENT_AMBER
                } else {
                    ACCENT_EMERALD
                };
                let fill_rect = Rect::from_min_max(
                    rect.min,
                    egui::pos2(rect.min.x + rect.width() * frac, rect.max.y),
                );
                p.rect_filled(fill_rect, CornerRadius::same(4), fill_col);
            }
        });

        ui.add_space(12.0);

        let mut config_dirty = false;

        ui.columns(2, |cols| {
            // === LEFT COLUMN: DPI STAGES, POLLING RATE & PRO PRESETS ===
            card_frame().show(&mut cols[0], |ui| {
                section_header(
                    ui,
                    "DPI & Taxa de Sondagem (Polling)",
                    "Até 6 estágios independentes de 50 a 26.000 DPI com troca instantânea no hardware",
                );

                // Polling rate selector
                ui.label(RichText::new("Polling Rate USB / 2.4 GHz").strong().size(12.5));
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
                    ACCENT_CYAN,
                    ACCENT_VIOLET,
                    Color32::from_rgb(236, 72, 153),
                ];

                for i in 0..count {
                    let is_active = i == active_idx;
                    let col = stage_colors[i % stage_colors.len()];
                    sub_card_frame(is_active).show(ui, |ui| {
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
                                pill_badge(ui, "ATIVO", ACCENT_CYAN);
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
                ui.label(RichText::new("Presets Rápidos Pro").strong().size(12.5));
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button("🎯 FPS Pro (800 DPI · 1kHz · LOD 1mm · MS ON)")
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
                        .button("🔋 Escritório / Eco (1200 DPI · 250Hz · Sleep 5m)")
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
                    "Sensor Avançado & Energia",
                    "Flags ocultas do sensor óptico, distância de lift-off, filtro debounce e hibernação",
                );

                // LOD selector
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Lift-Off Distance (LOD):").strong());
                    let lod = self.mouse_config.lod_mm();
                    if ui
                        .add(egui::Button::new("1.0 mm (Baixo / FPS)").selected(lod == 1))
                        .clicked()
                    {
                        self.mouse_config.set_lod_mm(1);
                        config_dirty = true;
                    }
                    if ui
                        .add(egui::Button::new("2.0 mm (Alto)").selected(lod == 2))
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
                    if primary_button(ui, self.mouse_connected, "💾 Gravar Sensor & DPI no Mouse")
                        .clicked()
                    {
                        let _ = self
                            .cmd_tx
                            .send(WorkerCmd::MouseWriteConfig(self.mouse_config.clone()));
                    }
                });

                ui.add_space(10.0);
                ui.separator();

                // 8-Button Remapper
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Remapeamento dos 8 Botões")
                            .size(14.5)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                self.mouse_connected,
                                egui::Button::new("↺ Padrão de Fábrica").small(),
                            )
                            .clicked()
                        {
                            let _ = self.cmd_tx.send(WorkerCmd::MouseResetButtons);
                        }
                    });
                });
                ui.add_space(4.0);

                let mut buttons_dirty = false;
                egui::Grid::new("mouse_btn_grid")
                    .num_columns(2)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        for i in 0..8 {
                            ui.label(
                                RichText::new(MOUSE_BUTTON_NAMES[i])
                                    .size(12.0)
                                    .color(TEXT_SECONDARY),
                            );
                            let cur_label = self.mouse_buttons[i].preset_label();
                            egui::ComboBox::from_id_salt(format!("mouse_btn_combo_{}", i))
                                .selected_text(cur_label)
                                .width(205.0)
                                .show_ui(ui, |ui| {
                                    for preset in MOUSE_BUTTON_PRESETS {
                                        let sel = self.mouse_buttons[i] == preset.binding;
                                        if ui.selectable_label(sel, preset.label).clicked() {
                                            self.mouse_buttons[i] = preset.binding;
                                            buttons_dirty = true;
                                        }
                                    }
                                });
                            ui.end_row();
                        }
                    });

                ui.add_space(8.0);
                if primary_button(ui, self.mouse_connected, "🖱 Gravar Botões no Mouse").clicked()
                    || (buttons_dirty && self.mouse_connected)
                {
                    let _ = self
                        .cmd_tx
                        .send(WorkerCmd::MouseWriteButtons(self.mouse_buttons));
                }
            });
        });

        if config_dirty && self.mouse_connected {
            let _ = self
                .cmd_tx
                .send(WorkerCmd::MouseWriteConfig(self.mouse_config.clone()));
        }
    }
}
