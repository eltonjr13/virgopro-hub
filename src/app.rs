use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, RichText, Sense, Stroke, Vec2};

use crate::hid_driver::VirgoProDevice;
use crate::input_lab::{InputLabState, StrafeRating};
use crate::layout::{action_label, find_key, key_label, VIRGOPRO_KEYS};
use crate::profiles::{
    generate_id, normalize_exe_name, AppConfig, AutoSwitchRule, KeyboardProfile,
};
use crate::protocol::{
    encode_advanced_keys, parse_advanced_keys, AdvancedKeyEntry, DeviceInfo, DksBinding, DksRow,
    DksSegment, GeneralSettings, KeyAction, KeyTravelConfig, ModTapBinding, RapidShiftBinding,
    SocdBinding, SocdPriority, TelemetryDecoder, TelemetryEvent, ToggleBinding, LIGHT_MODES,
};
use crate::tray::{SystemTrayController, TrayAction};
use crate::window_monitor::{get_foreground_app, ActiveWindowApp};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Magnetic,
    AdvancedKeys,
    InputLab,
    Lighting,
    Profiles,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AdvancedSubMode {
    Socd,
    RapidShift,
    Dks,
    ModTap,
    Toggle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DksRowPreset {
    Off,
    HoldFull,     // 0 -> 3 (Press Start to Release End)
    HoldBottom,   // 1 -> 2 (Bottom Out to Release Start)
    HoldPress,    // 0 -> 1 (Press Start to Bottom Out)
    TapStart,     // 0 -> 0
    TapBottom,    // 1 -> 1
    TapReleaseUp, // 3 -> 3
}

impl DksRowPreset {
    fn label(self) -> &'static str {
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

    fn to_segments(self) -> Vec<DksSegment> {
        match self {
            Self::Off => Vec::new(),
            Self::HoldFull => vec![DksSegment { start_stage: 0, end_stage: 3 }],
            Self::HoldBottom => vec![DksSegment { start_stage: 1, end_stage: 2 }],
            Self::HoldPress => vec![DksSegment { start_stage: 0, end_stage: 1 }],
            Self::TapStart => vec![DksSegment { start_stage: 0, end_stage: 0 }],
            Self::TapBottom => vec![DksSegment { start_stage: 1, end_stage: 1 }],
            Self::TapReleaseUp => vec![DksSegment { start_stage: 3, end_stage: 3 }],
        }
    }

    const ALL: [Self; 7] = [
        Self::Off,
        Self::HoldFull,
        Self::HoldBottom,
        Self::HoldPress,
        Self::TapStart,
        Self::TapBottom,
        Self::TapReleaseUp,
    ];
}

#[derive(Debug, Clone)]
enum WorkerCmd {
    Connect,
    RefreshAll,
    WriteGeneral(GeneralSettings),
    WriteKeyTravels(Vec<u8>),
    WriteCustomRgb(Vec<u8>),
    WriteAdvanced { keymap: Vec<u8>, advanced: Vec<u8> },
    ApplyProfile(KeyboardProfile),
    SetLiveTest(bool),
    SetCalibration(bool),
    SyncAutoSwitch(AppConfig),
    Shutdown,
}

#[derive(Debug, Clone)]
enum WorkerEvent {
    Connected {
        info: DeviceInfo,
        interface_label: String,
        general: GeneralSettings,
        key_travels: Vec<u8>,
        custom_rgb: Vec<u8>,
        default_keymap: Vec<u8>,
        keymap: Vec<u8>,
        advanced_keys: Vec<u8>,
    },
    Disconnected(String),
    TelemetryBatch(Vec<TelemetryEvent>),
    ActiveAppChanged(ActiveWindowApp),
    AutoSwitched {
        profile_id: String,
        profile_name: String,
        exe_name: String,
        general: GeneralSettings,
        key_travels: Vec<u8>,
        custom_rgb: Vec<u8>,
        keymap: Option<Vec<u8>>,
        advanced_keys: Option<Vec<u8>>,
    },
    Toast {
        ok: bool,
        msg: String,
    },
}

pub struct VirgoProApp {
    cmd_tx: Sender<WorkerCmd>,
    evt_rx: Receiver<WorkerEvent>,
    tray: Option<SystemTrayController>,
    force_quit: bool,
    window_visible: bool,

    // Connection & live device state
    connected: bool,
    connection_status: String,
    interface_label: String,
    device_info: DeviceInfo,
    general: GeneralSettings,
    key_travels: Vec<u8>,
    custom_rgb: Vec<u8>,
    default_keymap: Vec<u8>,
    keymap: Vec<u8>,
    advanced_keys: Vec<u8>,

    // UI state
    active_tab: ActiveTab,
    selected_keys: HashSet<u8>,
    live_test_active: bool,
    calibration_active: bool,
    live_depths: HashMap<u8, f32>,
    live_adc: HashMap<u8, u16>,
    calibrated_keys: HashSet<u8>,
    recent_pressed: VecDeque<(u8, f32)>,

    // Input Lab & Counter-Strafe Trainer
    input_lab: InputLabState,
    lab_auto_follow_key: bool,

    // Magnetic editor staging values (for currently selected keys)
    edit_actuation_mm: f32,
    edit_release_mm: f32,
    edit_rt_enabled: bool,
    edit_rt_press_mm: f32,
    edit_rt_release_mm: f32,
    edit_deadzone_mm: f32,

    // RGB editor state
    rgb_picker: [u8; 3],
    per_key_picker: [u8; 3],

    // Advanced Keys builder state
    adv_submode: AdvancedSubMode,
    // SOCD / RS
    socd_key1: u8,
    socd_key2: u8,
    socd_priority: SocdPriority,
    // DKS
    dks_target_key: u8,
    dks_low_mm: f32,
    dks_high_mm: f32,
    dks_row_keys: [Option<u8>; 4],
    dks_row_presets: [DksRowPreset; 4],
    // Mod Tap (MT)
    mt_target_key: u8,
    mt_hold_key: u8,
    mt_tap_key: u8,
    mt_hold_ms: u16,
    // Toggle (TGL)
    tgl_target_key: u8,
    tgl_action_key: u8,
    tgl_hold_ms: u16,

    // Profiles & Auto-switch state
    config: AppConfig,
    new_profile_name: String,
    new_rule_exe: String,
    new_rule_profile_id: String,
    import_export_path: String,
    current_foreground_app: Option<ActiveWindowApp>,
    recent_apps: VecDeque<String>,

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

    fn set_toast(&mut self, ok: bool, msg: impl Into<String>) {
        self.toast = Some((ok, msg.into(), Instant::now()));
    }

    fn save_config_and_sync(&mut self) {
        if let Err(e) = self.config.save() {
            self.set_toast(false, e);
        }
        let _ = self.cmd_tx.send(WorkerCmd::SyncAutoSwitch(self.config.clone()));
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

    fn sync_editor_from_selection(&mut self) {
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
        // Keep DKS / MT / TGL target keys synced when clicking single key on Advanced tab
        if self.selected_keys.len() == 1 {
            self.dks_target_key = first_idx;
            self.mt_target_key = first_idx;
            self.tgl_target_key = first_idx;
            if !self.lab_auto_follow_key {
                self.input_lab.watched_key = first_idx;
            }
        }
    }

    fn apply_travel_to_selected(&mut self) {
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

    fn apply_travel_preset(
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

    fn apply_profile_by_id(&mut self, profile_id: &str) {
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

    fn capture_current_as_profile(&mut self, name: String) {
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
        self.set_toast(true, format!("Perfil '{}' salvo do estado atual.", final_name));
    }

    fn toggle_live_test(&mut self, enable: bool) {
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

    fn toggle_calibration(&mut self, enable: bool) {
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
                        self.recent_apps
                            .retain(|x| normalize_exe_name(x) != norm);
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

        // Poll system tray actions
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
                            .on_hover_text("Troca automaticamente de perfil ao focar jogos/apps configurados")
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

    fn render_keyboard_canvas(&mut self, ui: &mut egui::Ui) {
        let adv_entries = parse_advanced_keys(&self.keymap, &self.advanced_keys);
        let mut adv_badges: HashMap<u8, (&'static str, Color32)> = HashMap::new();
        for entry in &adv_entries {
            let (label, color) = match entry {
                AdvancedKeyEntry::Socd(_) => ("SOCD", Color32::from_rgb(250, 204, 21)),
                AdvancedKeyEntry::RapidShift(_) => ("RS", Color32::from_rgb(251, 146, 60)),
                AdvancedKeyEntry::Dks(_) => ("DKS", Color32::from_rgb(56, 217, 245)),
                AdvancedKeyEntry::ModTap(_) => ("MT", Color32::from_rgb(52, 211, 153)),
                AdvancedKeyEntry::Toggle(_) => ("TGL", Color32::from_rgb(244, 114, 182)),
            };
            for k in entry.key_indices() {
                adv_badges.insert(k, (label, color));
            }
        }

        egui::Frame::new()
            .fill(Color32::from_rgb(14, 18, 27))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 70)))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if self.calibration_active {
                        ui.label(
                            RichText::new(format!(
                                "🧲 MODO CALIBRAÇÃO ATIVO  •  {}/{} teclas confirmadas pelo sensor Hall",
                                self.calibrated_keys.len(),
                                VIRGOPRO_KEYS.len()
                            ))
                            .strong()
                            .color(Color32::from_rgb(74, 222, 128)),
                        );
                    } else {
                        ui.label(
                            RichText::new(format!(
                                "Pichau Virgo Pro 65%  •  {} tecla(s) selecionada(s)",
                                self.selected_keys.len()
                            ))
                            .strong()
                            .color(Color32::from_rgb(200, 212, 232)),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Limpar").clicked() {
                            self.selected_keys.clear();
                        }
                        if ui.small_button("Setas").clicked() {
                            self.selected_keys = [58, 72, 73, 74].into_iter().collect();
                            self.sync_editor_from_selection();
                        }
                        if ui.small_button("WASD").clicked() {
                            self.selected_keys = [17, 31, 32, 33].into_iter().collect();
                            self.sync_editor_from_selection();
                        }
                        if ui.small_button("Todas").clicked() {
                            self.selected_keys = VIRGOPRO_KEYS.iter().map(|k| k.index).collect();
                            self.sync_editor_from_selection();
                        }
                    });
                });
                ui.add_space(8.0);

                let avail_w = ui.available_width().clamp(620.0, 1120.0);
                let gap = 4.0f32;
                let unit_w = (avail_w - gap * 15.0) / 16.0;
                let key_h = (unit_w * 0.92).clamp(38.0, 56.0);
                let total_h = key_h * 5.0 + gap * 4.0;

                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(avail_w, total_h), Sense::hover());
                let painter = ui.painter_at(rect);

                let ctrl_held = ui.input(|i| i.modifiers.ctrl || i.modifiers.shift);
                let max_travel = self.device_info.max_travel_mm().max(3.5);
                let step = self.device_info.key_step_mm;
                let show_custom_rgb = self.active_tab == ActiveTab::Lighting;

                let mut row_x = [0.0f32; 5];
                let mut clicked_key: Option<u8> = None;

                for key in VIRGOPRO_KEYS {
                    let r = key.row as usize;
                    let w = key.width_u * unit_w + (key.width_u - 1.0).max(0.0) * gap;
                    let x = rect.min.x + row_x[r];
                    let y = rect.min.y + (r as f32) * (key_h + gap);
                    row_x[r] += w + gap;

                    let key_rect = Rect::from_min_size(egui::pos2(x, y), Vec2::new(w, key_h));
                    let resp = ui.interact(
                        key_rect,
                        ui.id().with(("vkey", key.index)),
                        Sense::click(),
                    );
                    if resp.clicked() {
                        clicked_key = Some(key.index);
                    }

                    let is_selected = self.selected_keys.contains(&key.index);
                    let is_calibrated = self.calibrated_keys.contains(&key.index);
                    let off = (key.index as usize) * 10;
                    let travel_cfg = if off + 10 <= self.key_travels.len() {
                        Some(KeyTravelConfig::decode(&self.key_travels[off..off + 10]))
                    } else {
                        None
                    };

                    // Base keycap color
                    let mut bg = Color32::from_rgb(27, 33, 48);
                    if self.calibration_active {
                        if is_calibrated {
                            bg = Color32::from_rgb(18, 72, 46);
                        } else if self.live_adc.contains_key(&key.index) {
                            bg = Color32::from_rgb(48, 56, 26);
                        }
                    } else if show_custom_rgb
                        && ((key.index as usize) * 3 + 2) < self.custom_rgb.len()
                    {
                        let base = (key.index as usize) * 3;
                        let cr = self.custom_rgb[base];
                        let cg = self.custom_rgb[base + 1];
                        let cb = self.custom_rgb[base + 2];
                        if cr > 0 || cg > 0 || cb > 0 {
                            bg = Color32::from_rgb(
                                (cr as u16 / 2 + 24).min(255) as u8,
                                (cg as u16 / 2 + 24).min(255) as u8,
                                (cb as u16 / 2 + 24).min(255) as u8,
                            );
                        }
                    } else if resp.hovered() {
                        bg = Color32::from_rgb(38, 48, 68);
                    }

                    let border = if self.calibration_active && is_calibrated {
                        Stroke::new(2.0_f32, Color32::from_rgb(34, 197, 94))
                    } else if is_selected {
                        Stroke::new(2.0_f32, Color32::from_rgb(56, 217, 245))
                    } else if travel_cfg.map(|c| c.rapid_trigger_en).unwrap_or(false) {
                        Stroke::new(1.2_f32, Color32::from_rgb(168, 85, 247))
                    } else {
                        Stroke::new(1.0_f32, Color32::from_rgb(54, 65, 90))
                    };

                    painter.rect(
                        key_rect,
                        CornerRadius::same(6),
                        bg,
                        border,
                        egui::StrokeKind::Inside,
                    );

                    // Live Hall depth bar overlay
                    if let Some(&depth) = self.live_depths.get(&key.index) {
                        if depth > 0.02 {
                            let frac = (depth / max_travel).clamp(0.0, 1.0);
                            let fill_h = key_rect.height() * frac;
                            let fill_rect = Rect::from_min_max(
                                egui::pos2(key_rect.min.x + 2.0, key_rect.max.y - fill_h),
                                egui::pos2(key_rect.max.x - 2.0, key_rect.max.y - 2.0),
                            );
                            painter.rect_filled(
                                fill_rect,
                                CornerRadius::same(4),
                                Color32::from_rgba_unmultiplied(56, 217, 245, 110),
                            );
                        }
                    }

                    // Key label
                    painter.text(
                        egui::pos2(key_rect.center().x, key_rect.min.y + 13.0),
                        egui::Align2::CENTER_CENTER,
                        key.label,
                        egui::FontId::proportional(11.5),
                        Color32::from_rgb(235, 242, 255),
                    );

                    // Bottom sub-label: calibration status, advanced badge, or actuation mm
                    if self.calibration_active {
                        let (txt, col) = if is_calibrated {
                            ("✓ OK".to_string(), Color32::from_rgb(74, 222, 128))
                        } else if let Some(adc) = self.live_adc.get(&key.index) {
                            (format!("{}", adc), Color32::from_rgb(250, 204, 21))
                        } else {
                            ("...".to_string(), Color32::from_rgb(110, 122, 146))
                        };
                        painter.text(
                            egui::pos2(key_rect.center().x, key_rect.max.y - 9.0),
                            egui::Align2::CENTER_CENTER,
                            txt,
                            egui::FontId::proportional(9.0),
                            col,
                        );
                    } else if let Some((badge, col)) = adv_badges.get(&key.index) {
                        painter.text(
                            egui::pos2(key_rect.center().x, key_rect.max.y - 9.0),
                            egui::Align2::CENTER_CENTER,
                            *badge,
                            egui::FontId::proportional(9.0),
                            *col,
                        );
                    } else if let Some(cfg) = travel_cfg {
                        let mm = (cfg.press_marker as f32) * step;
                        let txt = if cfg.rapid_trigger_en {
                            format!("{:.2} RT", mm)
                        } else {
                            format!("{:.2}", mm)
                        };
                        let col = if cfg.rapid_trigger_en {
                            Color32::from_rgb(192, 132, 252)
                        } else {
                            Color32::from_rgb(130, 148, 178)
                        };
                        painter.text(
                            egui::pos2(key_rect.center().x, key_rect.max.y - 9.0),
                            egui::Align2::CENTER_CENTER,
                            txt,
                            egui::FontId::proportional(9.0),
                            col,
                        );
                    }
                }

                if let Some(idx) = clicked_key {
                    if ctrl_held {
                        if !self.selected_keys.remove(&idx) {
                            self.selected_keys.insert(idx);
                        }
                    } else {
                        self.selected_keys.clear();
                        self.selected_keys.insert(idx);
                    }
                    self.sync_editor_from_selection();
                }
            });
    }

    fn render_magnetic_tab(&mut self, ui: &mut egui::Ui) {
        let pr_min = self.device_info.pr_min_mm().max(0.05);
        let pr_max = self.device_info.pr_max_mm().max(pr_min + 0.1);
        let fast_min = self.device_info.fast_pr_min_mm().max(0.01);
        let fast_max = self.device_info.fast_pr_max_mm().max(fast_min + 0.1);
        let dz_max = self.device_info.deadzone_max_mm().max(0.5);
        let step = self.device_info.key_step_mm as f64;
        let dec = self.device_info.decimals();

        ui.columns(2, |cols| {
            // Left column: Actuation + Rapid Trigger
            egui::Frame::new()
                .fill(Color32::from_rgb(18, 22, 34))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 70)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .show(&mut cols[0], |ui| {
                    ui.heading("Atuação & Rapid Trigger");
                    ui.add_space(6.0);

                    let disabled = !self.connected || self.selected_keys.is_empty();
                    ui.add_enabled_ui(!disabled, |ui| {
                        ui.label("Ponto de Atuação (Press):");
                        ui.add(
                            egui::Slider::new(&mut self.edit_actuation_mm, pr_min..=pr_max)
                                .step_by(step)
                                .fixed_decimals(dec)
                                .suffix(" mm"),
                        );

                        ui.label("Ponto de Liberação (Release):");
                        ui.add(
                            egui::Slider::new(&mut self.edit_release_mm, pr_min..=pr_max)
                                .step_by(step)
                                .fixed_decimals(dec)
                                .suffix(" mm"),
                        );

                        ui.label("Deadzone Inferior (Fundo):");
                        ui.add(
                            egui::Slider::new(&mut self.edit_deadzone_mm, 0.0..=dz_max)
                                .step_by(step)
                                .fixed_decimals(dec)
                                .suffix(" mm"),
                        );

                        ui.separator();

                        ui.checkbox(
                            &mut self.edit_rt_enabled,
                            RichText::new("Ativar Rapid Trigger Contínuo (RT)")
                                .strong()
                                .color(Color32::from_rgb(192, 132, 252)),
                        );

                        ui.add_enabled_ui(self.edit_rt_enabled, |ui| {
                            ui.label("Sensibilidade RT (Pressionar):");
                            ui.add(
                                egui::Slider::new(&mut self.edit_rt_press_mm, fast_min..=fast_max)
                                    .step_by(step)
                                    .fixed_decimals(dec)
                                    .suffix(" mm"),
                            );

                            ui.label("Sensibilidade RT (Soltar):");
                            ui.add(
                                egui::Slider::new(&mut self.edit_rt_release_mm, fast_min..=fast_max)
                                    .step_by(step)
                                    .fixed_decimals(dec)
                                    .suffix(" mm"),
                            );
                        });

                        ui.add_space(8.0);
                        if ui
                            .button(
                                RichText::new("💾 Aplicar às Teclas Selecionadas")
                                    .strong()
                                    .size(14.0),
                            )
                            .clicked()
                        {
                            self.apply_travel_to_selected();
                        }
                    });

                    ui.separator();
                    ui.label(RichText::new("Presets Rápidos").strong());
                    ui.horizontal_wrapped(|ui| {
                        ui.add_enabled_ui(self.connected, |ui| {
                            let fps_label = format!(
                                "🎯 FPS WASD ({:.2} mm + RT {:.2} mm)",
                                pr_min, fast_min
                            );
                            if ui.button(fps_label).clicked() {
                                self.apply_travel_preset(pr_min, true, fast_min, 0.0, &[17, 31, 32, 33]);
                            }
                            if ui.button("🛡 Protection Mode (Esc/Tab/Win 3.0 mm)").clicked() {
                                self.apply_travel_preset(
                                    pr_max.min(3.0),
                                    false,
                                    fast_min.max(0.10),
                                    0.0,
                                    &[0, 15, 30, 61],
                                );
                            }
                            if ui.button("⌨️ Digitação Geral (2.00 mm)").clicked() {
                                let all: Vec<u8> = VIRGOPRO_KEYS.iter().map(|k| k.index).collect();
                                self.apply_travel_preset(2.00, false, fast_min.max(0.10), 0.0, &all);
                            }
                            if ui.button("↩ Padrão de Fábrica").clicked() {
                                let def = KeyTravelConfig::from_defaults(&self.device_info);
                                let step_mm = self.device_info.key_step_mm;
                                let all: Vec<u8> = VIRGOPRO_KEYS.iter().map(|k| k.index).collect();
                                self.apply_travel_preset(
                                    def.press_marker as f32 * step_mm,
                                    def.rapid_trigger_en,
                                    def.rt_press_marker as f32 * step_mm,
                                    def.base_deadzone as f32 * step_mm,
                                    &all,
                                );
                            }
                        });
                    });
                });

            // Right column: Precision mode + Live Telemetry + Visual Calibration
            egui::Frame::new()
                .fill(Color32::from_rgb(18, 22, 34))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 70)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .show(&mut cols[1], |ui| {
                    ui.heading("Calibração Visual & Telemetria Hall");
                    ui.add_space(6.0);

                    let modes = self.device_info.performance_modes();
                    if !modes.is_empty() {
                        ui.label("Modo de Precisão do Sensor:");
                        ui.horizontal_wrapped(|ui| {
                            let cur = self.general.performance_mode();
                            for m in &modes {
                                let sel = cur == m.protocol_value;
                                if ui
                                    .add_enabled(
                                        self.connected,
                                        egui::Button::new(m.name).selected(sel),
                                    )
                                    .clicked()
                                {
                                    self.general.set_performance_mode(m.protocol_value);
                                    let _ = self
                                        .cmd_tx
                                        .send(WorkerCmd::WriteGeneral(self.general.clone()));
                                }
                            }
                        });
                        ui.separator();
                    }

                    ui.horizontal(|ui| {
                        let btn_text = if self.live_test_active {
                            "⏹ Parar Monitor ao Vivo"
                        } else {
                            "📡 Iniciar Monitor ao Vivo"
                        };
                        if ui
                            .add_enabled(self.connected, egui::Button::new(btn_text))
                            .clicked()
                        {
                            self.toggle_live_test(!self.live_test_active);
                        }

                        let cal_text = if self.calibration_active {
                            "⏹ Finalizar Calibração"
                        } else {
                            "🧲 Calibração Guiada Hall"
                        };
                        if ui
                            .add_enabled(self.connected, egui::Button::new(cal_text))
                            .clicked()
                        {
                            self.toggle_calibration(!self.calibration_active);
                        }
                    });

                    if self.calibration_active {
                        ui.add_space(8.0);
                        let done = self.calibrated_keys.len();
                        let total = VIRGOPRO_KEYS.len();
                        let frac = (done as f32 / total.max(1) as f32).clamp(0.0, 1.0);
                        ui.add(
                            egui::ProgressBar::new(frac)
                                .text(format!("Progresso da Calibração: {} / {} teclas", done, total)),
                        );
                        ui.add_space(4.0);
                        ui.colored_label(
                            Color32::from_rgb(250, 204, 21),
                            "Pressione cada tecla até o fundo por ~1s e solte. As teclas confirmadas pelo sensor ficam VERDES no mapa acima.",
                        );
                    } else {
                        ui.add_space(8.0);
                        ui.label(RichText::new("Leitura em Tempo Real (mm):").strong());
                        if !self.live_test_active {
                            ui.label(
                                RichText::new("Ative o Monitor ao Vivo (ou abra a aba 📊 Input Lab) para ver curvas de atuação e treinar Counter-Strafe.")
                                    .weak(),
                            );
                        } else if self.recent_pressed.is_empty() {
                            ui.label(RichText::new("Pressione qualquer tecla no teclado...").weak());
                        } else {
                            let max_mm = self.device_info.max_travel_mm().max(3.5);
                            for (k_idx, depth) in &self.recent_pressed {
                                let cur_mm = self.live_depths.get(k_idx).copied().unwrap_or(*depth);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("{:>6}", key_label(*k_idx)))
                                            .monospace()
                                            .strong(),
                                    );
                                    let frac = (cur_mm / max_mm).clamp(0.0, 1.0);
                                    ui.add(
                                        egui::ProgressBar::new(frac)
                                            .desired_width(220.0)
                                            .text(format!("{:.2} mm", cur_mm)),
                                    );
                                });
                            }
                        }
                    }
                });
        });
    }

    fn render_advanced_keys_tab(&mut self, ui: &mut egui::Ui) {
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
                            RichText::new("Nenhuma tecla avançada configurada. Use os editores ao lado (DKS, MT, TGL, SOCD ou Rapid Shift) para gravar direto no firmware.")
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
            egui::Slider::new(&mut self.dks_high_mm, (self.dks_low_mm + 0.1).min(pr_max)..=pr_max)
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
                self.dks_target_key = 17; // W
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

    fn render_input_lab_tab(&mut self, ui: &mut egui::Ui) {
        // Header bar to toggle Live Telemetry
        egui::Frame::new()
            .fill(Color32::from_rgb(18, 22, 34))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 70)))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let btn_label = if self.live_test_active {
                        "⏹ Parar Captura Hall ao Vivo"
                    } else {
                        "📡 Iniciar Captura Hall ao Vivo (Input Lab)"
                    };
                    if ui
                        .add_enabled(self.connected, egui::Button::new(RichText::new(btn_label).strong()))
                        .clicked()
                    {
                        self.toggle_live_test(!self.live_test_active);
                    }
                    ui.separator();
                    ui.checkbox(&mut self.lab_auto_follow_key, "Seguir última tecla pressionada");
                    if ui.small_button("🗑 Zerar Estatísticas").clicked() {
                        self.input_lab.clear_stats();
                    }
                });
            });

        ui.add_space(10.0);

        ui.columns(2, |cols| {
            // Left: Live Oscilloscope Waveform Curve
            egui::Frame::new()
                .fill(Color32::from_rgb(18, 22, 34))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 70)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .show(&mut cols[0], |ui| {
                    let watched = self.input_lab.watched_key;
                    let cur_mm = self.live_depths.get(&watched).copied().unwrap_or(0.0);
                    let off = (watched as usize) * 10;
                    let travel_cfg = if off + 10 <= self.key_travels.len() {
                        Some(KeyTravelConfig::decode(&self.key_travels[off..off + 10]))
                    } else {
                        None
                    };
                    let step = self.device_info.key_step_mm;
                    let max_mm = self.device_info.max_travel_mm().max(3.5);

                    ui.horizontal(|ui| {
                        ui.heading(format!("Curva Analógica — Tecla {}", key_label(watched)));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "Atual: {:.2} mm | Pico: {:.2} mm",
                                    cur_mm, self.input_lab.peak_mm
                                ))
                                .monospace()
                                .color(Color32::from_rgb(56, 217, 245)),
                            );
                        });
                    });
                    ui.add_space(6.0);

                    let plot_size = Vec2::new(ui.available_width(), 220.0);
                    let (rect, _) = ui.allocate_exact_size(plot_size, Sense::hover());
                    let painter = ui.painter_at(rect);

                    painter.rect(
                        rect,
                        CornerRadius::same(8),
                        Color32::from_rgb(11, 14, 22),
                        Stroke::new(1.0_f32, Color32::from_rgb(40, 50, 72)),
                        egui::StrokeKind::Inside,
                    );

                    // Horizontal mm grid lines (top = 0.0mm resting, bottom = max_mm bottomed out)
                    let y_for_mm = |mm: f32| -> f32 {
                        let frac = (mm / max_mm).clamp(0.0, 1.0);
                        rect.min.y + 12.0 + frac * (rect.height() - 24.0)
                    };

                    for m in 0..=3 {
                        let y = y_for_mm(m as f32);
                        painter.line_segment(
                            [Pos2::new(rect.min.x + 34.0, y), Pos2::new(rect.max.x - 8.0, y)],
                            Stroke::new(0.6_f32, Color32::from_rgb(32, 40, 58)),
                        );
                        painter.text(
                            Pos2::new(rect.min.x + 6.0, y),
                            egui::Align2::LEFT_CENTER,
                            format!("{}.0", m),
                            egui::FontId::monospace(9.5),
                            Color32::from_rgb(110, 126, 154),
                        );
                    }

                    // Reference actuation & deadzone lines
                    if let Some(cfg) = travel_cfg {
                        let act_mm = cfg.press_marker as f32 * step;
                        let act_y = y_for_mm(act_mm);
                        painter.line_segment(
                            [Pos2::new(rect.min.x + 34.0, act_y), Pos2::new(rect.max.x - 8.0, act_y)],
                            Stroke::new(1.4_f32, Color32::from_rgb(56, 217, 245)),
                        );
                        painter.text(
                            Pos2::new(rect.max.x - 10.0, act_y - 8.0),
                            egui::Align2::RIGHT_CENTER,
                            format!("Atuação {:.2} mm", act_mm),
                            egui::FontId::proportional(10.0),
                            Color32::from_rgb(56, 217, 245),
                        );

                        if cfg.base_deadzone > 0 {
                            let dz_mm = (max_mm - cfg.base_deadzone as f32 * step).max(0.0);
                            let dz_y = y_for_mm(dz_mm);
                            painter.rect_filled(
                                Rect::from_min_max(
                                    Pos2::new(rect.min.x + 34.0, dz_y),
                                    Pos2::new(rect.max.x - 8.0, rect.max.y - 4.0),
                                ),
                                CornerRadius::ZERO,
                                Color32::from_rgba_unmultiplied(245, 158, 11, 35),
                            );
                        }
                    }

                    // Plot waveform polyline over the last 4.0 seconds
                    if self.input_lab.waveform.len() >= 2 {
                        let latest_t = self.input_lab.waveform.back().map(|p| p.0).unwrap_or(0.0);
                        let window_secs = 4.0f64;
                        let left_x = rect.min.x + 34.0;
                        let right_x = rect.max.x - 8.0;
                        let span_x = (right_x - left_x).max(1.0);

                        let pts: Vec<Pos2> = self
                            .input_lab
                            .waveform
                            .iter()
                            .filter(|(t, _)| latest_t - *t <= window_secs)
                            .map(|(t, mm)| {
                                let frac_x = (1.0 - (latest_t - *t) / window_secs) as f32;
                                Pos2::new(left_x + frac_x * span_x, y_for_mm(*mm))
                            })
                            .collect();

                        if pts.len() >= 2 {
                            painter.add(egui::Shape::line(
                                pts,
                                Stroke::new(2.2_f32, Color32::from_rgb(192, 132, 252)),
                            ));
                        }
                    } else {
                        painter.text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "Inicie a captura ao vivo e pressione teclas para ver a curva em tempo real",
                            egui::FontId::proportional(12.0),
                            Color32::from_rgb(120, 135, 160),
                        );
                    }
                });

            // Right: Counter-Strafe Trainer (A <-> D)
            egui::Frame::new()
                .fill(Color32::from_rgb(18, 22, 34))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 70)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .show(&mut cols[1], |ui| {
                    ui.heading("🎯 Counter-Strafe Trainer");
                    ui.add_space(4.0);

                    ui.horizontal(|ui| {
                        ui.label("Par:");
                        egui::ComboBox::from_id_salt("lab_strafe_a")
                            .selected_text(key_label(self.input_lab.strafe_key_a))
                            .width(60.0)
                            .show_ui(ui, |ui| {
                                for k in VIRGOPRO_KEYS {
                                    ui.selectable_value(
                                        &mut self.input_lab.strafe_key_a,
                                        k.index,
                                        k.label,
                                    );
                                }
                            });
                        ui.label("↔");
                        egui::ComboBox::from_id_salt("lab_strafe_b")
                            .selected_text(key_label(self.input_lab.strafe_key_b))
                            .width(60.0)
                            .show_ui(ui, |ui| {
                                for k in VIRGOPRO_KEYS {
                                    ui.selectable_value(
                                        &mut self.input_lab.strafe_key_b,
                                        k.index,
                                        k.label,
                                    );
                                }
                            });
                        ui.label("Limiar:");
                        ui.add(
                            egui::DragValue::new(&mut self.input_lab.trigger_threshold_mm)
                                .speed(0.05)
                                .range(0.1..=3.3)
                                .suffix(" mm"),
                        );
                    });

                    ui.add_space(6.0);
                    // Live A / Overlap / D indicator
                    ui.horizontal(|ui| {
                        let a_col = if self.input_lab.a_down {
                            Color32::from_rgb(56, 217, 245)
                        } else {
                            Color32::from_rgb(60, 72, 95)
                        };
                        let b_col = if self.input_lab.b_down {
                            Color32::from_rgb(192, 132, 252)
                        } else {
                            Color32::from_rgb(60, 72, 95)
                        };
                        ui.colored_label(
                            a_col,
                            RichText::new(format!(
                                "[ {} {:.1}mm ]",
                                key_label(self.input_lab.strafe_key_a),
                                self.input_lab.a_depth_mm
                            ))
                            .strong()
                            .monospace(),
                        );
                        if self.input_lab.a_down && self.input_lab.b_down {
                            ui.colored_label(
                                Color32::from_rgb(248, 113, 113),
                                RichText::new("⚠ OVERLAP").strong(),
                            );
                        } else {
                            ui.label("↔");
                        }
                        ui.colored_label(
                            b_col,
                            RichText::new(format!(
                                "[ {} {:.1}mm ]",
                                key_label(self.input_lab.strafe_key_b),
                                self.input_lab.b_depth_mm
                            ))
                            .strong()
                            .monospace(),
                        );
                    });

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("Perfeitos: {:.0}%", self.input_lab.clean_percent()))
                                .strong()
                                .color(Color32::from_rgb(74, 222, 128)),
                        );
                        ui.separator();
                        ui.label(format!(
                            "Média Overlap: {:.1} ms",
                            self.input_lab.avg_overlap_ms()
                        ));
                        ui.separator();
                        ui.label(format!("Média Gap: {:.1} ms", self.input_lab.avg_gap_ms()));
                    });

                    ui.separator();
                    egui::ScrollArea::vertical()
                        .id_salt("strafe_hist_scroll")
                        .max_height(135.0)
                        .show(ui, |ui| {
                            if self.input_lab.history.is_empty() {
                                ui.label(
                                    RichText::new("Alterne entre A e D com a captura ao vivo ligada para medir overlap/gap em ms.")
                                        .weak(),
                                );
                            }
                            for s in &self.input_lab.history {
                                ui.horizontal(|ui| {
                                    let (badge, col) = match s.rating {
                                        StrafeRating::Perfect => {
                                            ("PERFEITO", Color32::from_rgb(74, 222, 128))
                                        }
                                        StrafeRating::Good => {
                                            ("BOM", Color32::from_rgb(250, 204, 21))
                                        }
                                        StrafeRating::Slow => {
                                            ("LENTO", Color32::from_rgb(248, 113, 113))
                                        }
                                    };
                                    ui.label(
                                        RichText::new(format!("{:<8}", badge))
                                            .strong()
                                            .color(col)
                                            .monospace(),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "{} → {}",
                                            key_label(s.from_key),
                                            key_label(s.to_key)
                                        ))
                                        .monospace(),
                                    );
                                    if s.overlap_ms > 0.0 {
                                        ui.colored_label(
                                            Color32::from_rgb(248, 113, 113),
                                            format!("Overlap {:.1} ms", s.overlap_ms),
                                        );
                                    } else if s.gap_ms > 0.0 {
                                        ui.colored_label(
                                            Color32::from_rgb(250, 204, 21),
                                            format!("Gap {:.1} ms", s.gap_ms),
                                        );
                                    } else {
                                        ui.colored_label(
                                            Color32::from_rgb(74, 222, 128),
                                            "Troca 0.0 ms!",
                                        );
                                    }
                                });
                            }
                        });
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

    fn render_lighting_tab(&mut self, ui: &mut egui::Ui) {
        let cur_mode_id = self.general.light_mode();
        let cur_mode = LIGHT_MODES
            .iter()
            .find(|m| m.id == cur_mode_id)
            .copied()
            .unwrap_or(LIGHT_MODES[0]);

        ui.columns(2, |cols| {
            egui::Frame::new()
                .fill(Color32::from_rgb(18, 22, 34))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 70)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .show(&mut cols[0], |ui| {
                    ui.heading("Efeitos de Iluminação");
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        for m in LIGHT_MODES {
                            let selected = m.id == cur_mode_id;
                            if ui
                                .add_enabled(
                                    self.connected,
                                    egui::Button::new(m.name).selected(selected),
                                )
                                .clicked()
                            {
                                self.general.set_light_mode(m.id);
                                let _ = self
                                    .cmd_tx
                                    .send(WorkerCmd::WriteGeneral(self.general.clone()));
                            }
                        }
                    });
                });

            egui::Frame::new()
                .fill(Color32::from_rgb(18, 22, 34))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 70)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .show(&mut cols[1], |ui| {
                    ui.heading("Ajustes do Efeito");
                    ui.add_space(6.0);

                    let mut changed = false;
                    ui.add_enabled_ui(self.connected, |ui| {
                        if cur_mode.has_brightness {
                            let mut br = self.general.brightness();
                            let max_br = self.device_info.light_rank_max.max(4);
                            if ui
                                .add(egui::Slider::new(&mut br, 0..=max_br).text("Brilho"))
                                .changed()
                            {
                                self.general.set_brightness(br);
                                changed = true;
                            }
                        }

                        if cur_mode.has_speed {
                            let mut sp = self.general.speed_ui();
                            if ui
                                .add(egui::Slider::new(&mut sp, 0..=4).text("Velocidade"))
                                .changed()
                            {
                                self.general.set_speed_ui(sp);
                                changed = true;
                            }
                        }

                        if cur_mode.has_direction {
                            let mut dir = self.general.direction();
                            ui.horizontal(|ui| {
                                ui.label("Direção:");
                                if ui.radio_value(&mut dir, 0, "← Esquerda / Normal").changed() {
                                    self.general.set_direction(dir);
                                    changed = true;
                                }
                                if ui.radio_value(&mut dir, 1, "→ Direita / Reverso").changed() {
                                    self.general.set_direction(dir);
                                    changed = true;
                                }
                            });
                        }

                        if cur_mode.has_rgb {
                            let mut rainbow = self.general.rainbow();
                            if ui.checkbox(&mut rainbow, "Modo Arco-Íris (RGB dinâmico)").changed()
                            {
                                self.general.set_rainbow(rainbow);
                                changed = true;
                            }

                            ui.add_enabled_ui(!rainbow, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label("Cor fixa:");
                                    if ui.color_edit_button_srgb(&mut self.rgb_picker).changed() {
                                        self.general.set_rgb(self.rgb_picker);
                                        changed = true;
                                    }
                                });
                            });
                        }

                        if changed {
                            let _ = self
                                .cmd_tx
                                .send(WorkerCmd::WriteGeneral(self.general.clone()));
                        }

                        ui.separator();
                        ui.label(
                            RichText::new("Pintura RGB por Tecla (Modo Custom #17)").strong(),
                        );
                        ui.horizontal(|ui| {
                            ui.label("Cor das teclas selecionadas:");
                            ui.color_edit_button_srgb(&mut self.per_key_picker);
                            if ui
                                .add_enabled(
                                    !self.selected_keys.is_empty(),
                                    egui::Button::new("🎨 Pintar Selecionadas"),
                                )
                                .clicked()
                            {
                                if self.general.light_mode() != 17 {
                                    self.general.set_light_mode(17);
                                    let _ = self
                                        .cmd_tx
                                        .send(WorkerCmd::WriteGeneral(self.general.clone()));
                                }
                                for &idx in &self.selected_keys {
                                    let base = (idx as usize) * 3;
                                    if base + 2 < self.custom_rgb.len() {
                                        self.custom_rgb[base] = self.per_key_picker[0];
                                        self.custom_rgb[base + 1] = self.per_key_picker[1];
                                        self.custom_rgb[base + 2] = self.per_key_picker[2];
                                    }
                                }
                                let _ = self
                                    .cmd_tx
                                    .send(WorkerCmd::WriteCustomRgb(self.custom_rgb.clone()));
                            }
                        });
                    });
                });
        });
    }

    fn render_profiles_tab(&mut self, ui: &mut egui::Ui) {
        ui.columns(2, |cols| {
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
                        if ui.add_enabled(can_add, egui::Button::new("➕ Regra")).clicked() {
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
                                    RichText::new("Nenhuma regra configurada. Clique em um app recente acima ou digite o .exe de um jogo e vincule a um perfil.")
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

    fn render_system_tab(&mut self, ui: &mut egui::Ui) {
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
                        if ui.checkbox(&mut win_lock, "Bloquear tecla Windows (Win Lock)").changed()
                        {
                            self.general.set_win_lock(win_lock);
                            kb_changed = true;
                        }

                        let mut nkro = self.general.nkro();
                        if ui
                            .checkbox(&mut nkro, "N-Key Rollover completo (Anti-Ghosting global)")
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
                            "{} teclas ({} bytes travel, {} bytes keymap, {} bytes adv)",
                            d.key_size, d.key_travel_size, d.key_rect_size, d.advanced_key_storage_size
                        ));
                        ui.end_row();
                        ui.label("Precisão Hall:");
                        ui.label(format!(
                            "{:.2} mm (curso máx {:.2} mm, atuação {:.2}–{:.2} mm)",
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

fn run_worker_thread(
    cmd_rx: Receiver<WorkerCmd>,
    evt_tx: Sender<WorkerEvent>,
    mut config: AppConfig,
    ctx: egui::Context,
) {
    let mut device: Option<VirgoProDevice> = None;
    let mut live_test_on = false;
    let mut calibration_on = false;
    let mut telemetry_decoder = TelemetryDecoder::default();
    let mut last_window_check = Instant::now() - Duration::from_secs(5);
    let mut last_fg_exe: Option<String> = None;
    let mut last_applied_profile_id: Option<String> = config.active_profile_id.clone();

    loop {
        let mut should_exit = false;
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                WorkerCmd::Shutdown => {
                    if let Some(ref dev) = device {
                        if live_test_on {
                            let _ = dev.set_live_test(false);
                        }
                        if calibration_on {
                            let _ = dev.set_calibration_mode(false);
                        }
                    }
                    should_exit = true;
                    break;
                }
                WorkerCmd::SyncAutoSwitch(new_cfg) => {
                    last_applied_profile_id = new_cfg.active_profile_id.clone();
                    config = new_cfg;
                }
                WorkerCmd::Connect | WorkerCmd::RefreshAll => {
                    if device.is_none() || matches!(cmd, WorkerCmd::Connect) {
                        match VirgoProDevice::connect() {
                            Ok(dev) => {
                                device = Some(dev);
                            }
                            Err(e) => {
                                device = None;
                                let _ = evt_tx.send(WorkerEvent::Disconnected(e.to_string()));
                                ctx.request_repaint();
                                continue;
                            }
                        }
                    }
                    if let Some(ref dev) = device {
                        match read_full_state(dev) {
                            Ok(evt) => {
                                let _ = evt_tx.send(evt);
                            }
                            Err(e) => {
                                device = None;
                                let _ = evt_tx.send(WorkerEvent::Disconnected(e));
                            }
                        }
                        ctx.request_repaint();
                    }
                }
                WorkerCmd::WriteGeneral(gen) => {
                    if let Some(ref dev) = device {
                        match dev.write_general_settings(&gen) {
                            Ok(()) => {
                                let _ = evt_tx.send(WorkerEvent::Toast {
                                    ok: true,
                                    msg: "Configurações aplicadas no teclado.".to_string(),
                                });
                            }
                            Err(e) => {
                                let _ = evt_tx.send(WorkerEvent::Toast {
                                    ok: false,
                                    msg: format!("Erro ao salvar configurações: {}", e),
                                });
                            }
                        }
                        ctx.request_repaint();
                    }
                }
                WorkerCmd::WriteKeyTravels(travels) => {
                    if let Some(ref dev) = device {
                        match dev.write_key_travels(&travels) {
                            Ok(()) => {
                                let _ = evt_tx.send(WorkerEvent::Toast {
                                    ok: true,
                                    msg: "Atuação / Rapid Trigger salvos no teclado!".to_string(),
                                });
                            }
                            Err(e) => {
                                let _ = evt_tx.send(WorkerEvent::Toast {
                                    ok: false,
                                    msg: format!("Erro ao gravar curso magnético: {}", e),
                                });
                            }
                        }
                        ctx.request_repaint();
                    }
                }
                WorkerCmd::WriteCustomRgb(rgb) => {
                    if let Some(ref dev) = device {
                        match dev.write_custom_rgb(&rgb) {
                            Ok(()) => {
                                let _ = evt_tx.send(WorkerEvent::Toast {
                                    ok: true,
                                    msg: "RGB por tecla atualizado!".to_string(),
                                });
                            }
                            Err(e) => {
                                let _ = evt_tx.send(WorkerEvent::Toast {
                                    ok: false,
                                    msg: format!("Erro ao gravar RGB: {}", e),
                                });
                            }
                        }
                        ctx.request_repaint();
                    }
                }
                WorkerCmd::WriteAdvanced { keymap, advanced } => {
                    if let Some(ref dev) = device {
                        let res = dev
                            .write_advanced_keys(&advanced)
                            .and_then(|_| dev.write_keymap(&keymap));
                        match res {
                            Ok(()) => {
                                let _ = evt_tx.send(WorkerEvent::Toast {
                                    ok: true,
                                    msg: "Teclas avançadas (DKS/MT/TGL/SOCD/RS) gravadas no teclado!".to_string(),
                                });
                            }
                            Err(e) => {
                                let _ = evt_tx.send(WorkerEvent::Toast {
                                    ok: false,
                                    msg: format!("Erro ao gravar teclas avançadas: {}", e),
                                });
                            }
                        }
                        ctx.request_repaint();
                    }
                }
                WorkerCmd::ApplyProfile(prof) => {
                    if let Some(ref dev) = device {
                        match apply_profile_to_device(dev, &prof) {
                            Ok(()) => {
                                last_applied_profile_id = Some(prof.id.clone());
                                let _ = evt_tx.send(WorkerEvent::Toast {
                                    ok: true,
                                    msg: format!("Perfil '{}' aplicado ao teclado!", prof.name),
                                });
                            }
                            Err(e) => {
                                let _ = evt_tx.send(WorkerEvent::Toast {
                                    ok: false,
                                    msg: format!("Falha ao aplicar perfil: {}", e),
                                });
                            }
                        }
                        ctx.request_repaint();
                    }
                }
                WorkerCmd::SetLiveTest(en) => {
                    if let Some(ref dev) = device {
                        telemetry_decoder.reset();
                        match dev.set_live_test(en) {
                            Ok(()) => {
                                live_test_on = en;
                                let _ = evt_tx.send(WorkerEvent::Toast {
                                    ok: true,
                                    msg: if en {
                                        "Captura de telemetria Hall ao vivo ativada.".to_string()
                                    } else {
                                        "Captura ao vivo encerrada.".to_string()
                                    },
                                });
                            }
                            Err(e) => {
                                live_test_on = false;
                                let _ = evt_tx.send(WorkerEvent::Toast {
                                    ok: false,
                                    msg: format!("Erro na captura ao vivo: {}", e),
                                });
                            }
                        }
                        ctx.request_repaint();
                    }
                }
                WorkerCmd::SetCalibration(en) => {
                    if let Some(ref dev) = device {
                        telemetry_decoder.reset();
                        match dev.set_calibration_mode(en) {
                            Ok(()) => {
                                calibration_on = en;
                                let _ = evt_tx.send(WorkerEvent::Toast {
                                    ok: true,
                                    msg: if en {
                                        "Calibração guiada iniciada! Pressione cada tecla até o fundo.".to_string()
                                    } else {
                                        "Calibração Hall finalizada!".to_string()
                                    },
                                });
                            }
                            Err(e) => {
                                calibration_on = false;
                                let _ = evt_tx.send(WorkerEvent::Toast {
                                    ok: false,
                                    msg: format!("Erro na calibração: {}", e),
                                });
                            }
                        }
                        ctx.request_repaint();
                    }
                }
            }
        }
        if should_exit {
            break;
        }

        // Poll live Hall travel & calibration reports on Report ID 0x07
        if live_test_on || calibration_on {
            if let Some(ref dev) = device {
                let mut batch = Vec::new();
                for _ in 0..10 {
                    match dev.poll_telemetry(5) {
                        Ok(Some(raw)) => {
                            batch.extend(telemetry_decoder.feed(&raw, dev.device_info.key_step_mm));
                        }
                        Ok(None) => break,
                        Err(_) => break,
                    }
                }
                if !batch.is_empty() {
                    let _ = evt_tx.send(WorkerEvent::TelemetryBatch(batch));
                    ctx.request_repaint();
                }
            }
        }

        // Poll foreground window for Auto-Switch every 400ms
        if last_window_check.elapsed() >= Duration::from_millis(400) {
            last_window_check = Instant::now();
            if let Some(fg) = get_foreground_app() {
                let norm = normalize_exe_name(&fg.exe_name);
                if last_fg_exe.as_deref() != Some(norm.as_str()) {
                    last_fg_exe = Some(norm.clone());
                    let _ = evt_tx.send(WorkerEvent::ActiveAppChanged(fg.clone()));
                    ctx.request_repaint();

                    if norm != "virgopro-hub.exe" {
                        if let Some(target_prof_id) = config.resolve_profile_for_exe(&fg.exe_name) {
                            if last_applied_profile_id.as_deref() != Some(target_prof_id) {
                                if let (Some(ref dev), Some(prof)) =
                                    (&device, config.find_profile(target_prof_id).cloned())
                                {
                                    if apply_profile_to_device(dev, &prof).is_ok() {
                                        last_applied_profile_id = Some(prof.id.clone());
                                        let _ = evt_tx.send(WorkerEvent::AutoSwitched {
                                            profile_id: prof.id,
                                            profile_name: prof.name,
                                            exe_name: fg.exe_name,
                                            general: prof.general,
                                            key_travels: prof.key_travels,
                                            custom_rgb: prof.custom_rgb,
                                            keymap: prof.keymap,
                                            advanced_keys: prof.advanced_keys,
                                        });
                                        ctx.request_repaint();
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        if !live_test_on && !calibration_on {
            thread::sleep(Duration::from_millis(30));
        }
    }
}

fn read_full_state(dev: &VirgoProDevice) -> Result<WorkerEvent, String> {
    let info = dev.read_device_info().map_err(|e| e.to_string())?;
    let general = dev.read_general_settings().map_err(|e| e.to_string())?;
    let key_travels = dev.read_key_travels().map_err(|e| e.to_string())?;
    let custom_rgb = dev
        .read_custom_rgb()
        .unwrap_or_else(|_| vec![0u8; info.key_rect_size]);
    let default_keymap = dev
        .read_default_keymap()
        .unwrap_or_else(|_| vec![0u8; info.key_rect_size]);
    let keymap = dev
        .read_keymap()
        .unwrap_or_else(|_| default_keymap.clone());
    let advanced_keys = dev
        .read_advanced_keys()
        .unwrap_or_else(|_| vec![0u8; info.advanced_key_storage_size]);

    let interface_label = format!(
        "MI_{:02} (UsagePage 0x{:04X}, Usage 0x{:04X})",
        dev.interface_info.interface_number,
        dev.interface_info.usage_page,
        dev.interface_info.usage
    );

    Ok(WorkerEvent::Connected {
        info,
        interface_label,
        general,
        key_travels,
        custom_rgb,
        default_keymap,
        keymap,
        advanced_keys,
    })
}

fn apply_profile_to_device(dev: &VirgoProDevice, prof: &KeyboardProfile) -> Result<(), String> {
    dev.write_general_settings(&prof.general)
        .map_err(|e| e.to_string())?;
    if !prof.key_travels.is_empty() {
        dev.write_key_travels(&prof.key_travels)
            .map_err(|e| e.to_string())?;
    }
    if !prof.custom_rgb.is_empty() {
        dev.write_custom_rgb(&prof.custom_rgb)
            .map_err(|e| e.to_string())?;
    }
    if let Some(ref adv) = prof.advanced_keys {
        if !adv.is_empty() {
            dev.write_advanced_keys(adv).map_err(|e| e.to_string())?;
        }
    }
    if let Some(ref km) = prof.keymap {
        if !km.is_empty() {
            dev.write_keymap(km).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
