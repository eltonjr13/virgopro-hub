use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke};

use crate::app::worker::WorkerCmd;
use crate::app::VirgoProApp;
use crate::profiles::AppConfig;

impl VirgoProApp {
    pub(in crate::app) fn render_system_tab(&mut self, ui: &mut egui::Ui) {
        ui.columns(2, |cols| {
            egui::Frame::new()
                .fill(Color32::from_rgb(18, 22, 34))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 70)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .show(&mut cols[0], |ui| {
                    ui.heading("Configurações do Teclado & App");
                    ui.add_space(6.0);

                    let mut kb_changed = false;
                    ui.add_enabled_ui(self.connected, |ui| {
                        let mut win_lock = self.general.win_lock();
                        if ui
                            .checkbox(&mut win_lock, "Bloquear tecla Windows (Win Lock)")
                            .changed()
                        {
                            self.general.set_win_lock(win_lock);
                            kb_changed = true;
                        }

                        let mut nkro = self.general.nkro();
                        if ui
                            .checkbox(
                                &mut nkro,
                                "N-Key Rollover completo (Anti-Ghosting global)",
                            )
                            .changed()
                        {
                            self.general.set_nkro(nkro);
                            kb_changed = true;
                        }

                        ui.add_space(6.0);
                        let mut mins = self.general.wired_backlight_timeout_min();
                        if ui
                            .add(
                                egui::Slider::new(&mut mins, 0..=120)
                                    .text("Desligar LEDs por inatividade (min, 0=nunca)"),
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
                            "Ao fechar a janela, minimizar para a bandeja do sistema (mantém Auto-Switch rodando)",
                        )
                        .changed()
                    {
                        self.config.minimize_to_tray_on_close = min_tray;
                        self.save_config_and_sync();
                    }
                });

            egui::Frame::new()
                .fill(Color32::from_rgb(18, 22, 34))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 70)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .show(&mut cols[1], |ui| {
                    ui.heading("Diagnóstico do Hardware");
                    ui.add_space(6.0);

                    let d = &self.device_info;
                    egui::Grid::new("diag_grid").striped(true).show(ui, |ui| {
                        ui.label("Modelo:");
                        ui.label("Pichau Virgo Pro Magnetic (VID 0x28E9 / PID 0x31CB)");
                        ui.end_row();
                        ui.label("Interface HID:");
                        ui.label(&self.interface_label);
                        ui.end_row();
                        ui.label("Firmware:");
                        ui.label(&d.firmware_version);
                        ui.end_row();
                        ui.label("Teclas / Matriz:");
                        ui.label(format!(
                            "{} teclas ({} bytes travel, {} bytes keymap)",
                            d.key_size, d.key_travel_size, d.key_rect_size
                        ));
                        ui.end_row();
                        ui.label("Precisão Hall:");
                        ui.label(format!(
                            "{:.3} mm (curso máx {:.2} mm, atuação {:.2}–{:.2} mm)",
                            d.key_step_mm,
                            d.max_travel_mm(),
                            d.pr_min_mm(),
                            d.pr_max_mm()
                        ));
                        ui.end_row();
                        ui.label("Arquivo de Config:");
                        ui.label(AppConfig::config_path().display().to_string());
                        ui.end_row();
                    });
                });
        });
    }
}
