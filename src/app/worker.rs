use std::sync::mpsc::{Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui;

use crate::audio_engine::{AudioProfileSettings, AudioSystemSnapshot, WindowsAudioEngine};
use crate::hid_driver::VirgoProDevice;
use crate::mouse_driver::{AjazzMouseDevice, MouseDeviceInfo};
use crate::mouse_protocol::{default_mouse_buttons, MouseBattery, MouseButtonBinding, MouseConfig};
use crate::profiles::{normalize_exe_name, AppConfig, KeyboardProfile};
use crate::protocol::{DeviceInfo, GeneralSettings, TelemetryDecoder, TelemetryEvent};
use crate::window_monitor::{get_foreground_app, ActiveWindowApp};

#[derive(Debug, Clone)]
pub(in crate::app) enum WorkerCmd {
    // Keyboard
    Connect,
    RefreshAll,
    WriteGeneral(GeneralSettings),
    WriteKeyTravels(Vec<u8>),
    WriteCustomRgb(Vec<u8>),
    WriteAdvanced {
        keymap: Vec<u8>,
        advanced: Vec<u8>,
    },
    SetLiveTest(bool),
    SetCalibration(bool),

    // Mouse (AJAZZ AJ139 V2 MC)
    MouseConnect,
    MouseRefresh,
    MouseWriteConfig(MouseConfig),
    MouseWriteButtons([MouseButtonBinding; 8]),
    MouseResetButtons,

    // Audio (Windows Core Audio / L80)
    AudioRefresh,
    AudioSetFastPoll(bool),
    AudioSetEndpointVolume {
        id: String,
        percent: f32,
    },
    AudioSetEndpointMute {
        id: String,
        muted: bool,
    },
    AudioSetEndpointBalance {
        id: String,
        balance: f32,
    },
    AudioSetEndpointAgc {
        id: String,
        enabled: bool,
    },
    AudioSetSessionVolume {
        endpoint_id: String,
        pid: u32,
        percent: f32,
        muted: bool,
    },

    // Unified Multi-Device Profile & Lifecycle
    ApplyProfile(KeyboardProfile),
    SyncAutoSwitch(AppConfig),
    Shutdown,
}

#[derive(Debug, Clone)]
pub(in crate::app) enum WorkerEvent {
    // Keyboard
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

    // Mouse
    MouseConnected {
        info: MouseDeviceInfo,
        battery: Option<MouseBattery>,
        config: MouseConfig,
        buttons: [MouseButtonBinding; 8],
    },
    MouseDisconnected(String),
    MouseBatteryUpdated(MouseBattery),
    MouseConfigSynced(MouseConfig),
    MouseButtonsSynced([MouseButtonBinding; 8]),

    // Audio
    AudioUpdated(AudioSystemSnapshot),

    // Auto-Switch & Notifications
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
        mouse_config: Option<MouseConfig>,
        mouse_buttons: Option<[MouseButtonBinding; 8]>,
        audio: Option<AudioProfileSettings>,
    },
    Toast {
        ok: bool,
        msg: String,
    },
}

