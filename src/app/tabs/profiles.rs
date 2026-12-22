use std::path::PathBuf;

use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke};

use crate::app::VirgoProApp;
use crate::profiles::{generate_id, normalize_exe_name, AppConfig, AutoSwitchRule};

impl VirgoProApp {
    pub(in crate::app) fn render_profiles_tab(&mut self, ui: &mut egui::Ui) {
        ui.columns(2, |cols| {
            // Left: Unlimited local profiles
            egui::Frame::new()
                .fill(Color32::from_rgb(18, 22, 34))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 70)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .show(&mut cols[0], |ui| {
                    ui.heading(format!("Perfis Locais ({})", self.config.profiles.len()));
                    ui.add_space(6.0);

                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.new_profile_name)
                                .hint_text("Nome do novo perfil (ex: CS2, Valorant, Trabalho)")
                                .desired_width(250.0),
                        );
                        if ui.button("➕ Salvar Estado Atual").clicked() {
                            let name = std::mem::take(&mut self.new_profile_name);
                            self.capture_current_as_profile(name);
                        }
                    });

                    ui.add_space(8.0);
                    let mut action_apply: Option<String> = None;
                    let mut action_overwrite: Option<String> = None;
                    let mut action_set_default: Option<String> = None;
                    let mut action_delete: Option<String> = None;

