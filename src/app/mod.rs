mod keyboard;
mod switch_viz;
mod tabs;
mod theme;
mod worker;

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, RichText, Sense, Stroke, Vec2};

use crate::audio_engine::{AudioProfileSettings, AudioSystemSnapshot};
use crate::input_lab::InputLabState;
use crate::layout::VIRGOPRO_KEYS;
use crate::mouse_driver::MouseDeviceInfo;
use crate::mouse_protocol::{
    default_mouse_buttons, MouseBattery, MouseButtonBinding, MouseConfig,
};
use crate::profiles::{generate_id, normalize_exe_name, AppConfig, KeyboardProfile};
use crate::protocol::{
    DeviceInfo, DksSegment, GeneralSettings, KeyTravelConfig, SocdPriority, TelemetryEvent,
};
use crate::tray::{SystemTrayController, TrayAction};
use crate::window_monitor::ActiveWindowApp;

use theme::{
    apply_flagship_theme, pill_badge, ACCENT_AMBER, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_ROSE,
    ACCENT_VIOLET, BG_DEEP, BG_SIDEBAR, BG_SURFACE, BG_SURFACE_ALT, BORDER_SUBTLE, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_SECONDARY,
};
use worker::{run_worker_thread, WorkerCmd, WorkerEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum ActiveTab {
    Magnetic,
    AdvancedKeys,
    InputLab,
    Lighting,
    Mouse,
    Audio,
    Profiles,
    System,
}

impl ActiveTab {
    fn shows_keyboard_canvas(self) -> bool {
        matches!(
            self,
            Self::Magnetic | Self::AdvancedKeys | Self::InputLab | Self::Lighting
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum KeyboardViewMode {
    Actuation,
    Heatmap,
    RgbPreview,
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

    // Connection & live device state (Keyboard)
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

    // Live Mouse state (AJAZZ AJ139 V2 MC)
    pub(in crate::app) mouse_connected: bool,
    pub(in crate::app) mouse_status: String,
    pub(in crate::app) mouse_info: MouseDeviceInfo,
    pub(in crate::app) mouse_battery: Option<MouseBattery>,
    pub(in crate::app) mouse_config: MouseConfig,
    pub(in crate::app) mouse_buttons: [MouseButtonBinding; 8],

    // Live Audio state (Windows Core Audio / L80 Headset / Noisy Cube)
    pub(in crate::app) audio_snapshot: AudioSystemSnapshot,
    pub(in crate::app) audio_profile_edit: AudioProfileSettings,
    audio_fast_poll_active: bool,

    // UI state
    pub(in crate::app) active_tab: ActiveTab,
    pub(in crate::app) kb_view_mode: KeyboardViewMode,
    pub(in crate::app) selected_keys: HashSet<u8>,
    pub(in crate::app) drag_select_start: Option<Pos2>,
    pub(in crate::app) drag_select_current: Option<Pos2>,
    pub(in crate::app) live_test_active: bool,
    pub(in crate::app) calibration_active: bool,
    pub(in crate::app) live_depths: HashMap<u8, f32>,
    pub(in crate::app) live_adc: HashMap<u8, u16>,
    pub(in crate::app) calibrated_keys: HashSet<u8>,
    pub(in crate::app) recent_pressed: VecDeque<(u8, f32)>,
    pub(in crate::app) preview_depth_mm: f32,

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
        apply_flagship_theme(&cc.egui_ctx);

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
        let _ = cmd_tx.send(WorkerCmd::MouseConnect);
        let _ = cmd_tx.send(WorkerCmd::AudioRefresh);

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
            mouse_connected: false,
            mouse_status: "Procurando mouse AJAZZ AJ139 V2 MC...".to_string(),
            mouse_info: MouseDeviceInfo {
                connection_mode: "Offline".to_string(),
                firmware_version: "0.0.0".to_string(),
                product_string: "AJAZZ AJ139 V2 MC".to_string(),
                online: false,
            },
            mouse_battery: None,
            mouse_config: MouseConfig::default(),
            mouse_buttons: default_mouse_buttons(),
            audio_snapshot: AudioSystemSnapshot::default(),
            audio_profile_edit: AudioProfileSettings::default(),
            audio_fast_poll_active: false,
            active_tab: ActiveTab::Magnetic,
            kb_view_mode: KeyboardViewMode::Actuation,
            selected_keys: selected,
            drag_select_start: None,
            drag_select_current: None,
            live_test_active: false,
            calibration_active: false,
            live_depths: HashMap::new(),
            live_adc: HashMap::new(),
            calibrated_keys: HashSet::new(),
            recent_pressed: VecDeque::new(),
            preview_depth_mm: 0.0,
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
            dks_row_keys: [Some(17), Some(45), None, None],
            dks_row_presets: [
                DksRowPreset::HoldFull,
                DksRowPreset::HoldBottom,
                DksRowPreset::Off,
                DksRowPreset::Off,
            ],
            mt_target_key: 30,
            mt_hold_key: 60,
            mt_tap_key: 0,
            mt_hold_ms: 200,
            tgl_target_key: 45,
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
            if let Some(ref mcfg) = prof.mouse_config {
                self.mouse_config = mcfg.clone();
            }
            if let Some(ref mbtns) = prof.mouse_buttons {
                if mbtns.len() == 8 {
                    self.mouse_buttons.copy_from_slice(mbtns);
                }
            }
            if let Some(ref aud) = prof.audio {
                self.audio_profile_edit = aud.clone();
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
            mouse_config: if self.mouse_connected {
                Some(self.mouse_config.clone())
            } else {
                None
            },
            mouse_buttons: if self.mouse_connected {
                Some(self.mouse_buttons.to_vec())
            } else {
                None
            },
            audio: Some(self.audio_profile_edit.clone()),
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
            format!("Perfil '{}' salvo (Teclado + Mouse + Áudio).", final_name),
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
                    self.connection_status = format!("FW v{} · {} teclas", info.firmware_version, info.key_size);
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
                WorkerEvent::MouseConnected {
                    info,
                    battery,
                    config,
                    buttons,
                } => {
                    self.mouse_connected = true;
                    self.mouse_status = format!("{} · FW v{}", info.connection_mode, info.firmware_version);
                    self.mouse_info = info;
                    self.mouse_battery = battery;
                    self.mouse_config = config;
                    self.mouse_buttons = buttons;
                    self.set_toast(true, "Mouse AJAZZ AJ139 V2 MC sincronizado!");
                }
                WorkerEvent::MouseDisconnected(reason) => {
                    self.mouse_connected = false;
                    self.mouse_battery = None;
                    self.mouse_status = reason;
                }
                WorkerEvent::MouseBatteryUpdated(bat) => {
                    self.mouse_battery = Some(bat);
                }
                WorkerEvent::MouseConfigSynced(cfg) => {
                    self.mouse_config = cfg;
                }
                WorkerEvent::MouseButtonsSynced(btns) => {
                    self.mouse_buttons = btns;
                }
                WorkerEvent::AudioUpdated(snap) => {
                    self.audio_snapshot = snap;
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
                    mouse_config,
                    mouse_buttons,
                    audio,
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
                    if let Some(mcfg) = mouse_config {
                        self.mouse_config = mcfg;
                    }
                    if let Some(mbtns) = mouse_buttons {
                        self.mouse_buttons = mbtns;
                    }
                    if let Some(aud) = audio {
                        self.audio_profile_edit = aud;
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

    fn render_sidebar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // Brand emblem header
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let (icon_rect, _) = ui.allocate_exact_size(Vec2::new(34.0, 34.0), Sense::hover());
            let p = ui.painter_at(icon_rect);
            p.rect(
                icon_rect,
                CornerRadius::same(9),
                Color32::from_rgb(16, 38, 52),
                Stroke::new(1.4_f32, ACCENT_CYAN),
                egui::StrokeKind::Inside,
            );
            // Stylized Hall switch glyph inside brand badge
            p.rect_filled(
                Rect::from_center_size(icon_rect.center() - Vec2::new(0.0, 4.0), Vec2::new(16.0, 7.0)),
                CornerRadius::same(2),
                ACCENT_CYAN,
            );
            p.rect_filled(
                Rect::from_center_size(icon_rect.center() + Vec2::new(0.0, 5.0), Vec2::new(10.0, 6.0)),
                CornerRadius::same(2),
                ACCENT_VIOLET,
            );

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(
                    RichText::new("VIRGOPRO HUB")
                        .size(15.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.label(
                    RichText::new("MULTI-DEVICE SUITE")
                        .size(9.5)
                        .monospace()
                        .color(ACCENT_CYAN),
                );
            });
        });

        ui.add_space(12.0);
        ui.label(
            RichText::new("PERIFÉRICOS & HUB")
                .size(10.0)
                .strong()
                .color(TEXT_MUTED),
        );
        ui.add_space(4.0);

        let nav_items = [
            (ActiveTab::Magnetic, "⚡", "Switches", "Atuação & Rapid Trigger"),
            (ActiveTab::AdvancedKeys, "🎯", "Avançado", "DKS · MT · TGL · SOCD"),
            (ActiveTab::InputLab, "📊", "Input Lab", "Curva Hall & Strafe"),
            (ActiveTab::Lighting, "🌈", "Iluminação", "19 Modos & Por Tecla"),
            (ActiveTab::Mouse, "🖱", "Mouse", "AJ139 V2 MC · DPI/Sensor"),
            (ActiveTab::Audio, "🎧", "Fone & Áudio", "L80 · Mixer · AGC · VU"),
            (ActiveTab::Profiles, "🔄", "Perfis", "Auto-Switch Unificado"),
            (ActiveTab::System, "⚙️", "Sistema", "Hardware & Diagnóstico"),
        ];

        for (tab, icon, title, subtitle) in nav_items {
            let selected = self.active_tab == tab;
            let desired = Vec2::new(ui.available_width(), 44.0);
            let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
            let painter = ui.painter_at(rect);

            let bg = if selected {
                Color32::from_rgba_unmultiplied(34, 211, 238, 22)
            } else if resp.hovered() {
                BG_SURFACE_ALT
            } else {
                Color32::TRANSPARENT
            };
            let border = if selected {
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(34, 211, 238, 95))
            } else {
                Stroke::NONE
            };

            painter.rect(rect, CornerRadius::same(10), bg, border, egui::StrokeKind::Inside);

            if selected {
                let pill = Rect::from_min_max(
                    Pos2::new(rect.min.x + 2.0, rect.min.y + 8.0),
                    Pos2::new(rect.min.x + 5.5, rect.max.y - 8.0),
                );
                painter.rect_filled(pill, CornerRadius::same(2), ACCENT_CYAN);
            }

            painter.text(
                Pos2::new(rect.min.x + 18.0, rect.center().y),
                egui::Align2::CENTER_CENTER,
                icon,
                egui::FontId::proportional(15.0),
                if selected { ACCENT_CYAN } else { TEXT_SECONDARY },
            );
            painter.text(
                Pos2::new(rect.min.x + 36.0, rect.min.y + 14.0),
                egui::Align2::LEFT_CENTER,
                title,
                egui::FontId::proportional(13.0),
                if selected { TEXT_PRIMARY } else { TEXT_SECONDARY },
            );
            painter.text(
                Pos2::new(rect.min.x + 36.0, rect.min.y + 30.0),
                egui::Align2::LEFT_CENTER,
                subtitle,
                egui::FontId::proportional(10.0),
                TEXT_MUTED,
            );

            if resp.clicked() {
                self.active_tab = tab;
            }
            ui.add_space(2.0);
        }

        // Bottom multi-device hardware status card pinned at bottom of sidebar
        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
            ui.add_space(4.0);
            egui::Frame::new()
                .fill(BG_SURFACE)
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());

                    // Keyboard line
                    ui.horizontal(|ui| {
                        let col = if self.connected { ACCENT_EMERALD } else { ACCENT_AMBER };
                        ui.label(
                            RichText::new(if self.connected { "●" } else { "○" })
                                .size(10.0)
                                .color(col),
                        );
                        ui.label(RichText::new("Virgo Pro").size(11.0).strong().color(TEXT_PRIMARY));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(if self.connected {
                                    format!("v{}", self.device_info.firmware_version)
                                } else {
                                    "Offline".to_string()
                                })
                                .size(10.0)
                                .monospace()
                                .color(TEXT_MUTED),
                            );
                        });
                    });

                    // Mouse line
                    ui.horizontal(|ui| {
                        let col = if self.mouse_connected { ACCENT_EMERALD } else { ACCENT_AMBER };
                        ui.label(
                            RichText::new(if self.mouse_connected { "●" } else { "○" })
                                .size(10.0)
                                .color(col),
                        );
                        ui.label(RichText::new("AJ139 V2").size(11.0).strong().color(TEXT_PRIMARY));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let badge = if self.mouse_connected {
                                match self.mouse_battery {
                                    Some(b) if b.charging => format!("⚡{}%", b.percent),
                                    Some(b) => format!("{}%", b.percent),
                                    None => "2.4G".to_string(),
                                }
                            } else {
                                "Offline".to_string()
                            };
                            ui.label(
                                RichText::new(badge)
                                    .size(10.0)
                                    .monospace()
                                    .color(if self.mouse_connected { ACCENT_CYAN } else { TEXT_MUTED }),
                            );
                        });
                    });

                    // Headset L80 line
                    let l80_ep = self
                        .audio_snapshot
                        .render_endpoints
                        .iter()
                        .find(|e| e.is_l80);
                    ui.horizontal(|ui| {
                        let col = if l80_ep.is_some() { ACCENT_EMERALD } else { ACCENT_AMBER };
                        ui.label(
                            RichText::new(if l80_ep.is_some() { "●" } else { "○" })
                                .size(10.0)
                                .color(col),
                        );
                        ui.label(RichText::new("Fone L80").size(11.0).strong().color(TEXT_PRIMARY));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let badge = match l80_ep {
                                Some(ep) if ep.muted => "Mudo".to_string(),
                                Some(ep) => format!("{:.0}%", ep.volume_percent),
                                None => "Offline".to_string(),
                            };
                            ui.label(
                                RichText::new(badge)
                                    .size(10.0)
                                    .monospace()
                                    .color(if l80_ep.is_some() { ACCENT_VIOLET } else { TEXT_MUTED }),
                            );
                        });
                    });

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.small_button("↻ Sync").on_hover_text("Sincronizar todos os periféricos").clicked() {
                            let _ = self.cmd_tx.send(if self.connected {
                                WorkerCmd::RefreshAll
                            } else {
                                WorkerCmd::Connect
                            });
                            let _ = self.cmd_tx.send(if self.mouse_connected {
                                WorkerCmd::MouseRefresh
                            } else {
                                WorkerCmd::MouseConnect
                            });
                            let _ = self.cmd_tx.send(WorkerCmd::AudioRefresh);
                        }
                        if ui.small_button("📥 Bandeja").clicked() {
                            self.window_visible = false;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                        }
                    });
                });
        });
    }

    fn render_workspace_header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let (title, badge_txt, badge_col) = match self.active_tab {
                ActiveTab::Magnetic => ("Switches Magnéticos", "HALL 0.1mm", ACCENT_CYAN),
                ActiveTab::AdvancedKeys => ("Teclas Avançadas", "DKS · MT · TGL · SOCD", ACCENT_VIOLET),
                ActiveTab::InputLab => ("Input Lab & Telemetria", "TEMPO REAL", ACCENT_EMERALD),
                ActiveTab::Lighting => ("Iluminação RGB", "19 MODOS + CUSTOM", ACCENT_ROSE),
                ActiveTab::Mouse => ("Mouse AJAZZ AJ139 V2 MC", "2.4G · 26K DPI · PRO", ACCENT_CYAN),
                ActiveTab::Audio => ("Fone L80 & Central de Áudio", "WASAPI · AGC · MIXER", ACCENT_VIOLET),
                ActiveTab::Profiles => ("Perfis & Auto-Switch", "MULTI-DISPOSITIVO", ACCENT_EMERALD),
                ActiveTab::System => ("Sistema & Hardware", "DIAGNÓSTICO", TEXT_SECONDARY),
            };

            ui.label(RichText::new(title).size(20.0).strong().color(TEXT_PRIMARY));
            pill_badge(ui, badge_txt, badge_col);

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Quick Auto-Switch toggle
                let mut auto_en = self.config.auto_switch_enabled;
                if ui
                    .checkbox(&mut auto_en, "Auto-Switch")
                    .on_hover_text("Troca automática de perfil ao focar jogos/apps")
                    .changed()
                {
                    self.config.auto_switch_enabled = auto_en;
                    self.save_config_and_sync();
                }

                // Active profile quick selector
                if !self.config.profiles.is_empty() {
                    let current_name = self
                        .config
                        .active_profile_id
                        .as_deref()
                        .and_then(|id| self.config.find_profile(id))
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| "Selecionar".to_string());
                    let mut chosen: Option<String> = None;
                    egui::ComboBox::from_id_salt("header_profile_combo")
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
    }
}

