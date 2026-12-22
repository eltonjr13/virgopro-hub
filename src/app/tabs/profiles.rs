use std::path::PathBuf;

use eframe::egui::{self, RichText};

use crate::app::theme::{
    card_frame, pill_badge, primary_button, section_header, sub_card_frame, ACCENT, ACCENT_AMBER,
    ACCENT_EMERALD, ACCENT_VIOLET, ACCENT_VIOLET_SOFT, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::app::VirgoProApp;
use crate::profiles::{generate_id, normalize_exe_name, AppConfig, AutoSwitchRule};

impl VirgoProApp {
    pub(in crate::app) fn render_profiles_tab(&mut self, ui: &mut egui::Ui) {
        ui.columns(2, |cols| {
            // Left: Unlimited local profiles
            card_frame().show(&mut cols[0], |ui| {
                ui.horizontal_wrapped(|ui| {
                    section_header(
                        ui,
                        "Perfis salvos",
                        "Salve os ajustes atuais dos dispositivos.",
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                        pill_badge(
                            ui,
                            &format!("{} perfis", self.config.profiles.len()),
                            ACCENT,
                        );
                    });
                });

                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.new_profile_name)
                            .hint_text("Nome do perfil")
                            .desired_width(200.0),
                    );
                    if primary_button(ui, true, "Salvar perfil").clicked() {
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

                            sub_card_frame(is_active).show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new(&prof.name)
                                            .strong()
                                            .color(TEXT_PRIMARY),
                                    );
                                    if is_active {
                                        pill_badge(ui, "ATIVO", ACCENT_EMERALD);
                                    }
                                    if is_default {
                                        pill_badge(ui, "PADRÃO", ACCENT_AMBER);
                                    }
                                    if let Some(ref mc) = prof.mouse_config {
                                        pill_badge(
                                            ui,
                                            &format!("{} DPI", mc.active_dpi()),
                                            ACCENT,
                                        );
                                    }
                                    if let Some(ref aud) = prof.audio {
                                        if aud.apply_on_switch {
                                            pill_badge(
                                                ui,
                                                &format!("{:.0}%", aud.output_volume_percent),
                                                ACCENT_VIOLET,
                                            );
                                        }
                                    }

                                });
                                ui.horizontal_wrapped(|ui| {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui
                                                .small_button("Excluir")
                                                .on_hover_text("Excluir perfil")
                                                .clicked()
                                            {
                                                action_delete = Some(prof.id.clone());
                                            }
                                            if !is_default
                                                && ui
                                                    .small_button("Padrão")
                                                    .on_hover_text("Definir como padrão (fallback)")
                                                    .clicked()
                                            {
                                                action_set_default = Some(prof.id.clone());
                                            }
                                            if ui
                                                .small_button("Atualizar")
                                                .on_hover_text("Sobrescrever com o estado atual (Teclado + Mouse + Áudio)")
                                                .clicked()
                                            {
                                                action_overwrite = Some(prof.id.clone());
                                            }
                                            if ui.small_button("Aplicar").clicked() {
                                                action_apply = Some(prof.id.clone());
                                            }
                                        },
                                    );
                                });
                            });
                            ui.add_space(5.0);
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
                    let m_cfg = if self.mouse_connected {
                        Some(self.mouse_config.clone())
                    } else {
                        None
                    };
                    let m_btns = if self.mouse_connected {
                        Some(self.mouse_buttons.to_vec())
                    } else {
                        None
                    };
                    let aud = Some(self.audio_profile_edit.clone());
                    if let Some(p) = self.config.find_profile_mut(&id) {
                        p.general = general;
                        p.key_travels = travels;
                        p.custom_rgb = rgb;
                        p.keymap = km;
                        p.advanced_keys = adv;
                        if m_cfg.is_some() {
                            p.mouse_config = m_cfg;
                            p.mouse_buttons = m_btns;
                        }
                        p.audio = aud;
                        let name = p.name.clone();
                        self.save_config_and_sync();
                        self.set_toast(
                            true,
                            format!("Perfil '{}' atualizado (Teclado + Mouse + Áudio)!", name),
                        );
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
                ui.label(RichText::new("Arquivo JSON").strong().size(12.5));
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.import_export_path)
                            .hint_text(r"C:\caminho\perfil.json")
                            .desired_width(169.0),
                    );
                    if ui.small_button("Exportar ativo").clicked() {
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
            card_frame().show(&mut cols[1], |ui| {
                ui.horizontal_wrapped(|ui| {
                    section_header(
                        ui,
                        "Troca por aplicativo",
                        "Ative um perfil quando o app estiver em foco.",
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                        let mut en = self.config.auto_switch_enabled;
                        if ui.checkbox(&mut en, "Ativo").changed() {
                            self.config.auto_switch_enabled = en;
                            self.save_config_and_sync();
                        }
                    });
                });

                if let Some(ref fg) = self.current_foreground_app {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Em foco:").size(12.0).color(TEXT_MUTED));
                        pill_badge(ui, &fg.exe_name, ACCENT);
                    });
                }

                if !self.recent_apps.is_empty() {
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Detectados:").size(11.5).color(TEXT_MUTED));
                        for app_exe in self.recent_apps.iter().take(6) {
                            if ui.small_button(app_exe).clicked() {
                                self.new_rule_exe = app_exe.clone();
                            }
                        }
                    });
                }

                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.new_rule_exe)
                            .hint_text("Aplicativo.exe")
                            .desired_width(125.0),
                    );

                    if self.config.find_profile(&self.new_rule_profile_id).is_none() {
                        self.new_rule_profile_id.clear();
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
                        .selected_text(sel_name).truncate()
                        .width(120.0)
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
                    if primary_button(ui, can_add, "Vincular").clicked() {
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
                            sub_card_frame(false).show(ui, |ui| {
                                ui.label(
                                    RichText::new("Selecione um aplicativo detectado ou digite o nome do executável, como cs2.exe.")
                                        .color(TEXT_MUTED),
                                );
                            });
                        }
                        let profiles_snapshot = self.config.profiles.clone();
                        for rule in &mut self.config.rules {
                            sub_card_frame(false).show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    if ui.checkbox(&mut rule.enabled, "").changed() {
                                        rules_changed = true;
                                    }
                                    ui.label(RichText::new(&rule.exe_name).monospace().strong());
                                    ui.label(RichText::new("→").color(TEXT_MUTED));
                                    let p_name = profiles_snapshot
                                        .iter()
                                        .find(|p| p.id == rule.profile_id)
                                        .map(|p| p.name.as_str())
                                        .unwrap_or("?");
                                    pill_badge(ui, p_name, ACCENT_VIOLET_SOFT);
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.small_button("Excluir").clicked() {
                                                remove_rule = Some(rule.id.clone());
                                            }
                                        },
                                    );
                                });
                            });
                            ui.add_space(4.0);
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
