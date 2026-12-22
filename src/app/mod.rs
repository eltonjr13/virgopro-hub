mod keyboard;
mod tabs;
mod worker;

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Margin, RichText, Stroke, Vec2};

use crate::input_lab::InputLabState;
use crate::layout::VIRGOPRO_KEYS;
use crate::profiles::{generate_id, normalize_exe_name, AppConfig, KeyboardProfile};
use crate::protocol::{
    DeviceInfo, DksSegment, GeneralSettings, KeyTravelConfig, SocdPriority, TelemetryEvent,
};
use crate::tray::{SystemTrayController, TrayAction};
use crate::window_monitor::ActiveWindowApp;

use worker::{run_worker_thread, WorkerCmd, WorkerEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum ActiveTab {
    Magnetic,
    AdvancedKeys,
    InputLab,
    Lighting,
    Profiles,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum AdvancedSubMode {
    Dks,
    ModTap,
    Toggle,
    Socd,
    RapidShift,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum DksRowPreset {
    Off,
    HoldFull,     // 0 -> 3 (Press Start to Release End)
    HoldBottom,   // 1 -> 2 (Bottom Out to Release Start)
    HoldPress,    // 0 -> 1 (Press Start to Bottom Out)
    TapStart,     // 0 -> 0
    TapBottom,    // 1 -> 1
    TapReleaseUp, // 3 -> 3
}

impl DksRowPreset {
    pub(in crate::app) fn label(self) -> &'static str {
        match self {
            Self::Off => "Desligado",
            Self::HoldFull => "Segurar (Início ↓ → Soltar ↑)",
            Self::HoldBottom => "Segurar no Fundo (Fundo ↓ → Subida ↑)",
            Self::HoldPress => "Segurar até o Fundo (Início ↓ → Fundo ↓)",
            Self::TapStart => "Pulso no Início (↓)",
            Self::TapBottom => "Pulso no Fundo (↓)",
            Self::TapReleaseUp => "Pulso ao Soltar (↑)",
        }
    }

    pub(in crate::app) fn to_segments(self) -> Vec<DksSegment> {
        match self {
            Self::Off => Vec::new(),
            Self::HoldFull => vec![DksSegment {
                start_stage: 0,
                end_stage: 3,
            }],
            Self::HoldBottom => vec![DksSegment {
                start_stage: 1,
                end_stage: 2,
            }],
            Self::HoldPress => vec![DksSegment {
                start_stage: 0,
                end_stage: 1,
            }],
            Self::TapStart => vec![DksSegment {
                start_stage: 0,
                end_stage: 0,
            }],
            Self::TapBottom => vec![DksSegment {
                start_stage: 1,
                end_stage: 1,
            }],
            Self::TapReleaseUp => vec![DksSegment {
                start_stage: 3,
                end_stage: 3,
            }],
        }
    }

    pub(in crate::app) const ALL: [Self; 7] = [
        Self::Off,
        Self::HoldFull,
        Self::HoldBottom,
        Self::HoldPress,
        Self::TapStart,
        Self::TapBottom,
        Self::TapReleaseUp,
    ];
}

pub struct VirgoProApp {
    pub(in crate::app) cmd_tx: Sender<WorkerCmd>,
    evt_rx: Receiver<WorkerEvent>,
    tray: Option<SystemTrayController>,
    force_quit: bool,
    window_visible: bool,

    // Connection & live device state
    pub(in crate::app) connected: bool,
    connection_status: String,
    pub(in crate::app) interface_label: String,
    pub(in crate::app) device_info: DeviceInfo,
    pub(in crate::app) general: GeneralSettings,
    pub(in crate::app) key_travels: Vec<u8>,
    pub(in crate::app) custom_rgb: Vec<u8>,
    pub(in crate::app) default_keymap: Vec<u8>,
    pub(in crate::app) keymap: Vec<u8>,
    pub(in crate::app) advanced_keys: Vec<u8>,

    // UI state
    pub(in crate::app) active_tab: ActiveTab,
    pub(in crate::app) selected_keys: HashSet<u8>,
    pub(in crate::app) live_test_active: bool,
    pub(in crate::app) calibration_active: bool,
    pub(in crate::app) live_depths: HashMap<u8, f32>,
    pub(in crate::app) live_adc: HashMap<u8, u16>,
    pub(in crate::app) calibrated_keys: HashSet<u8>,
    pub(in crate::app) recent_pressed: VecDeque<(u8, f32)>,

    // Input Lab & Counter-Strafe Trainer
    pub(in crate::app) input_lab: InputLabState,
    pub(in crate::app) lab_auto_follow_key: bool,

    // Magnetic editor staging values (for currently selected keys)
    pub(in crate::app) edit_actuation_mm: f32,
    pub(in crate::app) edit_release_mm: f32,
    pub(in crate::app) edit_rt_enabled: bool,
    pub(in crate::app) edit_rt_press_mm: f32,
    pub(in crate::app) edit_rt_release_mm: f32,
    pub(in crate::app) edit_deadzone_mm: f32,

    // RGB editor state
    pub(in crate::app) rgb_picker: [u8; 3],
    pub(in crate::app) per_key_picker: [u8; 3],

    // Advanced Keys builder state
    pub(in crate::app) adv_submode: AdvancedSubMode,
    pub(in crate::app) socd_key1: u8,
    pub(in crate::app) socd_key2: u8,
    pub(in crate::app) socd_priority: SocdPriority,
    pub(in crate::app) dks_target_key: u8,
    pub(in crate::app) dks_low_mm: f32,
    pub(in crate::app) dks_high_mm: f32,
    pub(in crate::app) dks_row_keys: [Option<u8>; 4],
    pub(in crate::app) dks_row_presets: [DksRowPreset; 4],
    pub(in crate::app) mt_target_key: u8,
    pub(in crate::app) mt_hold_key: u8,
    pub(in crate::app) mt_tap_key: u8,
    pub(in crate::app) mt_hold_ms: u16,
    pub(in crate::app) tgl_target_key: u8,
    pub(in crate::app) tgl_action_key: u8,
    pub(in crate::app) tgl_hold_ms: u16,

    // Profiles & Auto-switch state
    pub(in crate::app) config: AppConfig,
    pub(in crate::app) new_profile_name: String,
    pub(in crate::app) new_rule_exe: String,
    pub(in crate::app) new_rule_profile_id: String,
    pub(in crate::app) import_export_path: String,
    pub(in crate::app) current_foreground_app: Option<ActiveWindowApp>,
    pub(in crate::app) recent_apps: VecDeque<String>,

    // Toast notification
    toast: Option<(bool, String, Instant)>,
}

impl VirgoProApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        apply_custom_theme(&cc.egui_ctx);

        let config = AppConfig::load();
        let tray = SystemTrayController::new(
            &config.profiles,
            config.active_profile_id.as_deref(),
            config.auto_switch_enabled,
        )
        .ok();

        let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCmd>();
        let (evt_tx, evt_rx) = mpsc::channel::<WorkerEvent>();

        let initial_cfg = config.clone();
        let ctx_clone = cc.egui_ctx.clone();
        thread::spawn(move || {
            run_worker_thread(cmd_rx, evt_tx, initial_cfg, ctx_clone);
        });

        let _ = cmd_tx.send(WorkerCmd::Connect);

        let mut selected = HashSet::new();
        selected.insert(17); // W selected by default

        let default_new_rule_prof = config
            .profiles
            .first()
            .map(|p| p.id.clone())
            .unwrap_or_default();

        Self {
            cmd_tx,
            evt_rx,
            tray,
            force_quit: false,
            window_visible: true,
            connected: false,
            connection_status: "Procurando Pichau Virgo Pro...".to_string(),
            interface_label: String::new(),
            device_info: DeviceInfo::default(),
            general: GeneralSettings::default(),
            key_travels: vec![0u8; 750],
            custom_rgb: vec![0u8; 225],
            default_keymap: Vec::new(),
            keymap: Vec::new(),
            advanced_keys: Vec::new(),
            active_tab: ActiveTab::Magnetic,
            selected_keys: selected,
            live_test_active: false,
            calibration_active: false,
            live_depths: HashMap::new(),
            live_adc: HashMap::new(),
            calibrated_keys: HashSet::new(),
            recent_pressed: VecDeque::new(),
            input_lab: InputLabState::default(),
            lab_auto_follow_key: true,
            edit_actuation_mm: 2.0,
            edit_release_mm: 2.0,
            edit_rt_enabled: false,
            edit_rt_press_mm: 0.10,
            edit_rt_release_mm: 0.10,
            edit_deadzone_mm: 0.0,
            rgb_picker: [56, 217, 245],
            per_key_picker: [168, 85, 247],
            adv_submode: AdvancedSubMode::Dks,
            socd_key1: 31, // A
            socd_key2: 33, // D
            socd_priority: SocdPriority::LastInput,
            dks_target_key: 17, // W
            dks_low_mm: 1.0,
            dks_high_mm: 3.0,
            dks_row_keys: [Some(17), Some(45), None, None], // W + LShift
            dks_row_presets: [
                DksRowPreset::HoldFull,
                DksRowPreset::HoldBottom,
                DksRowPreset::Off,
                DksRowPreset::Off,
            ],
            mt_target_key: 30, // CapsLock
            mt_hold_key: 60,   // LCtrl
            mt_tap_key: 0,     // Esc
            mt_hold_ms: 200,
            tgl_target_key: 45, // LShift
            tgl_action_key: 45,
            tgl_hold_ms: 180,
            config,
            new_profile_name: String::new(),
            new_rule_exe: String::new(),
            new_rule_profile_id: default_new_rule_prof,
            import_export_path: String::new(),
            current_foreground_app: None,
            recent_apps: VecDeque::new(),
            toast: None,
        }
    }

    pub(in crate::app) fn set_toast(&mut self, ok: bool, msg: impl Into<String>) {
        self.toast = Some((ok, msg.into(), Instant::now()));
    }

    pub(in crate::app) fn toggle_live_test(&mut self, enable: bool) {
        if enable && self.calibration_active {
            self.calibration_active = false;
            let _ = self.cmd_tx.send(WorkerCmd::SetCalibration(false));
        }
        self.live_test_active = enable;
        if !enable {
            self.live_depths.clear();
        }
        let _ = self.cmd_tx.send(WorkerCmd::SetLiveTest(enable));
    }

    pub(in crate::app) fn toggle_calibration(&mut self, enable: bool) {
        if enable && self.live_test_active {
            self.live_test_active = false;
            self.live_depths.clear();
            let _ = self.cmd_tx.send(WorkerCmd::SetLiveTest(false));
        }
        self.calibration_active = enable;
        if enable {
            self.calibrated_keys.clear();
            self.live_adc.clear();
        }
        let _ = self.cmd_tx.send(WorkerCmd::SetCalibration(enable));
    }

    pub(in crate::app) fn save_config_and_sync(&mut self) {
        if let Err(e) = self.config.save() {
            self.set_toast(false, e);
        }
        let _ = self
            .cmd_tx
            .send(WorkerCmd::SyncAutoSwitch(self.config.clone()));
        self.refresh_tray();
    }

    fn refresh_tray(&mut self) {
        if let Some(ref mut tray) = self.tray {
            let active_name = self
                .config
                .active_profile_id
                .as_deref()
                .and_then(|id| self.config.find_profile(id))
                .map(|p| p.name.as_str())
                .unwrap_or("Sem perfil ativo");
            let suffix = if self.connected {
                format!("Conectado | {}", active_name)
            } else {
                "Desconectado".to_string()
            };
            tray.update_menu(
                &self.config.profiles,
                self.config.active_profile_id.as_deref(),
                self.config.auto_switch_enabled,
                &suffix,
            );
        }
    }

    pub(in crate::app) fn sync_editor_from_selection(&mut self) {
        let Some(&first_idx) = self.selected_keys.iter().min() else {
            return;
        };
        let off = (first_idx as usize) * 10;
        if off + 10 <= self.key_travels.len() {
            let cfg = KeyTravelConfig::decode(&self.key_travels[off..off + 10]);
            let step = self.device_info.key_step_mm;
            self.edit_actuation_mm = (cfg.press_marker as f32) * step;
            self.edit_release_mm = (cfg.release_marker as f32) * step;
            self.edit_rt_enabled = cfg.rapid_trigger_en;
            self.edit_rt_press_mm = (cfg.rt_press_marker as f32) * step;
            self.edit_rt_release_mm = (cfg.rt_release_marker as f32) * step;
            self.edit_deadzone_mm = (cfg.base_deadzone as f32) * step;
        }
        if self.selected_keys.len() == 1 {
            self.dks_target_key = first_idx;
            self.mt_target_key = first_idx;
            self.tgl_target_key = first_idx;
            if !self.lab_auto_follow_key {
                self.input_lab.watched_key = first_idx;
            }
        }
    }

    pub(in crate::app) fn apply_travel_to_selected(&mut self) {
        if self.selected_keys.is_empty() || self.key_travels.is_empty() {
            return;
        }
        let step = self.device_info.key_step_mm.max(0.001);
        let pr_min = self.device_info.pr_min;
        let pr_max = self.device_info.pr_max.max(pr_min);
        let fast_min = self.device_info.fast_pr_min;
        let fast_max = self.device_info.fast_pr_max.max(fast_min);
        let dz_max = self.device_info.base_deadzone_max;

        let dz = ((self.edit_deadzone_mm / step).round() as u16).min(dz_max);
        let eff_max = pr_max.saturating_sub(dz).max(pr_min);
        let press = ((self.edit_actuation_mm / step).round() as u16).clamp(pr_min, eff_max);
        let release = ((self.edit_release_mm / step).round() as u16).clamp(pr_min, eff_max);
        let rt_press = ((self.edit_rt_press_mm / step).round() as u16).clamp(fast_min, fast_max);
        let rt_release =
            ((self.edit_rt_release_mm / step).round() as u16).clamp(fast_min, fast_max);

        for &idx in &self.selected_keys {
            let off = (idx as usize) * 10;
            if off + 10 <= self.key_travels.len() {
                let mut cfg = KeyTravelConfig::decode(&self.key_travels[off..off + 10]);
                cfg.press_marker = press;
                cfg.release_marker = release;
                cfg.rapid_trigger_en = self.edit_rt_enabled;
                cfg.rt_press_marker = rt_press;
                cfg.rt_release_marker = rt_release;
                cfg.base_deadzone = dz;
                self.key_travels[off..off + 10].copy_from_slice(&cfg.encode());
            }
        }
        self.sync_editor_from_selection();
        let _ = self
            .cmd_tx
            .send(WorkerCmd::WriteKeyTravels(self.key_travels.clone()));
    }

    pub(in crate::app) fn apply_travel_preset(
        &mut self,
        actuation_mm: f32,
        rt_en: bool,
        rt_mm: f32,
        deadzone_mm: f32,
        keys: &[u8],
    ) {
        self.selected_keys = keys.iter().copied().collect();
        self.edit_actuation_mm = actuation_mm;
        self.edit_release_mm = actuation_mm;
        self.edit_rt_enabled = rt_en;
        self.edit_rt_press_mm = rt_mm;
        self.edit_rt_release_mm = rt_mm;
        self.edit_deadzone_mm = deadzone_mm;
        self.apply_travel_to_selected();
    }

    pub(in crate::app) fn apply_profile_by_id(&mut self, profile_id: &str) {
        if let Some(prof) = self.config.find_profile(profile_id).cloned() {
            self.config.active_profile_id = Some(prof.id.clone());
            self.general = prof.general.clone();
            self.rgb_picker = self.general.rgb();
            if !prof.key_travels.is_empty() {
                self.key_travels = prof.key_travels.clone();
            }
            if !prof.custom_rgb.is_empty() {
                self.custom_rgb = prof.custom_rgb.clone();
            }
            if let Some(ref km) = prof.keymap {
                self.keymap = km.clone();
            }
            if let Some(ref adv) = prof.advanced_keys {
                self.advanced_keys = adv.clone();
            }
            self.sync_editor_from_selection();
            self.save_config_and_sync();
            let _ = self.cmd_tx.send(WorkerCmd::ApplyProfile(prof));
        }
    }

    pub(in crate::app) fn capture_current_as_profile(&mut self, name: String) {
        let trimmed = name.trim();
        let final_name = if trimmed.is_empty() {
            format!("Perfil {}", self.config.profiles.len() + 1)
        } else {
            trimmed.to_string()
        };
        let prof = KeyboardProfile {
            id: generate_id("prof"),
            name: final_name.clone(),
            description: String::new(),
            general: self.general.clone(),
            key_travels: self.key_travels.clone(),
            custom_rgb: self.custom_rgb.clone(),
            keymap: if self.keymap.is_empty() {
                None
            } else {
                Some(self.keymap.clone())
            },
            advanced_keys: if self.advanced_keys.is_empty() {
                None
            } else {
                Some(self.advanced_keys.clone())
            },
        };
        let new_id = prof.id.clone();
        self.config.profiles.push(prof);
        if self.config.default_profile_id.is_none() {
            self.config.default_profile_id = Some(new_id.clone());
        }
        self.config.active_profile_id = Some(new_id.clone());
        if self.new_rule_profile_id.is_empty() {
            self.new_rule_profile_id = new_id;
        }
        self.save_config_and_sync();
        self.set_toast(
            true,
            format!("Perfil '{}' salvo do estado atual.", final_name),
        );
    }

    fn process_events(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        while let Ok(evt) = self.evt_rx.try_recv() {
            match evt {
                WorkerEvent::Connected {
                    info,
                    interface_label,
                    general,
                    key_travels,
                    custom_rgb,
                    default_keymap,
                    keymap,
                    advanced_keys,
                } => {
                    self.connected = true;
                    self.interface_label = interface_label;
                    self.connection_status = format!(
                        "VIRGOPRO conectado — FW v{} | {} teclas | passo {:.2} mm",
                        info.firmware_version, info.key_size, info.key_step_mm
                    );
                    self.dks_low_mm = info.pr_min_mm().max(0.5);
                    self.dks_high_mm = (info.pr_max_mm() - 0.3).max(self.dks_low_mm + 0.5);
                    self.input_lab.trigger_threshold_mm = info.pr_min_mm().max(0.5);
                    self.device_info = info;
                    self.general = general;
                    self.rgb_picker = self.general.rgb();
                    self.key_travels = key_travels;
                    self.custom_rgb = custom_rgb;
                    self.default_keymap = default_keymap;
                    self.keymap = keymap;
                    self.advanced_keys = advanced_keys;
                    self.sync_editor_from_selection();

                    if self.config.profiles.is_empty() {
                        self.capture_current_as_profile("Padrão (Desktop)".to_string());
                    } else {
                        self.refresh_tray();
                    }
                    self.set_toast(true, "Teclado Pichau Virgo Pro sincronizado!");
                }
                WorkerEvent::Disconnected(reason) => {
                    self.connected = false;
                    self.live_test_active = false;
                    self.calibration_active = false;
                    self.connection_status = reason;
                    self.refresh_tray();
                }
                WorkerEvent::TelemetryBatch(events) => {
                    for ev in events {
                        match ev {
                            TelemetryEvent::Travel {
                                key_index,
                                depth_mm,
                            } => {
                                self.live_depths.insert(key_index, depth_mm);
                                if depth_mm > 0.15 {
                                    if self.lab_auto_follow_key
                                        && key_index != self.input_lab.watched_key
                                    {
                                        self.input_lab.watched_key = key_index;
                                        self.input_lab.waveform.clear();
                                        self.input_lab.peak_mm = depth_mm;
                                    }
                                    self.recent_pressed.retain(|(k, _)| *k != key_index);
                                    self.recent_pressed.push_front((key_index, depth_mm));
                                    while self.recent_pressed.len() > 8 {
                                        self.recent_pressed.pop_back();
                                    }
                                }
                                self.input_lab.push_travel(key_index, depth_mm, now);
                            }
                            TelemetryEvent::CalibrationAdc { key_index, raw_adc } => {
                                self.live_adc.insert(key_index, raw_adc);
                            }
                            TelemetryEvent::CalibrationDone { key_index } => {
                                self.calibrated_keys.insert(key_index);
                                if self.calibrated_keys.len() >= VIRGOPRO_KEYS.len() {
                                    self.set_toast(
                                        true,
                                        "Todas as teclas foram calibradas! Você pode finalizar a calibração.",
                                    );
                                }
                            }
                        }
                    }
                    ctx.request_repaint();
                }
                WorkerEvent::ActiveAppChanged(app) => {
                    let norm = normalize_exe_name(&app.exe_name);
                    if !norm.is_empty() && norm != "virgopro-hub.exe" {
                        self.recent_apps.retain(|x| normalize_exe_name(x) != norm);
                        self.recent_apps.push_front(app.exe_name.clone());
                        while self.recent_apps.len() > 12 {
                            self.recent_apps.pop_back();
                        }
                    }
                    self.current_foreground_app = Some(app);
                }
                WorkerEvent::AutoSwitched {
                    profile_id,
                    profile_name,
                    exe_name,
                    general,
                    key_travels,
                    custom_rgb,
                    keymap,
                    advanced_keys,
                } => {
                    self.config.active_profile_id = Some(profile_id);
                    self.general = general;
                    self.rgb_picker = self.general.rgb();
                    if !key_travels.is_empty() {
                        self.key_travels = key_travels;
                    }
                    if !custom_rgb.is_empty() {
                        self.custom_rgb = custom_rgb;
                    }
                    if let Some(km) = keymap {
                        self.keymap = km;
                    }
                    if let Some(adv) = advanced_keys {
                        self.advanced_keys = adv;
                    }
                    self.sync_editor_from_selection();
                    self.refresh_tray();
                    self.set_toast(
                        true,
                        format!("Auto-Switch: '{}' ativado para {}", profile_name, exe_name),
                    );
                }
                WorkerEvent::Toast { ok, msg } => {
                    self.set_toast(ok, msg);
                }
            }
        }

        if self.live_test_active {
            let cur_depth = self
                .live_depths
                .get(&self.input_lab.watched_key)
                .copied()
                .unwrap_or(0.0);
            self.input_lab.tick_waveform(cur_depth, now);
        }

        let tray_actions = self
            .tray
            .as_ref()
            .map(|t| t.poll_actions())
            .unwrap_or_default();
        for action in tray_actions {
            match action {
                TrayAction::ShowWindow => {
                    self.window_visible = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayAction::ToggleAutoSwitch => {
                    self.config.auto_switch_enabled = !self.config.auto_switch_enabled;
                    self.save_config_and_sync();
                }
                TrayAction::SelectProfile(prof_id) => {
                    self.apply_profile_by_id(&prof_id);
                }
                TrayAction::Quit => {
                    self.force_quit = true;
                    let _ = self.cmd_tx.send(WorkerCmd::Shutdown);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    fn render_top_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::Frame::new()
            .fill(Color32::from_rgb(16, 20, 30))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(35, 44, 64)))
            .inner_margin(Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("⚡ VIRGOPRO HUB")
                            .size(18.0)
                            .strong()
                            .color(Color32::from_rgb(56, 217, 245)),
                    );
                    ui.separator();

                    let status_color = if self.connected {
                        Color32::from_rgb(34, 197, 94)
                    } else {
                        Color32::from_rgb(245, 158, 11)
                    };
                    let dot = if self.connected { "●" } else { "○" };
                    ui.label(
                        RichText::new(format!("{} {}", dot, self.connection_status))
                            .color(status_color)
                            .size(13.0),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("📥 Bandeja").clicked() {
                            self.window_visible = false;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                        }

                        if !self.connected {
                            if ui.button("🔌 Reconectar").clicked() {
                                let _ = self.cmd_tx.send(WorkerCmd::Connect);
                            }
                        } else if ui.button("↻ Ler Teclado").clicked() {
                            let _ = self.cmd_tx.send(WorkerCmd::RefreshAll);
                        }

                        ui.separator();

                        let mut auto_en = self.config.auto_switch_enabled;
                        if ui
                            .checkbox(&mut auto_en, "Auto-Switch")
                            .on_hover_text(
                                "Troca automaticamente de perfil ao focar jogos/apps configurados",
                            )
                            .changed()
                        {
                            self.config.auto_switch_enabled = auto_en;
                            self.save_config_and_sync();
                        }

                        if !self.config.profiles.is_empty() {
                            let current_name = self
                                .config
                                .active_profile_id
                                .as_deref()
                                .and_then(|id| self.config.find_profile(id))
                                .map(|p| p.name.clone())
                                .unwrap_or_else(|| "Selecionar perfil".to_string());
                            let mut chosen: Option<String> = None;
                            egui::ComboBox::from_id_salt("topbar_profile_combo")
                                .selected_text(format!("Perfil: {}", current_name))
                                .show_ui(ui, |ui| {
                                    for p in &self.config.profiles {
                                        let selected =
                                            self.config.active_profile_id.as_deref() == Some(&p.id);
                                        if ui.selectable_label(selected, &p.name).clicked() {
                                            chosen = Some(p.id.clone());
                                        }
                                    }
                                });
                            if let Some(id) = chosen {
                                self.apply_profile_by_id(&id);
                            }
                        }
                    });
                });
            });
    }
}

