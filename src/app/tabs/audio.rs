use eframe::egui::{self, Color32, CornerRadius, Rect, RichText, Sense, Vec2};

use crate::app::theme::{
    card_frame, pill_badge, primary_button, section_header, sub_card_frame, ACCENT_AMBER,
    ACCENT_CYAN, ACCENT_EMERALD, ACCENT_ROSE, ACCENT_VIOLET, BG_SURFACE_ALT, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_SECONDARY,
};
use crate::app::worker::WorkerCmd;
use crate::app::VirgoProApp;
use crate::audio_engine::AudioEndpointSnapshot;

impl VirgoProApp {
    pub(in crate::app) fn render_audio_tab(&mut self, ui: &mut egui::Ui) {
        // Header strip with Refresh + L80 hardware capability note
        card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Central de Áudio — Fone L80 & Microfones")
                                .size(17.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        let has_l80 = self
                            .audio_snapshot
                            .render_endpoints
                            .iter()
                            .any(|e| e.is_l80);
                        if has_l80 {
                            pill_badge(ui, "L80 2.4 GHz DETECTADO", ACCENT_EMERALD);
                        } else {
                            pill_badge(ui, "L80 OFFLINE", ACCENT_AMBER);
                        }
                        pill_badge(ui, "WASAPI CORE AUDIO", ACCENT_CYAN);
                    });
                    ui.label(
                        RichText::new("Controle nativo de volume, balanço estéreo L/R, Hardware AGC (L80), VU meters ao vivo e mixer por aplicativo.")
                            .size(11.5)
                            .color(TEXT_MUTED),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("↻ Atualizar Áudio").clicked() {
                        let _ = self.cmd_tx.send(WorkerCmd::AudioRefresh);
                    }
                });
            });
        });

        ui.add_space(12.0);

        // Render & Capture columns
        let renders = self.audio_snapshot.render_endpoints.clone();
        let captures = self.audio_snapshot.capture_endpoints.clone();

        ui.columns(2, |cols| {
            // === LEFT: OUTPUTS (L80 + FxSound + Others) ===
            card_frame().show(&mut cols[0], |ui| {
                section_header(
                    ui,
                    "Saídas de Áudio (Fone L80 & Sistema)",
                    "Volume mestre, mudo instantâneo, balanço L/R estéreo e controle de Hardware AGC",
                );

                if renders.is_empty() {
                    ui.label(RichText::new("Nenhuma saída de áudio ativa detectada.").color(TEXT_MUTED));
                }

                for ep in &renders {
                    self.render_endpoint_card(ui, ep);
                    ui.add_space(6.0);
                }

                ui.add_space(4.0);
                ui.label(
                    RichText::new("ℹ Nota técnica L80 2.4 GHz: o dongle Jieli (VID 0x4C4A) expõe UAC 1.0 + Hardware AGC, sem canal HID de porcentagem de bateria no modo 2.4 GHz.")
                        .size(10.5)
                        .color(TEXT_MUTED),
                );
            });

            // === RIGHT: MICROPHONES + PER-PROFILE AUDIO AUTOMATION ===
            cols[1].vertical(|ui| {
                card_frame().show(ui, |ui| {
                    section_header(
                        ui,
                        "Microfones (L80 & Noisy Cube 01)",
                        "Ganho de entrada, mute rápido, medidor de voz ao vivo e Hardware AGC",
                    );
                    if captures.is_empty() {
                        ui.label(
                            RichText::new("Nenhum microfone ativo detectado.").color(TEXT_MUTED),
                        );
                    }
                    for ep in &captures {
                        self.render_endpoint_card(ui, ep);
                        ui.add_space(6.0);
                    }
                });

                ui.add_space(12.0);

                // Per-Profile Audio Automation Card
                card_frame().show(ui, |ui| {
                    section_header(
                        ui,
                        "Automação de Áudio nos Perfis",
                        "Salve volumes/balanço/mute desejados junto com o perfil (aplicados no Auto-Switch!)",
                    );

                    ui.horizontal(|ui| {
                        ui.checkbox(
                            &mut self.audio_profile_edit.apply_on_switch,
                            "Aplicar áudio automaticamente ao trocar de perfil",
                        );
                    });

                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label("Saída alvo:");
                        ui.add(
                            egui::TextEdit::singleline(
                                &mut self.audio_profile_edit.target_render_name,
                            )
                            .desired_width(130.0)
                            .hint_text("L80"),
                        );
                        ui.label("Mic alvo:");
                        ui.add(
                            egui::TextEdit::singleline(
                                &mut self.audio_profile_edit.target_capture_name,
                            )
                            .desired_width(130.0)
                            .hint_text("Noisy Cube / L80"),
                        );
                    });

                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label("Volume Saída:");
                        ui.add(
                            egui::Slider::new(
                                &mut self.audio_profile_edit.output_volume_percent,
                                0.0..=100.0,
                            )
                            .fixed_decimals(0)
                            .suffix("%"),
                        );
                        ui.checkbox(&mut self.audio_profile_edit.output_muted, "Mudo");
                    });

                    ui.horizontal(|ui| {
                        ui.label("Balanço L/R:");
                        ui.add(
                            egui::Slider::new(&mut self.audio_profile_edit.balance, -1.0..=1.0)
                                .fixed_decimals(2),
                        );
                        if ui.small_button("Centro").clicked() {
                            self.audio_profile_edit.balance = 0.0;
                        }
                    });

                    ui.horizontal(|ui| {
                        ui.label("Volume Mic:");
                        ui.add(
                            egui::Slider::new(
                                &mut self.audio_profile_edit.mic_volume_percent,
                                0.0..=100.0,
                            )
                            .fixed_decimals(0)
                            .suffix("%"),
                        );
                        ui.checkbox(&mut self.audio_profile_edit.mic_muted, "Mudo");
                    });

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button("📥 Capturar Níveis Atuais do Windows").clicked() {
                            if let Some(ep) = renders
                                .iter()
                                .find(|e| e.is_l80)
                                .or_else(|| renders.iter().find(|e| e.is_default))
                            {
                                self.audio_profile_edit.target_render_name = if ep.is_l80 {
                                    "L80".to_string()
                                } else {
                                    ep.name.clone()
                                };
                                self.audio_profile_edit.output_volume_percent =
                                    ep.volume_percent.round();
                                self.audio_profile_edit.output_muted = ep.muted;
                                self.audio_profile_edit.balance = compute_balance(ep);
                            }
                            if let Some(mic) = captures
                                .iter()
                                .find(|e| e.is_default)
                                .or_else(|| captures.first())
                            {
                                self.audio_profile_edit.target_capture_name = mic.name.clone();
                                self.audio_profile_edit.mic_volume_percent =
                                    mic.volume_percent.round();
                                self.audio_profile_edit.mic_muted = mic.muted;
                            }
                            self.set_toast(
                                true,
                                "Níveis atuais capturados! Salve ou sobrescreva um perfil na aba Perfis.",
                            );
                        }
                        if primary_button(ui, true, "▶ Testar Agora").clicked() {
                            let mut test_cfg = self.audio_profile_edit.clone();
                            test_cfg.apply_on_switch = true;
                            // Apply immediately via endpoints
                            let r_needle = test_cfg.target_render_name.to_ascii_lowercase();
                            if let Some(r) = renders
                                .iter()
                                .find(|e| e.name.to_ascii_lowercase().contains(&r_needle))
                            {
                                let _ = self.cmd_tx.send(WorkerCmd::AudioSetEndpointVolume {
                                    id: r.id.clone(),
                                    percent: test_cfg.output_volume_percent,
                                });
                                let _ = self.cmd_tx.send(WorkerCmd::AudioSetEndpointMute {
                                    id: r.id.clone(),
                                    muted: test_cfg.output_muted,
                                });
                                let _ = self.cmd_tx.send(WorkerCmd::AudioSetEndpointBalance {
                                    id: r.id.clone(),
                                    balance: test_cfg.balance,
                                });
                            }
                            let c_needle = test_cfg.target_capture_name.to_ascii_lowercase();
                            if let Some(c) = captures
                                .iter()
                                .find(|e| e.name.to_ascii_lowercase().contains(&c_needle))
                            {
                                let _ = self.cmd_tx.send(WorkerCmd::AudioSetEndpointVolume {
                                    id: c.id.clone(),
                                    percent: test_cfg.mic_volume_percent,
                                });
                                let _ = self.cmd_tx.send(WorkerCmd::AudioSetEndpointMute {
                                    id: c.id.clone(),
                                    muted: test_cfg.mic_muted,
                                });
                            }
                        }
                    });
                });
            });
        });

        ui.add_space(12.0);

        // === BOTTOM FULL-WIDTH CARD: PER-APP WASAPI MIXER ===
        let sessions = self.audio_snapshot.active_sessions.clone();
        card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                section_header(
                    ui,
                    "Mixer por Aplicativo (Jogos, Discord, Navegador, Música)",
                    "Controle individual de volume e mute em tempo real de cada programa com áudio ativo no Windows",
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    pill_badge(
                        ui,
                        &format!("{} sessões", sessions.len()),
                        ACCENT_VIOLET,
                    );
                });
            });

            if sessions.is_empty() {
                sub_card_frame(false).show(ui, |ui| {
                    ui.label(
                        RichText::new("Nenhum aplicativo tocando áudio no momento. Abra um jogo, Discord, Spotify ou navegador para controlar o volume individualmente aqui.")
                            .color(TEXT_MUTED),
                    );
                });
            } else {
                for s in &sessions {
                    sub_card_frame(s.peak_level > 0.02).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&s.name)
                                    .strong()
                                    .monospace()
                                    .color(TEXT_PRIMARY),
                            );
                            pill_badge(
                                ui,
                                &short_endpoint_label(&s.endpoint_name),
                                TEXT_SECONDARY,
                            );

                            let mute_txt = if s.muted { "🔇 Mudo" } else { "🔊 Som" };
                            if ui
                                .add(egui::Button::new(mute_txt).selected(s.muted).small())
                                .clicked()
                            {
                                let _ = self.cmd_tx.send(WorkerCmd::AudioSetSessionVolume {
                                    endpoint_id: s.endpoint_id.clone(),
                                    pid: s.pid,
                                    percent: s.volume_percent,
                                    muted: !s.muted,
                                });
                            }

                            let mut vol = s.volume_percent.round();
                            let slider = ui.add(
                                egui::Slider::new(&mut vol, 0.0..=100.0)
                                    .fixed_decimals(0)
                                    .suffix("%"),
                            );
                            if slider.changed() {
                                let _ = self.cmd_tx.send(WorkerCmd::AudioSetSessionVolume {
                                    endpoint_id: s.endpoint_id.clone(),
                                    pid: s.pid,
                                    percent: vol,
                                    muted: s.muted,
                                });
                            }
                        });
                        ui.add_space(3.0);
                        draw_vu_meter(ui, s.peak_level, 6.0);
                    });
                    ui.add_space(4.0);
                }
            }
        });
    }

    fn render_endpoint_card(&self, ui: &mut egui::Ui, ep: &AudioEndpointSnapshot) {
        sub_card_frame(ep.is_l80).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(&ep.name)
                        .strong()
                        .size(13.0)
                        .color(TEXT_PRIMARY),
                );
                if ep.is_l80 {
                    pill_badge(ui, "L80", ACCENT_CYAN);
                }
                if ep.is_default {
                    pill_badge(ui, "PADRÃO", ACCENT_EMERALD);
                }
                if ep.sample_rate_hz > 0 {
                    pill_badge(
                        ui,
                        &format!("{} kHz · {}b", ep.sample_rate_hz / 1000, ep.bits_per_sample),
                        TEXT_SECONDARY,
                    );
                }
            });

            ui.add_space(4.0);
            draw_vu_meter(ui, ep.peak_level, 7.0);
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                let mute_label = if ep.muted {
                    if ep.is_capture { "🎙 Mudo" } else { "🔇 Mudo" }
                } else if ep.is_capture {
                    "🎙 Ativo"
                } else {
                    "🔊 Ativo"
                };
                if ui
                    .add(egui::Button::new(mute_label).selected(ep.muted).small())
                    .clicked()
                {
                    let _ = self.cmd_tx.send(WorkerCmd::AudioSetEndpointMute {
                        id: ep.id.clone(),
                        muted: !ep.muted,
                    });
                }

                let mut vol = ep.volume_percent.round();
                let resp = ui.add(
                    egui::Slider::new(&mut vol, 0.0..=100.0)
                        .fixed_decimals(0)
                        .suffix("%"),
                );
                if resp.changed() {
                    let _ = self.cmd_tx.send(WorkerCmd::AudioSetEndpointVolume {
                        id: ep.id.clone(),
                        percent: vol,
                    });
                }

                if let Some(agc_on) = ep.hardware_agc {
                    let mut agc = agc_on;
                    if ui
                        .checkbox(&mut agc, "HW AGC")
                        .on_hover_text("Controle de Ganho Automático direto no hardware USB (IDeviceTopology)")
                        .changed()
                    {
                        let _ = self.cmd_tx.send(WorkerCmd::AudioSetEndpointAgc {
                            id: ep.id.clone(),
                            enabled: agc,
                        });
                    }
                }
            });

            // Stereo L/R balance control for render endpoints with >= 2 channels
            if !ep.is_capture && ep.channel_count >= 2 && (ep.is_l80 || ep.is_default) {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "Balanço L/R ({:.0}% / {:.0}%):",
                            ep.left_percent, ep.right_percent
                        ))
                        .size(11.5)
                        .color(TEXT_MUTED),
                    );
                    let mut bal = compute_balance(ep);
                    let r = ui.add(
                        egui::Slider::new(&mut bal, -1.0..=1.0)
                            .fixed_decimals(2)
                            .show_value(false),
                    );
                    if r.changed() {
                        let _ = self.cmd_tx.send(WorkerCmd::AudioSetEndpointBalance {
                            id: ep.id.clone(),
                            balance: bal,
                        });
                    }
                    if ui.small_button("Centro").clicked() {
                        let _ = self.cmd_tx.send(WorkerCmd::AudioSetEndpointBalance {
                            id: ep.id.clone(),
                            balance: 0.0,
                        });
                    }
                });
            }
        });
    }
}