/// Dedicated background thread owning all HID devices (Keyboard + Mouse),
/// Windows Core Audio COM engine, and foreground-window Auto-Switch daemon.
pub(in crate::app) fn run_worker_thread(
    cmd_rx: Receiver<WorkerCmd>,
    evt_tx: Sender<WorkerEvent>,
    mut config: AppConfig,
    ctx: egui::Context,
) {
    let mut keyboard: Option<VirgoProDevice> = None;
    let mut mouse: Option<AjazzMouseDevice> = None;
    let audio_engine = WindowsAudioEngine::new().ok();

    let mut live_test_on = false;
    let mut calibration_on = false;
    let mut audio_fast_poll = false;
    let mut telemetry_decoder = TelemetryDecoder::default();

    let mut last_window_check = Instant::now() - Duration::from_secs(5);
    let mut last_mouse_battery_poll = Instant::now() - Duration::from_secs(30);
    let mut last_audio_poll = Instant::now() - Duration::from_secs(10);
    let mut last_fg_exe: Option<String> = None;
    let mut last_applied_profile_id: Option<String> = config.active_profile_id.clone();

    // Send initial full audio snapshot (with USB hardware topology probe) right away
    if let Some(ref eng) = audio_engine {
        let _ = evt_tx.send(WorkerEvent::AudioUpdated(eng.snapshot(true)));
        ctx.request_repaint();
    }

    loop {
        let mut should_exit = false;
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                WorkerCmd::Shutdown => {
                    if let Some(ref dev) = keyboard {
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
                    if keyboard.is_none() || matches!(cmd, WorkerCmd::Connect) {
                        match VirgoProDevice::connect() {
                            Ok(dev) => {
                                keyboard = Some(dev);
                            }
                            Err(e) => {
                                keyboard = None;
                                let _ = evt_tx.send(WorkerEvent::Disconnected(e.to_string()));
                                ctx.request_repaint();
                                continue;
                            }
                        }
                    }
                    if let Some(ref dev) = keyboard {
                        match read_full_keyboard_state(dev) {
                            Ok(evt) => {
                                let _ = evt_tx.send(evt);
                            }
                            Err(e) => {
                                keyboard = None;
                                let _ = evt_tx.send(WorkerEvent::Disconnected(e));
                            }
                        }
                        ctx.request_repaint();
                    }
                }
                WorkerCmd::WriteGeneral(gen) => {
                    if let Some(ref dev) = keyboard {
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
                    if let Some(ref dev) = keyboard {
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
                    if let Some(ref dev) = keyboard {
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
                    if let Some(ref dev) = keyboard {
                        let res = dev
                            .write_advanced_keys(&advanced)
                            .and_then(|_| dev.write_keymap(&keymap));
                        match res {
                            Ok(()) => {
                                let _ = evt_tx.send(WorkerEvent::Toast {
                                    ok: true,
                                    msg:
                                        "Teclas avançadas (DKS/MT/TGL/SOCD/RS) gravadas no teclado!"
                                            .to_string(),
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
                WorkerCmd::SetLiveTest(en) => {
                    if let Some(ref dev) = keyboard {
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
                    if let Some(ref dev) = keyboard {
                        telemetry_decoder.reset();
                        match dev.set_calibration_mode(en) {
                            Ok(()) => {
                                calibration_on = en;
                                let _ = evt_tx.send(WorkerEvent::Toast {
                                    ok: true,
                                    msg: if en {
                                        "Calibração guiada iniciada! Pressione cada tecla até o fundo."
                                            .to_string()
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

                // === MOUSE COMMANDS ===
                WorkerCmd::MouseConnect | WorkerCmd::MouseRefresh => {
                    if mouse.is_none() || matches!(cmd, WorkerCmd::MouseConnect) {
                        match AjazzMouseDevice::connect() {
                            Ok(m) => {
                                mouse = Some(m);
                            }
                            Err(e) => {
                                mouse = None;
                                let _ = evt_tx.send(WorkerEvent::MouseDisconnected(e.to_string()));
                                ctx.request_repaint();
                                continue;
                            }
                        }
                    }
                    if let Some(ref m) = mouse {
                        match read_full_mouse_state(m) {
                            Ok(evt) => {
                                last_mouse_battery_poll = Instant::now();
                                let _ = evt_tx.send(evt);
                            }
                            Err(e) => {
                                mouse = None;
                                let _ = evt_tx.send(WorkerEvent::MouseDisconnected(e));
                            }
                        }
                        ctx.request_repaint();
                    }
                }
                WorkerCmd::MouseWriteConfig(cfg) => {
                    if let Some(ref m) = mouse {
                        match m.write_config(&cfg) {
                            Ok(verified) => {
                                let _ = evt_tx.send(WorkerEvent::MouseConfigSynced(verified));
                                let _ = evt_tx.send(WorkerEvent::Toast {
                                    ok: true,
                                    msg: "Configurações do mouse AJ139 V2 MC gravadas!".to_string(),
                                });
                            }
                            Err(e) => {
                                let _ = evt_tx.send(WorkerEvent::Toast {
                                    ok: false,
                                    msg: format!("Erro ao gravar config no mouse: {}", e),
                                });
                            }
                        }
                        ctx.request_repaint();
                    }
                }
                WorkerCmd::MouseWriteButtons(btns) => {
                    if let Some(ref m) = mouse {
                        match m.write_buttons(&btns) {
                            Ok(verified) => {
                                let _ = evt_tx.send(WorkerEvent::MouseButtonsSynced(verified));
                                let _ = evt_tx.send(WorkerEvent::Toast {
                                    ok: true,
                                    msg: "Botões do mouse atualizados com sucesso!".to_string(),
                                });
                            }
                            Err(e) => {
                                let _ = evt_tx.send(WorkerEvent::Toast {
                                    ok: false,
                                    msg: format!("Erro ao gravar botões do mouse: {}", e),
                                });
                            }
                        }
                        ctx.request_repaint();
                    }
                }
                WorkerCmd::MouseResetButtons => {
                    let defaults = default_mouse_buttons();
                    if let Some(ref m) = mouse {
                        match m.write_buttons(&defaults) {
                            Ok(verified) => {
                                let _ = evt_tx.send(WorkerEvent::MouseButtonsSynced(verified));
                                let _ = evt_tx.send(WorkerEvent::Toast {
                                    ok: true,
                                    msg: "Botões do mouse restaurados para o padrão de fábrica!"
                                        .to_string(),
                                });
                            }
                            Err(e) => {
                                let _ = evt_tx.send(WorkerEvent::Toast {
                                    ok: false,
                                    msg: format!("Erro ao resetar botões do mouse: {}", e),
                                });
                            }
                        }
                        ctx.request_repaint();
                    }
                }

                // === AUDIO COMMANDS ===
                WorkerCmd::AudioRefresh => {
                    if let Some(ref eng) = audio_engine {
                        let _ = evt_tx.send(WorkerEvent::AudioUpdated(eng.snapshot(true)));
                        last_audio_poll = Instant::now();
                        ctx.request_repaint();
                    }
                }
                WorkerCmd::AudioSetFastPoll(en) => {
                    audio_fast_poll = en;
                }
                WorkerCmd::AudioSetEndpointVolume { id, percent } => {
                    if let Some(ref eng) = audio_engine {
                        if let Err(e) = eng.set_endpoint_volume(&id, percent) {
                            let _ = evt_tx.send(WorkerEvent::Toast { ok: false, msg: e });
                        } else {
                            let _ = evt_tx.send(WorkerEvent::AudioUpdated(eng.snapshot(false)));
                        }
                        ctx.request_repaint();
                    }
                }
                WorkerCmd::AudioSetEndpointMute { id, muted } => {
                    if let Some(ref eng) = audio_engine {
                        if let Err(e) = eng.set_endpoint_mute(&id, muted) {
                            let _ = evt_tx.send(WorkerEvent::Toast { ok: false, msg: e });
                        } else {
                            let _ = evt_tx.send(WorkerEvent::AudioUpdated(eng.snapshot(false)));
                        }
                        ctx.request_repaint();
                    }
                }
                WorkerCmd::AudioSetEndpointBalance { id, balance } => {
                    if let Some(ref eng) = audio_engine {
                        if let Err(e) = eng.set_endpoint_balance(&id, balance) {
                            let _ = evt_tx.send(WorkerEvent::Toast { ok: false, msg: e });
                        } else {
                            let _ = evt_tx.send(WorkerEvent::AudioUpdated(eng.snapshot(false)));
                        }
                        ctx.request_repaint();
                    }
                }
                WorkerCmd::AudioSetEndpointAgc { id, enabled } => {
                    if let Some(ref eng) = audio_engine {
                        match eng.set_endpoint_agc(&id, enabled) {
                            Ok(()) => {
                                let _ = evt_tx.send(WorkerEvent::AudioUpdated(eng.snapshot(true)));
                                let _ = evt_tx.send(WorkerEvent::Toast {
                                    ok: true,
                                    msg: format!(
                                        "Hardware AGC {} no dispositivo!",
                                        if enabled { "ativado" } else { "desativado" }
                                    ),
                                });
                            }
                            Err(e) => {
                                let _ = evt_tx.send(WorkerEvent::Toast { ok: false, msg: e });
                            }
                        }
                        ctx.request_repaint();
                    }
                }
                WorkerCmd::AudioSetSessionVolume {
                    endpoint_id,
                    pid,
                    percent,
                    muted,
                } => {
                    if let Some(ref eng) = audio_engine {
                        if let Err(e) = eng.set_session_volume(&endpoint_id, pid, percent, muted) {
                            let _ = evt_tx.send(WorkerEvent::Toast { ok: false, msg: e });
                        } else {
                            let _ = evt_tx.send(WorkerEvent::AudioUpdated(eng.snapshot(false)));
                        }
                        ctx.request_repaint();
                    }
                }

                // === UNIFIED MULTI-DEVICE PROFILE ===
                WorkerCmd::ApplyProfile(prof) => {
                    let report = apply_profile_to_all_devices(
                        keyboard.as_ref(),
                        mouse.as_ref(),
                        audio_engine.as_ref(),
                        &prof,
                    );
                    last_applied_profile_id = Some(prof.id.clone());
                    if let Some(ref eng) = audio_engine {
                        if prof.audio.as_ref().is_some_and(|a| a.apply_on_switch) {
                            let _ = evt_tx.send(WorkerEvent::AudioUpdated(eng.snapshot(false)));
                        }
                    }
                    let _ = evt_tx.send(WorkerEvent::Toast {
                        ok: report.errors.is_empty(),
                        msg: if report.errors.is_empty() {
                            format!(
                                "Perfil '{}' aplicado ({})!",
                                prof.name,
                                report.applied.join(" + ")
                            )
                        } else {
                            format!(
                                "Perfil '{}' parcial ({}) — avisos: {}",
                                prof.name,
                                report.applied.join(" + "),
                                report.errors.join("; ")
                            )
                        },
                    });
                    ctx.request_repaint();
                }
            }
        }
        if should_exit {
            break;
        }

        // Poll live Hall travel & calibration reports on Report ID 0x07
        if live_test_on || calibration_on {
            if let Some(ref dev) = keyboard {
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

        // Poll mouse battery every 15 seconds (when mouse connected and not streaming Hall telemetry)
        if !live_test_on
            && !calibration_on
            && last_mouse_battery_poll.elapsed() >= Duration::from_secs(15)
        {
            last_mouse_battery_poll = Instant::now();
            if let Some(ref m) = mouse {
                if let Ok(bat) = m.read_battery() {
                    let _ = evt_tx.send(WorkerEvent::MouseBatteryUpdated(bat));
                    ctx.request_repaint();
                }
            }
        }

        // Poll audio VU meters & sessions (fast when Audio tab open, slow otherwise)
        let audio_interval = if audio_fast_poll {
            Duration::from_millis(120)
        } else {
            Duration::from_millis(2500)
        };
        if !live_test_on && !calibration_on && last_audio_poll.elapsed() >= audio_interval {
            last_audio_poll = Instant::now();
            if let Some(ref eng) = audio_engine {
                let _ = evt_tx.send(WorkerEvent::AudioUpdated(eng.snapshot(false)));
                if audio_fast_poll {
                    ctx.request_repaint();
                }
            }
        }

        // Poll foreground window for Multi-Device Auto-Switch every 400ms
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
                                if let Some(prof) = config.find_profile(target_prof_id).cloned() {
                                    let report = apply_profile_to_all_devices(
                                        keyboard.as_ref(),
                                        mouse.as_ref(),
                                        audio_engine.as_ref(),
                                        &prof,
                                    );
                                    if !report.applied.is_empty() {
                                        last_applied_profile_id = Some(prof.id.clone());
                                        let btns_arr = prof.mouse_buttons.as_ref().and_then(|v| {
                                            if v.len() == 8 {
                                                let mut a = default_mouse_buttons();
                                                a.copy_from_slice(v);
                                                Some(a)
                                            } else {
                                                None
                                            }
                                        });
                                        let _ = evt_tx.send(WorkerEvent::AutoSwitched {
                                            profile_id: prof.id,
                                            profile_name: prof.name,
                                            exe_name: fg.exe_name,
                                            general: prof.general,
                                            key_travels: prof.key_travels,
                                            custom_rgb: prof.custom_rgb,
                                            keymap: prof.keymap,
                                            advanced_keys: prof.advanced_keys,
                                            mouse_config: prof.mouse_config,
                                            mouse_buttons: btns_arr,
                                            audio: prof.audio,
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

fn read_full_keyboard_state(dev: &VirgoProDevice) -> Result<WorkerEvent, String> {
    let info = dev.read_device_info().map_err(|e| e.to_string())?;
    let general = dev.read_general_settings().map_err(|e| e.to_string())?;
    let key_travels = dev.read_key_travels().map_err(|e| e.to_string())?;
    let custom_rgb = dev
        .read_custom_rgb()
        .unwrap_or_else(|_| vec![0u8; info.key_rect_size]);
    let default_keymap = dev
        .read_default_keymap()
        .unwrap_or_else(|_| vec![0u8; info.key_rect_size]);
    let keymap = dev.read_keymap().unwrap_or_else(|_| default_keymap.clone());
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

fn read_full_mouse_state(dev: &AjazzMouseDevice) -> Result<WorkerEvent, String> {
    let config = dev.read_config().map_err(|e| e.to_string())?;
    let battery = dev.read_battery().ok();
    let buttons = dev
        .read_buttons()
        .unwrap_or_else(|_| default_mouse_buttons());
    Ok(WorkerEvent::MouseConnected {
        info: dev.info.clone(),
        battery,
        config,
        buttons,
    })
}

struct ProfileApplyReport {
    applied: Vec<&'static str>,
    errors: Vec<String>,
}

fn apply_profile_to_all_devices(
    keyboard: Option<&VirgoProDevice>,
    mouse: Option<&AjazzMouseDevice>,
    audio: Option<&WindowsAudioEngine>,
    prof: &KeyboardProfile,
) -> ProfileApplyReport {
    let mut report = ProfileApplyReport {
        applied: Vec::new(),
        errors: Vec::new(),
    };

    if let Some(dev) = keyboard {
        match apply_profile_to_keyboard(dev, prof) {
            Ok(()) => report.applied.push("Teclado"),
            Err(e) => report.errors.push(format!("Teclado: {}", e)),
        }
    }

    if let Some(m) = mouse {
        let mut mouse_ok = false;
        if let Some(ref mcfg) = prof.mouse_config {
            match m.write_config(mcfg) {
                Ok(_) => mouse_ok = true,
                Err(e) => report.errors.push(format!("Mouse DPI/Sensor: {}", e)),
            }
        }
        if let Some(ref mbtns) = prof.mouse_buttons {
            if mbtns.len() == 8 {
                let mut arr = default_mouse_buttons();
                arr.copy_from_slice(mbtns);
                match m.write_buttons(&arr) {
                    Ok(_) => mouse_ok = true,
                    Err(e) => report.errors.push(format!("Mouse Botões: {}", e)),
                }
            }
        }
        if mouse_ok {
            report.applied.push("Mouse");
        }
    }

    if let (Some(eng), Some(ref aud)) = (audio, &prof.audio) {
        if aud.apply_on_switch {
            match eng.apply_profile(aud) {
                Ok(()) => report.applied.push("Áudio"),
                Err(e) => report.errors.push(format!("Áudio: {}", e)),
            }
        }
    }

    report
}

fn apply_profile_to_keyboard(dev: &VirgoProDevice, prof: &KeyboardProfile) -> Result<(), String> {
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