                    egui::ScrollArea::vertical()
                        .id_salt("profiles_scroll")
                        .max_height(240.0)
                        .show(ui, |ui| {
                            for prof in &self.config.profiles {
                                let is_active =
                                    self.config.active_profile_id.as_deref() == Some(&prof.id);
                                let is_default =
                                    self.config.default_profile_id.as_deref() == Some(&prof.id);

                                egui::Frame::new()
                                    .fill(if is_active {
                                        Color32::from_rgb(24, 38, 56)
                                    } else {
                                        Color32::from_rgb(22, 27, 40)
                                    })
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(Margin::same(8))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            let title = if is_default {
                                                format!("⭐ {}", prof.name)
                                            } else {
                                                prof.name.clone()
                                            };
                                            ui.label(RichText::new(title).strong());
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui
                                                        .small_button("🗑")
                                                        .on_hover_text("Excluir perfil")
                                                        .clicked()
                                                    {
                                                        action_delete = Some(prof.id.clone());
                                                    }
                                                    if !is_default
                                                        && ui
                                                            .small_button("⭐ Padrão")
                                                            .on_hover_text("Usar quando nenhum jogo/app estiver em foco")
                                                            .clicked()
                                                    {
                                                        action_set_default = Some(prof.id.clone());
                                                    }
                                                    if ui
                                                        .small_button("💾 Atualizar")
                                                        .on_hover_text("Sobrescrever com o estado atual do teclado")
                                                        .clicked()
                                                    {
                                                        action_overwrite = Some(prof.id.clone());
                                                    }
                                                    if ui
                                                        .add_enabled(
                                                            self.connected,
                                                            egui::Button::new("▶ Aplicar").small(),
                                                        )
                                                        .clicked()
                                                    {
                                                        action_apply = Some(prof.id.clone());
                                                    }
                                                },
                                            );
                                        });
                                    });
                                ui.add_space(4.0);
                            }
                        });

                    if let Some(id) = action_apply {
                        self.apply_profile_by_id(&id);
                    }
                    if let Some(id) = action_overwrite {
                        let general = self.general.clone();
                        let travels = self.key_travels.clone();
                        let rgb = self.custom_rgb.clone();
                        let km = if self.keymap.is_empty() {
                            None
                        } else {
                            Some(self.keymap.clone())
                        };
                        let adv = if self.advanced_keys.is_empty() {
                            None
                        } else {
                            Some(self.advanced_keys.clone())
                        };
                        if let Some(p) = self.config.find_profile_mut(&id) {
                            p.general = general;
                            p.key_travels = travels;
                            p.custom_rgb = rgb;
                            p.keymap = km;
                            p.advanced_keys = adv;
                            let name = p.name.clone();
                            self.save_config_and_sync();
                            self.set_toast(true, format!("Perfil '{}' atualizado!", name));
                        }
                    }
                    if let Some(id) = action_set_default {
                        self.config.default_profile_id = Some(id);
                        self.save_config_and_sync();
                        self.set_toast(true, "Perfil padrão (fallback) atualizado!");
                    }
                    if let Some(id) = action_delete {
                        self.config.profiles.retain(|p| p.id != id);
                        self.config.rules.retain(|r| r.profile_id != id);
                        if self.config.active_profile_id.as_deref() == Some(&id) {
                            self.config.active_profile_id = None;
                        }
                        if self.config.default_profile_id.as_deref() == Some(&id) {
                            self.config.default_profile_id =
                                self.config.profiles.first().map(|p| p.id.clone());
                        }
                        self.save_config_and_sync();
                    }

                    ui.separator();
                    ui.label(RichText::new("Importar / Exportar JSON").strong());
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.import_export_path)
                                .hint_text(r"C:\caminho\perfil.json")
                                .desired_width(210.0),
                        );
                        if ui.small_button("Exportar Ativo").clicked() {
                            let path = PathBuf::from(self.import_export_path.trim());
                            if let Some(prof) = self
                                .config
                                .active_profile_id
                                .as_deref()
                                .and_then(|id| self.config.find_profile(id))
                            {
                                match AppConfig::export_profile(prof, &path) {
                                    Ok(()) => self.set_toast(true, "Perfil exportado com sucesso!"),
                                    Err(e) => self.set_toast(false, e),
                                }
                            }
                        }
                        if ui.small_button("Importar").clicked() {
                            let path = PathBuf::from(self.import_export_path.trim());
                            match AppConfig::import_profile(&path) {
                                Ok(prof) => {
                                    let name = prof.name.clone();
                                    self.config.profiles.push(prof);
                                    self.save_config_and_sync();
                                    self.set_toast(true, format!("Perfil '{}' importado!", name));
                                }
                                Err(e) => self.set_toast(false, e),
                            }
                        }
                    });
                });

            // Right: Auto-Switch Rules by Game / Active Window
            egui::Frame::new()
                .fill(Color32::from_rgb(18, 22, 34))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 70)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .show(&mut cols[1], |ui| {
                    ui.horizontal(|ui| {
                        ui.heading("Auto-Switch por Jogo / App");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let mut en = self.config.auto_switch_enabled;
                            if ui.checkbox(&mut en, "Ativado").changed() {
                                self.config.auto_switch_enabled = en;
                                self.save_config_and_sync();
                            }
                        });
                    });

                    // Live foreground app detector
                    if let Some(ref fg) = self.current_foreground_app {
                        ui.label(
                            RichText::new(format!("Janela em foco agora: {}", fg.exe_name))
                                .color(Color32::from_rgb(56, 217, 245))
                                .size(12.5),
                        );
                    }

                    if !self.recent_apps.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("Apps recentes:").weak().size(11.5));
                            for app_exe in self.recent_apps.iter().take(6) {
                                if ui.small_button(app_exe).clicked() {
                                    self.new_rule_exe = app_exe.clone();
                                }
                            }
                        });
                    }

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.new_rule_exe)
                                .hint_text("Executável (ex: cs2.exe)")
                                .desired_width(160.0),
                        );

                        if self.new_rule_profile_id.is_empty() {
                            if let Some(first) = self.config.profiles.first() {
                                self.new_rule_profile_id = first.id.clone();
                            }
                        }
                        let sel_name = self
                            .config
                            .find_profile(&self.new_rule_profile_id)
                            .map(|p| p.name.clone())
                            .unwrap_or_else(|| "Perfil".to_string());
                        egui::ComboBox::from_id_salt("new_rule_prof_combo")
                            .selected_text(sel_name)
                            .width(130.0)
                            .show_ui(ui, |ui| {
                                for p in &self.config.profiles {
                                    ui.selectable_value(
                                        &mut self.new_rule_profile_id,
                                        p.id.clone(),
                                        &p.name,
                                    );
                                }
                            });

                        let can_add = !self.new_rule_exe.trim().is_empty()
                            && !self.new_rule_profile_id.is_empty();
                        if ui
                            .add_enabled(can_add, egui::Button::new("➕ Regra"))
                            .clicked()
                        {
                            let exe = normalize_exe_name(&self.new_rule_exe);
                            self.config
                                .rules
                                .retain(|r| normalize_exe_name(&r.exe_name) != exe);
                            self.config.rules.push(AutoSwitchRule {
                                id: generate_id("rule"),
                                exe_name: exe,
                                profile_id: self.new_rule_profile_id.clone(),
                                enabled: true,
                            });
                            self.new_rule_exe.clear();
                            self.save_config_and_sync();
                            self.set_toast(true, "Regra de Auto-Switch adicionada!");
                        }
                    });

                    ui.add_space(8.0);
                    let mut rules_changed = false;
                    let mut remove_rule: Option<String> = None;

                    egui::ScrollArea::vertical()
                        .id_salt("rules_scroll")
                        .max_height(210.0)
                        .show(ui, |ui| {
                            if self.config.rules.is_empty() {
                                ui.label(
                                    RichText::new("Nenhuma regra configurada. Clique em um app recente acima ou digite o .exe de um jogo (ex: cs2.exe, valorant-win64-shipping.exe) e vincule a um perfil.")
                                        .weak(),
                                );
                            }
                            let profiles_snapshot = self.config.profiles.clone();
                            for rule in &mut self.config.rules {
                                ui.horizontal(|ui| {
                                    if ui.checkbox(&mut rule.enabled, "").changed() {
                                        rules_changed = true;
                                    }
                                    ui.label(RichText::new(&rule.exe_name).monospace().strong());
                                    ui.label("→");
                                    let p_name = profiles_snapshot
                                        .iter()
                                        .find(|p| p.id == rule.profile_id)
                                        .map(|p| p.name.as_str())
                                        .unwrap_or("?");
                                    ui.label(
                                        RichText::new(p_name)
                                            .color(Color32::from_rgb(192, 132, 252)),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.small_button("🗑").clicked() {
                                                remove_rule = Some(rule.id.clone());
                                            }
                                        },
                                    );
                                });
                                ui.separator();
                            }
                        });

                    if let Some(rm) = remove_rule {
                        self.config.rules.retain(|r| r.id != rm);
                        rules_changed = true;
                    }
                    if rules_changed {
                        self.save_config_and_sync();
                    }
                });
        });
    }
}
