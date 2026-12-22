use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke};

use crate::app::worker::WorkerCmd;
use crate::app::VirgoProApp;
use crate::layout::{find_key, key_label, VIRGOPRO_KEYS};
use crate::protocol::{
    encode_advanced_keys, parse_advanced_keys, AdvancedKeyEntry, RapidShiftBinding, SocdBinding,
    SocdPriority,
};

impl VirgoProApp {
    pub(in crate::app) fn render_socd_tab(&mut self, ui: &mut egui::Ui) {
        let entries = parse_advanced_keys(&self.keymap, &self.advanced_keys);

        ui.columns(2, |cols| {
            // Left: Create SOCD / Rapid Shift
            egui::Frame::new()
                .fill(Color32::from_rgb(18, 22, 34))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 70)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .show(&mut cols[0], |ui| {
                    ui.heading("Novo Par SOCD (Snap Tap) / Rapid Shift");
                    ui.add_space(6.0);

                    ui.horizontal(|ui| {
                        ui.radio_value(&mut self.socd_is_rs, false, "SOCD (Snappy Tappy)");
                        ui.radio_value(
                            &mut self.socd_is_rs,
                            true,
                            "Rapid Shift (mais funda vence)",
                        );
                    });
                    ui.add_space(6.0);

                    ui.horizontal(|ui| {
                        ui.label("Tecla 1:");
                        egui::ComboBox::from_id_salt("socd_k1")
                            .selected_text(key_label(self.socd_key1))
                            .show_ui(ui, |ui| {
                                for k in VIRGOPRO_KEYS {
                                    ui.selectable_value(&mut self.socd_key1, k.index, k.label);
                                }
                            });

                        ui.label("Tecla 2:");
                        egui::ComboBox::from_id_salt("socd_k2")
                            .selected_text(key_label(self.socd_key2))
                            .show_ui(ui, |ui| {
                                for k in VIRGOPRO_KEYS {
                                    ui.selectable_value(&mut self.socd_key2, k.index, k.label);
                                }
                            });
                    });

                    if !self.socd_is_rs {
                        ui.add_space(6.0);
                        ui.label("Prioridade SOCD:");
                        for p in [
                            SocdPriority::LastInput,
                            SocdPriority::Neutral,
                            SocdPriority::FirstKey,
                            SocdPriority::SecondKey,
                        ] {
                            ui.radio_value(&mut self.socd_priority, p, p.label());
                        }
                    }

                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        let can_save = self.connected
                            && !self.keymap.is_empty()
                            && self.socd_key1 != self.socd_key2;
                        if ui
                            .add_enabled(can_save, egui::Button::new("➕ Salvar no Teclado"))
                            .clicked()
                        {
                            self.add_socd_or_rs_binding(
                                entries.clone(),
                                self.socd_key1,
                                self.socd_key2,
                                self.socd_is_rs,
                                self.socd_priority,
                            );
                        }
                        if ui
                            .add_enabled(
                                self.connected && !self.keymap.is_empty(),
                                egui::Button::new("⚡ Preset Rápido: A + D (Snap Tap)"),
                            )
                            .clicked()
                        {
                            self.add_socd_or_rs_binding(
                                entries.clone(),
                                31, // A
                                33, // D
                                false,
                                SocdPriority::LastInput,
                            );
                        }
                    });
                });

            // Right: Active advanced bindings
            egui::Frame::new()
                .fill(Color32::from_rgb(18, 22, 34))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 70)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .show(&mut cols[1], |ui| {
                    ui.heading(format!("Teclas Avançadas Ativas ({})", entries.len()));
                    ui.add_space(6.0);

                    if entries.is_empty() {
                        ui.label(
                            RichText::new(
                                "Nenhuma tecla avançada (SOCD / RS / DKS / MT / TGL) configurada.",
                            )
                            .weak(),
                        );
                    } else {
                        let mut remove_idx: Option<usize> = None;
                        for (i, entry) in entries.iter().enumerate() {
                            ui.horizontal(|ui| {
                                let desc = match entry {
                                    AdvancedKeyEntry::Socd(s) => format!(
                                        "SOCD: {} + {}  ({})",
                                        key_label(s.key1_index),
                                        key_label(s.key2_index),
                                        s.priority.label()
                                    ),
                                    AdvancedKeyEntry::RapidShift(r) => format!(
                                        "Rapid Shift: {} + {}",
                                        key_label(r.key1_index),
                                        key_label(r.key2_index)
                                    ),
                                    AdvancedKeyEntry::Dks { key_index, .. } => {
                                        format!("DKS na tecla {}", key_label(*key_index))
                                    }
                                    AdvancedKeyEntry::ModTap { key_index, .. } => {
                                        format!("Mod Tap (MT) na tecla {}", key_label(*key_index))
                                    }
                                    AdvancedKeyEntry::Toggle { key_index, .. } => {
                                        format!("Toggle (TGL) na tecla {}", key_label(*key_index))
                                    }
                                };
                                ui.label(desc);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add_enabled(
                                                self.connected,
                                                egui::Button::new("🗑 Remover"),
                                            )
                                            .clicked()
                                        {
                                            remove_idx = Some(i);
                                        }
                                    },
                                );
                            });
                            ui.separator();
                        }

                        if let Some(rm) = remove_idx {
                            let mut next = entries;
                            next.remove(rm);
                            self.commit_advanced_keys(&next);
                        }
                    }
                });
        });
    }

    fn add_socd_or_rs_binding(
        &mut self,
        mut entries: Vec<AdvancedKeyEntry>,
        k1_idx: u8,
        k2_idx: u8,
        is_rs: bool,
        priority: SocdPriority,
    ) {
        let Some(k1) = find_key(k1_idx) else { return };
        let Some(k2) = find_key(k2_idx) else { return };

        // Remove any existing entries touching k1 or k2
        entries.retain(|e| {
            let ks = e.key_indices();
            !ks.contains(&k1_idx) && !ks.contains(&k2_idx)
        });

        let new_entry = if is_rs {
            AdvancedKeyEntry::RapidShift(RapidShiftBinding {
                key1_index: k1.index,
                key1_code_type: k1.code_type(),
                key1_hid_code: k1.hid_usage,
                key2_index: k2.index,
                key2_code_type: k2.code_type(),
                key2_hid_code: k2.hid_usage,
            })
        } else {
            AdvancedKeyEntry::Socd(SocdBinding {
                key1_index: k1.index,
                key1_code_type: k1.code_type(),
                key1_hid_code: k1.hid_usage,
                key2_index: k2.index,
                key2_code_type: k2.code_type(),
                key2_hid_code: k2.hid_usage,
                priority,
            })
        };
        entries.push(new_entry);
        self.commit_advanced_keys(&entries);
    }

    fn commit_advanced_keys(&mut self, entries: &[AdvancedKeyEntry]) {
        let default_km = if self.default_keymap.is_empty() {
            &self.keymap
        } else {
            &self.default_keymap
        };
        let storage_size = self
            .device_info
            .advanced_key_storage_size
            .max(self.advanced_keys.len())
            .max(64);
        match encode_advanced_keys(entries, default_km, &self.keymap, storage_size) {
            Ok((new_km, new_adv)) => {
                self.keymap = new_km.clone();
                self.advanced_keys = new_adv.clone();
                let _ = self.cmd_tx.send(WorkerCmd::WriteAdvanced {
                    keymap: new_km,
                    advanced: new_adv,
                });
            }
            Err(e) => self.set_toast(false, e),
        }
    }
}