impl eframe::App for VirgoProApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_events(ctx);

        let want_audio_fast = self.active_tab == ActiveTab::Audio;
        if want_audio_fast != self.audio_fast_poll_active {
            self.audio_fast_poll_active = want_audio_fast;
            let _ = self.cmd_tx.send(WorkerCmd::AudioSetFastPoll(want_audio_fast));
            if want_audio_fast {
                let _ = self.cmd_tx.send(WorkerCmd::AudioRefresh);
            }
        }

        if self.live_test_active || self.calibration_active {
            ctx.request_repaint_after(Duration::from_millis(16));
        } else if self.audio_fast_poll_active {
            ctx.request_repaint_after(Duration::from_millis(100));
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

        // Left navigation sidebar
        egui::SidePanel::left("nav_sidebar")
            .resizable(false)
            .exact_width(218.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                self.render_sidebar(ui, ctx);
            });

        // Subtle bottom status / toast bar
        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                egui::Frame::new()
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(16, 6)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some((ok, ref msg, when)) = self.toast {
                        if when.elapsed() < Duration::from_secs(6) {
                            let col = if ok { ACCENT_EMERALD } else { ACCENT_ROSE };
                            ui.label(RichText::new(msg).size(12.0).color(col));
                        }
                    } else {
                        ui.label(
                            RichText::new("Dica: clique e arraste sobre o teclado para selecionar várias teclas ao mesmo tempo.")
                                .size(11.5)
                                .color(TEXT_MUTED),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(ref fg) = self.current_foreground_app {
                            ui.label(
                                RichText::new(format!("Foco: {}", fg.exe_name))
                                    .size(11.5)
                                    .monospace()
                                    .color(TEXT_MUTED),
                            );
                        }
                    });
                });
            });

        // Main workspace
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(BG_DEEP)
                    .inner_margin(Margin::same(16)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.render_workspace_header(ui);
                    ui.add_space(12.0);
                    if self.active_tab.shows_keyboard_canvas() {
                        self.render_keyboard_canvas(ui);
                        ui.add_space(14.0);
                    }

                    match self.active_tab {
                        ActiveTab::Magnetic => self.render_magnetic_tab(ui),
                        ActiveTab::AdvancedKeys => self.render_advanced_keys_tab(ui),
                        ActiveTab::InputLab => self.render_input_lab_tab(ui),
                        ActiveTab::Lighting => self.render_lighting_tab(ui),
                        ActiveTab::Mouse => self.render_mouse_tab(ui),
                        ActiveTab::Audio => self.render_audio_tab(ui),
                        ActiveTab::Profiles => self.render_profiles_tab(ui),
                        ActiveTab::System => self.render_system_tab(ui),
                    }
                });
            });
    }
}
