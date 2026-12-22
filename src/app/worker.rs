use std::sync::mpsc::{Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui;

use crate::hid_driver::VirgoProDevice;
use crate::profiles::{normalize_exe_name, AppConfig, KeyboardProfile};
use crate::protocol::{DeviceInfo, GeneralSettings, TelemetryDecoder, TelemetryEvent};
use crate::window_monitor::{get_foreground_app, ActiveWindowApp};

#[derive(Debug, Clone)]
pub(in crate::app) enum WorkerCmd {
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
pub(in crate::app) enum WorkerEvent {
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

/// Dedicated background thread owning the HID device + Windows active-window auto-switcher.
pub(in crate::app) fn run_worker_thread(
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
                                    msg: "Teclas avançadas (DKS/MT/TGL/SOCD/RS) gravadas no teclado!"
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
