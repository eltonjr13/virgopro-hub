use eframe::egui::{self, RichText};

use crate::app::theme::{
    card_frame, pill_badge, section_header, ACCENT, ACCENT_EMERALD, TEXT_MUTED, TEXT_PRIMARY,
    TEXT_SECONDARY,
};
use crate::app::worker::WorkerCmd;
use crate::app::VirgoProApp;
use crate::profiles::AppConfig;

impl VirgoProApp {
    pub(in crate::app) fn render_system_tab(&mut self, ui: &mut egui::Ui) {
        ui.columns(2, |cols| {
            card_frame().show(&mut cols[0], |ui| {
                section_header(
                    ui,
                    "Preferências",
                    "Teclado e bandeja do Windows",
                );

                let mut kb_changed = false;
                ui.add_enabled_ui(self.connected, |ui| {
                    let mut win_lock = self.general.win_lock();
                    if ui
                        .checkbox(&mut win_lock, "Bloquear a tecla Windows")
                        .changed()
                    {
                        self.general.set_win_lock(win_lock);
                        kb_changed = true;
                    }

                    let mut nkro = self.general.nkro();
                    if ui
                        .checkbox(
                            &mut nkro,
                            "Reconhecer teclas simultâneas (NKRO)",
                        )
                        .changed()
                    {
                        self.general.set_nkro(nkro);
                        kb_changed = true;
                    }

                    ui.add_space(6.0);
                    ui.label("Apagar luzes após inatividade (0 mantém acesas)");
                    let mut mins = self.general.wired_backlight_timeout_min();
                    if ui
                        .add(
                            egui::Slider::new(&mut mins, 0..=120)
                                .suffix(" min"),
                        )
                        .changed()
                    {
                        self.general.set_wired_backlight_timeout_min(mins);
                        kb_changed = true;
                    }
                });
                if kb_changed {
                    let _ = self
                        .cmd_tx
                        .send(WorkerCmd::WriteGeneral(self.general.clone()));
                }

                ui.separator();
                let mut min_tray = self.config.minimize_to_tray_on_close;
                if ui
                    .checkbox(
                        &mut min_tray,
                        "Manter o app na bandeja ao fechar",
                    )
                    .changed()
                {
                    self.config.minimize_to_tray_on_close = min_tray;
                    self.save_config_and_sync();
                }
            });

            card_frame().show(&mut cols[1], |ui| {
                ui.horizontal(|ui| {
                    section_header(
                        ui,
                        "Diagnóstico",
                        "Dados dos dispositivos",
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                        if self.connected {
                            pill_badge(ui, "ONLINE", ACCENT_EMERALD);
                        }
                    });
                });

                let d = &self.device_info;
                egui::Grid::new("diag_grid")
                    .max_col_width((ui.available_width()-125.).max(100.))
                    .striped(true)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        if self.connected {
                        ui.label(RichText::new("Modelo").color(TEXT_MUTED));
                        ui.label(
                            RichText::new("Pichau Virgo Pro Magnetic (0x28E9 / 0x31CB)")
                                .color(TEXT_PRIMARY)
                                .strong(),
                        );
                        ui.end_row();

                        ui.label(RichText::new("Interface HID").color(TEXT_MUTED));
                        ui.label(RichText::new(&self.interface_label).monospace().color(ACCENT));
                        ui.end_row();

                        ui.label(RichText::new("Firmware").color(TEXT_MUTED));
                        ui.label(RichText::new(format!("v{}", d.firmware_version)).monospace());
                        ui.end_row();

                        ui.label(RichText::new("Matriz & Memória").color(TEXT_MUTED));
                        ui.label(
                            RichText::new(format!(
                                "{} teclas · {} B travel · {} B keymap · {} B adv",
                                d.key_size,
                                d.key_travel_size,
                                d.key_rect_size,
                                d.advanced_key_storage_size
                            ))
                            .color(TEXT_SECONDARY),
                        );
                        ui.end_row();

                        ui.label(RichText::new("Sensor Hall").color(TEXT_MUTED));
                        ui.label(
                            RichText::new(format!(
                                "Passo {:.2} mm · máx {:.2} mm · atuação {:.2}–{:.2} mm",
                                d.key_step_mm,
                                d.max_travel_mm(),
                                d.pr_min_mm(),
                                d.pr_max_mm()
                            ))
                            .color(TEXT_SECONDARY),
                        );
                        ui.end_row();

                        } else {ui.label("Teclado");ui.label(&self.connection_status);ui.end_row();}
                        ui.label(RichText::new("Mouse HID").color(TEXT_MUTED));
                        ui.label(
                            RichText::new(if self.mouse_connected {
                                format!(
                                    "{} · {} · FW v{} ({} DPI)",
                                    self.mouse_info.product_string,
                                    self.mouse_info.connection_mode,
                                    self.mouse_info.firmware_version,
                                    self.mouse_config.active_dpi()
                                )
                            } else {
                                self.mouse_status.clone()
                            })
                            .color(TEXT_SECONDARY),
                        );
                        ui.end_row();

                        ui.label(RichText::new("Áudio L80").color(TEXT_MUTED));
                        let l80_info = self
                            .audio_snapshot
                            .render_endpoints
                            .iter()
                            .find(|e| e.is_l80)
                            .map(|e| {
                                format!(
                                    "{} ({} kHz / {}b · HW: {:?})",
                                    e.name,
                                    e.sample_rate_hz / 1000,
                                    e.bits_per_sample,
                                    e.hardware_controls
                                )
                            })
                            .unwrap_or_else(|| "Fone L80 não detectado".to_string());
                        ui.label(RichText::new(l80_info).color(TEXT_SECONDARY));
                        ui.end_row();

                        ui.label(RichText::new("Config Local").color(TEXT_MUTED));
                        ui.label(
                            RichText::new(AppConfig::config_path().display().to_string())
                                .size(11.0)
                                .monospace()
                                .color(TEXT_MUTED),
                        );
                        ui.end_row();
                    });
            });
        });
    }
}