fn compute_balance(ep: &AudioEndpointSnapshot) -> f32 {
    let max_ch = ep.left_percent.max(ep.right_percent);
    if max_ch < 1.0 {
        0.0
    } else if ep.left_percent >= ep.right_percent {
        -(1.0 - ep.right_percent / max_ch)
    } else {
        1.0 - ep.left_percent / max_ch
    }
}

fn short_endpoint_label(name: &str) -> String {
    if name.to_ascii_lowercase().contains("l80") {
        "L80".to_string()
    } else if name.to_ascii_lowercase().contains("fxsound") {
        "FxSound".to_string()
    } else if name.len() > 18 {
        format!("{}…", &name[..17])
    } else {
        name.to_string()
    }
}

fn draw_vu_meter(ui: &mut egui::Ui, peak: f32, height: f32) {
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, CornerRadius::same(3), BG_SURFACE_ALT);

    let level = peak.clamp(0.0, 1.0);
    if level > 0.003 {
        let fill_w = rect.width() * level;
        let fill_col = if level > 0.85 {
            ACCENT_ROSE
        } else if level > 0.60 {
            ACCENT_AMBER
        } else {
            ACCENT_EMERALD
        };
        let fill_rect = Rect::from_min_max(
            rect.min,
            egui::pos2(rect.min.x + fill_w, rect.max.y),
        );
        p.rect_filled(fill_rect, CornerRadius::same(3), fill_col);
    }
}
