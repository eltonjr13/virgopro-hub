use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke};

use crate::app::worker::WorkerCmd;
use crate::app::{AdvancedSubMode, DksRowPreset, VirgoProApp};
use crate::layout::{action_label, find_key, key_label, VIRGOPRO_KEYS};
use crate::protocol::{
    encode_advanced_keys, parse_advanced_keys, AdvancedKeyEntry, DksBinding, DksRow, KeyAction,
    ModTapBinding, RapidShiftBinding, SocdBinding, SocdPriority, ToggleBinding,
};

impl VirgoProApp {
    pub(in crate::app) fn render_advanced_keys_tab(&mut self, ui: &mut egui::Ui) {
        let entries = parse_advanced_keys(&self.keymap, &self.advanced_keys);

        ui.columns(2, |cols| {
            // Left: Mode switcher + DKS / MT / TGL / SOCD / RS builder
            egui::Frame::new()
                .fill(Color32::from_rgb(18, 22, 34))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 70)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .show(&mut cols[0], |ui| {
                    ui.heading("Suite de Teclas Magnéticas Avançadas");
                    ui.add_space(6.0);

                    ui.horizontal_wrapped(|ui| {
                        let modes = [
                            (AdvancedSubMode::Dks, "DKS (4 Estágios)"),
                            (AdvancedSubMode::ModTap, "Mod Tap (MT)"),
                            (AdvancedSubMode::Toggle, "Toggle (TGL)"),
                            (AdvancedSubMode::Socd, "SOCD (Snap Tap)"),
                            (AdvancedSubMode::RapidShift, "Rapid Shift (RS)"),
                        ];
                        for (m, label) in modes {
                            if ui
                                .add(egui::Button::new(label).selected(self.adv_submode == m))
                                .clicked()
                            {
                                self.adv_submode = m;
                            }
                        }
                    });
                    ui.separator();

                    match self.adv_submode {
                        AdvancedSubMode::Dks => self.render_dks_builder(ui, &entries),
                        AdvancedSubMode::ModTap => self.render_mt_builder(ui, &entries),
                        AdvancedSubMode::Toggle => self.render_tgl_builder(ui, &entries),
                        AdvancedSubMode::Socd => self.render_socd_builder(ui, &entries, false),
                        AdvancedSubMode::RapidShift => self.render_socd_builder(ui, &entries, true),
                    }
                });

            // Right: Active advanced bindings inventory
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
                                "Nenhuma tecla avançada configurada. Use os editores ao lado (DKS, MT, TGL, SOCD ou Rapid Shift) para gravar direto no firmware.",
                            )
                            .weak(),
                        );
                    } else {
                        let step = self.device_info.key_step_mm;
                        let mut remove_idx: Option<usize> = None;
                        egui::ScrollArea::vertical()
                            .id_salt("adv_keys_list_scroll")
                            .max_height(320.0)
                            .show(ui, |ui| {
                                for (i, entry) in entries.iter().enumerate() {
                                    ui.horizontal(|ui| {
                                        let (tag, col, desc) = match entry {
                                            AdvancedKeyEntry::Dks(d) => {
                                                let acts: Vec<String> = d
                                                    .rows
                                                    .iter()
                                                    .filter_map(|r| {
                                                        let act = r.action?;
                                                        if r.segments.is_empty() {
                                                            return None;
                                                        }
                                                        Some(action_label(act.code_type, act.hid_code))
                                                    })
                                                    .collect();
                                                (
                                                    "DKS",
                                                    Color32::from_rgb(56, 217, 245),
                                                    format!(
                                                        "{} → [{}] ({:.1} / {:.1} mm)",
                                                        key_label(d.key_index),
                                                        acts.join(" + "),
                                                        d.point_low_marker as f32 * step,
                                                        d.point_high_marker as f32 * step
                                                    ),
                                                )
                                            }
                                            AdvancedKeyEntry::ModTap(m) => (
                                                "MT",
                                                Color32::from_rgb(52, 211, 153),
                                                format!(
                                                    "{} → Tap: {} | Hold: {} ({} ms)",
                                                    key_label(m.key_index),
                                                    action_label(
                                                        m.tap_action.code_type,
                                                        m.tap_action.hid_code
                                                    ),
                                                    action_label(
                                                        m.hold_action.code_type,
                                                        m.hold_action.hid_code
                                                    ),
                                                    m.hold_ms
                                                ),
                                            ),
                                            AdvancedKeyEntry::Toggle(t) => (
                                                "TGL",
                                                Color32::from_rgb(244, 114, 182),
                                                format!(
                                                    "{} → Alternar {} ({} ms)",
                                                    key_label(t.key_index),
                                                    action_label(
                                                        t.action.code_type,
                                                        t.action.hid_code
                                                    ),
                                                    t.hold_ms
                                                ),
                                            ),
                                            AdvancedKeyEntry::Socd(s) => (
                                                "SOCD",
                                                Color32::from_rgb(250, 204, 21),
                                                format!(
                                                    "{} + {} ({})",
                                                    key_label(s.key1_index),
                                                    key_label(s.key2_index),
                                                    s.priority.label()
                                                ),
                                            ),
                                            AdvancedKeyEntry::RapidShift(r) => (
                                                "RS",
                                                Color32::from_rgb(251, 146, 60),
                                                format!(
                                                    "{} + {} (mais funda vence)",
                                                    key_label(r.key1_index),
                                                    key_label(r.key2_index)
                                                ),
                                            ),
                                        };

                                        ui.label(RichText::new(tag).strong().color(col).monospace());
                                        ui.label(desc);
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui
                                                    .add_enabled(
                                                        self.connected,
                                                        egui::Button::new("🗑").small(),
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
                            });

                        if let Some(rm) = remove_idx {
                            let mut next = entries;
                            next.remove(rm);
                            self.commit_advanced_keys(&next);
                        }
                    }
                });
        });
    }

    fn render_dks_builder(&mut self, ui: &mut egui::Ui, existing: &[AdvancedKeyEntry]) {
        let pr_min = self.device_info.pr_min_mm().max(0.1);
        let pr_max = self.device_info.pr_max_mm().max(pr_min + 0.5);
        let step = self.device_info.key_step_mm as f64;

        ui.label(
            RichText::new("Dynamic Keystroke: dispara até 4 ações diferentes dependendo de quão fundo você pressiona ou solta a tecla.")
                .weak()
                .size(12.0),
        );
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            ui.label("Tecla Física:");
            egui::ComboBox::from_id_salt("dks_target_combo")
                .selected_text(key_label(self.dks_target_key))
                .show_ui(ui, |ui| {
                    for k in VIRGOPRO_KEYS {
                        ui.selectable_value(&mut self.dks_target_key, k.index, k.label);
                    }
                });
        });

        ui.add(
            egui::Slider::new(&mut self.dks_low_mm, pr_min..=(pr_max - 0.2).max(pr_min))
                .step_by(step)
                .fixed_decimals(2)
                .suffix(" mm")
                .text("Ponto Inicial (↓ / ↑)"),
        );
        if self.dks_high_mm <= self.dks_low_mm + 0.1 {
            self.dks_high_mm = (self.dks_low_mm + 0.2).min(pr_max);
        }
        ui.add(
            egui::Slider::new(
                &mut self.dks_high_mm,
                (self.dks_low_mm + 0.1).min(pr_max)..=pr_max,
            )
            .step_by(step)
            .fixed_decimals(2)
            .suffix(" mm")
            .text("Ponto Fundo (↓ / ↑)"),
        );

        ui.add_space(6.0);
        for row_idx in 0..4 {
            ui.horizontal(|ui| {
                ui.label(format!("Ação {}:", row_idx + 1));
                let cur_label = self.dks_row_keys[row_idx]
                    .map(key_label)
                    .unwrap_or_else(|| "Nenhuma".to_string());
                egui::ComboBox::from_id_salt(("dks_row_key", row_idx))
                    .selected_text(cur_label)
                    .width(78.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.dks_row_keys[row_idx], None, "Nenhuma");
                        for k in VIRGOPRO_KEYS {
                            ui.selectable_value(
                                &mut self.dks_row_keys[row_idx],
                                Some(k.index),
                                k.label,
                            );
                        }
                    });

                egui::ComboBox::from_id_salt(("dks_row_preset", row_idx))
                    .selected_text(self.dks_row_presets[row_idx].label())
                    .width(230.0)
                    .show_ui(ui, |ui| {
                        for preset in DksRowPreset::ALL {
                            ui.selectable_value(
                                &mut self.dks_row_presets[row_idx],
                                preset,
                                preset.label(),
                            );
                        }
                    });
            });
        }

        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            let can_save = self.connected
                && !self.keymap.is_empty()
                && (0..4).any(|i| {
                    self.dks_row_keys[i].is_some()
                        && self.dks_row_presets[i] != DksRowPreset::Off
                });
            if ui
                .add_enabled(can_save, egui::Button::new("💾 Salvar DKS no Teclado"))
                .clicked()
            {
                let step_mm = self.device_info.key_step_mm.max(0.001);
                let low_m = (self.dks_low_mm / step_mm).round() as u16;
                let high_m = (self.dks_high_mm / step_mm).round() as u16;
                let mut rows: [DksRow; 4] = Default::default();
                for i in 0..4 {
                    if let Some(k_idx) = self.dks_row_keys[i] {
                        let segs = self.dks_row_presets[i].to_segments();
                        if !segs.is_empty() {
                            if let Some(pk) = find_key(k_idx) {
                                rows[i] = DksRow {
                                    action: Some(KeyAction {
                                        code_type: pk.code_type(),
                                        hid_code: pk.hid_usage,
                                    }),
                                    segments: segs,
                                };
                            }
                        }
                    }
                }
                let mut next = existing.to_vec();
                next.retain(|e| !e.key_indices().contains(&self.dks_target_key));
                next.push(AdvancedKeyEntry::Dks(DksBinding {
                    key_index: self.dks_target_key,
                    point_low_marker: low_m,
                    point_high_marker: high_m,
                    rows,
                }));
                self.commit_advanced_keys(&next);
            }

            if ui
                .button("⚡ Preset: W (Andar leve / Correr fundo c/ Shift)")
                .clicked()
            {
                self.dks_target_key = 17;
                self.dks_low_mm = pr_min.max(0.8);
                self.dks_high_mm = (pr_max - 0.3).max(self.dks_low_mm + 0.5);
                self.dks_row_keys = [Some(17), Some(45), None, None];
                self.dks_row_presets = [
                    DksRowPreset::HoldFull,
                    DksRowPreset::HoldBottom,
                    DksRowPreset::Off,
                    DksRowPreset::Off,
                ];
            }
        });
    }

    fn render_mt_builder(&mut self, ui: &mut egui::Ui, existing: &[AdvancedKeyEntry]) {
        ui.label(
            RichText::new("Mod Tap: um toque rápido envia uma tecla; segurar além do tempo configurado envia outra (ex.: CapsLock = Esc no toque, Ctrl ao segurar).")
                .weak()
                .size(12.0),
        );
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            ui.label("Tecla Física:");
            egui::ComboBox::from_id_salt("mt_target")
                .selected_text(key_label(self.mt_target_key))
                .show_ui(ui, |ui| {
                    for k in VIRGOPRO_KEYS {
                        ui.selectable_value(&mut self.mt_target_key, k.index, k.label);
                    }
                });
        });

        ui.horizontal(|ui| {
            ui.label("Toque Rápido (Tap):");
            egui::ComboBox::from_id_salt("mt_tap")
                .selected_text(key_label(self.mt_tap_key))
                .show_ui(ui, |ui| {
                    for k in VIRGOPRO_KEYS {
                        ui.selectable_value(&mut self.mt_tap_key, k.index, k.label);
                    }
                });

            ui.label("Segurar (Hold):");
            egui::ComboBox::from_id_salt("mt_hold")
                .selected_text(key_label(self.mt_hold_key))
                .show_ui(ui, |ui| {
                    for k in VIRGOPRO_KEYS {
                        ui.selectable_value(&mut self.mt_hold_key, k.index, k.label);
                    }
                });
        });

        ui.add(
            egui::Slider::new(&mut self.mt_hold_ms, 50..=600)
                .suffix(" ms")
                .text("Tempo para considerar Hold"),
        );

        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.connected && !self.keymap.is_empty(),
                    egui::Button::new("💾 Salvar Mod Tap"),
                )
                .clicked()
            {
                if let (Some(hold_k), Some(tap_k)) =
                    (find_key(self.mt_hold_key), find_key(self.mt_tap_key))
                {
                    let mut next = existing.to_vec();
                    next.retain(|e| !e.key_indices().contains(&self.mt_target_key));
                    next.push(AdvancedKeyEntry::ModTap(ModTapBinding {
                        key_index: self.mt_target_key,
                        hold_ms: self.mt_hold_ms,
                        hold_action: KeyAction {
                            code_type: hold_k.code_type(),
                            hid_code: hold_k.hid_usage,
                        },
                        tap_action: KeyAction {
                            code_type: tap_k.code_type(),
                            hid_code: tap_k.hid_usage,
                        },
                    }));
                    self.commit_advanced_keys(&next);
                }
            }
            if ui.button("⚡ Preset Dev: Caps → Tap Esc / Hold LCtrl").clicked() {
                self.mt_target_key = 30;
                self.mt_tap_key = 0;
                self.mt_hold_key = 60;
                self.mt_hold_ms = 200;
            }
        });
    }

    fn render_tgl_builder(&mut self, ui: &mut egui::Ui, existing: &[AdvancedKeyEntry]) {
        ui.label(
            RichText::new("Toggle Key: um toque rápido alterna segurar a tecla continuamente (ON/OFF); segurar além do tempo funciona normalmente.")
                .weak()
                .size(12.0),
        );
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            ui.label("Tecla Física:");
            egui::ComboBox::from_id_salt("tgl_target")
                .selected_text(key_label(self.tgl_target_key))
                .show_ui(ui, |ui| {
                    for k in VIRGOPRO_KEYS {
                        ui.selectable_value(&mut self.tgl_target_key, k.index, k.label);
                    }
                });

            ui.label("Ação Alternada:");
            egui::ComboBox::from_id_salt("tgl_action")
                .selected_text(key_label(self.tgl_action_key))
                .show_ui(ui, |ui| {
                    for k in VIRGOPRO_KEYS {
                        ui.selectable_value(&mut self.tgl_action_key, k.index, k.label);
                    }
                });
        });

        ui.add(
            egui::Slider::new(&mut self.tgl_hold_ms, 50..=600)
                .suffix(" ms")
                .text("Tempo limite do clique"),
        );

        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.connected && !self.keymap.is_empty(),
                    egui::Button::new("💾 Salvar Toggle"),
                )
                .clicked()
            {
                if let Some(act_k) = find_key(self.tgl_action_key) {
                    let mut next = existing.to_vec();
                    next.retain(|e| !e.key_indices().contains(&self.tgl_target_key));
                    next.push(AdvancedKeyEntry::Toggle(ToggleBinding {
                        key_index: self.tgl_target_key,
                        hold_ms: self.tgl_hold_ms,
                        action: KeyAction {
                            code_type: act_k.code_type(),
                            hid_code: act_k.hid_usage,
                        },
                    }));
                    self.commit_advanced_keys(&next);
                }
            }
            if ui.button("⚡ Preset: LShift Auto-Sprint").clicked() {
                self.tgl_target_key = 45;
                self.tgl_action_key = 45;
                self.tgl_hold_ms = 180;
            }
        });
    }

    fn render_socd_builder(
        &mut self,
        ui: &mut egui::Ui,
        existing: &[AdvancedKeyEntry],
        is_rs: bool,
    ) {
        let desc = if is_rs {
            "Rapid Shift (Rappy Snappy): monitora 2 teclas e ativa sempre a que estiver pressionada mais fundo."
        } else {
            "SOCD (Snap Tap): resolve teclas opostas instantaneamente para counter-strafe limpo em FPS."
        };
        ui.label(RichText::new(desc).weak().size(12.0));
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

        if !is_rs {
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

        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            let can_save = self.connected
                && !self.keymap.is_empty()
                && self.socd_key1 != self.socd_key2;
            if ui
                .add_enabled(can_save, egui::Button::new("💾 Salvar Par no Teclado"))
                .clicked()
            {
                self.add_socd_or_rs_binding(
                    existing.to_vec(),
                    self.socd_key1,
                    self.socd_key2,
                    is_rs,
                    self.socd_priority,
                );
            }
            if !is_rs
                && ui
                    .add_enabled(
                        self.connected && !self.keymap.is_empty(),
                        egui::Button::new("⚡ Preset Rápido: A + D (Snap Tap)"),
                    )
                    .clicked()
            {
                self.add_socd_or_rs_binding(
                    existing.to_vec(),
                    31,
                    33,
                    false,
                    SocdPriority::LastInput,
                );
            }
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