impl eframe::App for VirgoProApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_events(ctx);

        if self.live_test_active || self.calibration_active {
            ctx.request_repaint_after(Duration::from_millis(16));
        } else {
            ctx.request_repaint_after(Duration::from_millis(250));
        }

        if ctx.input(|i| i.viewport().close_requested())
            && self.config.minimize_to_tray_on_close
            && !self.force_quit
            && self.tray.is_some()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.window_visible = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            return;
        }

        egui::TopBottomPanel::top("top_bar")
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                self.render_top_bar(ui, ctx);
            });

        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(13, 16, 24))
                    .inner_margin(Margin::symmetric(14, 6)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some((ok, ref msg, when)) = self.toast {
                        if when.elapsed() < Duration::from_secs(6) {
                            let color = if ok {
                                Color32::from_rgb(74, 222, 128)
                            } else {
                                Color32::from_rgb(248, 113, 113)
                            };
                            ui.colored_label(color, msg);
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(ref fg) = self.current_foreground_app {
                            ui.label(
                                RichText::new(format!("Foco: {}", fg.exe_name))
                                    .weak()
                                    .size(11.5),
                            );
                        }
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(11, 14, 22))
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.render_keyboard_canvas(ui);
                    ui.add_space(12.0);

                    ui.horizontal_wrapped(|ui| {
                        let tabs = [
                            (ActiveTab::Magnetic, "⚡ Switches Magnéticos"),
                            (ActiveTab::AdvancedKeys, "🎯 Teclas Avançadas (DKS/MT/TGL/SOCD)"),
                            (ActiveTab::InputLab, "📊 Input Lab"),
                            (ActiveTab::Lighting, "🌈 Iluminação RGB"),
                            (ActiveTab::Profiles, "🔄 Perfis & Auto-Switch"),
                            (ActiveTab::System, "⚙️ Sistema"),
                        ];
                        for (tab, label) in tabs {
                            let selected = self.active_tab == tab;
                            if ui
                                .add(
                                    egui::Button::new(RichText::new(label).size(13.5))
                                        .selected(selected)
                                        .min_size(Vec2::new(110.0, 32.0)),
                                )
                                .clicked()
                            {
                                self.active_tab = tab;
                            }
                        }
                    });

                    ui.add_space(10.0);

                    match self.active_tab {
                        ActiveTab::Magnetic => self.render_magnetic_tab(ui),
                        ActiveTab::AdvancedKeys => self.render_advanced_keys_tab(ui),
                        ActiveTab::InputLab => self.render_input_lab_tab(ui),
                        ActiveTab::Lighting => self.render_lighting_tab(ui),
                        ActiveTab::Profiles => self.render_profiles_tab(ui),
                        ActiveTab::System => self.render_system_tab(ui),
                    }
                });
            });
    }
}

fn apply_custom_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = Color32::from_rgb(11, 14, 22);
    visuals.panel_fill = Color32::from_rgb(11, 14, 22);
    visuals.selection.bg_fill = Color32::from_rgb(30, 80, 110);
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(56, 217, 245));
    visuals.widgets.active.bg_fill = Color32::from_rgb(42, 130, 165);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(35, 45, 66);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(24, 30, 44);
    ctx.set_visuals(visuals);
}
