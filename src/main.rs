#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio_engine;
mod hid_driver;
mod input_lab;
mod layout;
mod mouse_driver;
mod mouse_protocol;
mod profiles;
mod protocol;
mod tray;
mod window_monitor;

use app::VirgoProApp;
use audio_engine::WindowsAudioEngine;
use hid_driver::VirgoProDevice;
use mouse_driver::AjazzMouseDevice;
use protocol::KeyTravelConfig;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--probe") {
        run_probe();
        return;
    }

    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_icon(eframe::egui::IconData {
                rgba: tray::mark_rgba(),
                width: 32,
                height: 32,
            })
            .with_title("kaoz.hard  /  VirgoPro Hub")
            .with_inner_size([1340.0, 860.0])
            .with_min_inner_size([1080.0, 680.0]),
        ..Default::default()
    };

    if let Err(e) = eframe::run_native(
        "VirgoPro Hub",
        native_options,
        Box::new(|cc| Ok(Box::new(VirgoProApp::new(cc)))),
    ) {
        eprintln!("Erro ao iniciar interface gráfica: {}", e);
    }
}

fn run_probe() {
    println!("=== Pichau Virgo Pro Magnetic — Read-Only HID Probe ===");
    match VirgoProDevice::list_interfaces() {
        Ok(list) => {
            println!(
                "Interfaces HID detectadas (VID 0x28E9 / PID 0x31CB): {}",
                list.len()
            );
            for iface in &list {
                println!(
                    "  MI_{:02} | UsagePage=0x{:04X} Usage=0x{:04X} | Product='{}' | Path={}",
                    iface.interface_number,
                    iface.usage_page,
                    iface.usage,
                    iface.product_string,
                    iface.path
                );
            }
        }
        Err(e) => {
            eprintln!("Erro ao listar interfaces: {}", e);
            return;
        }
    }

    match VirgoProDevice::connect() {
        Ok(dev) => {
            println!(
                "\nConectado na interface MI_{:02} (UsagePage=0x{:04X}, Usage=0x{:04X})!",
                dev.interface_info.interface_number,
                dev.interface_info.usage_page,
                dev.interface_info.usage
            );
            println!("DeviceInfo: {:#?}", dev.device_info);

            if let Ok(settings) = dev.read_general_settings() {
                println!(
                    "\nGeneralSettings: mode={}, brightness={}, speed_ui={}, dir={}, rainbow={}, rgb={:?}, win_lock={}, nkro={}, perf_mode={}",
                    settings.light_mode(),
                    settings.brightness(),
                    settings.speed_ui(),
                    settings.direction(),
                    settings.rainbow(),
                    settings.rgb(),
                    settings.win_lock(),
                    settings.nkro(),
                    settings.performance_mode()
                );
            }

            if let Ok(travels) = dev.read_key_travels() {
                println!(
                    "\nKeyTravels lidos: {} bytes ({} slots)",
                    travels.len(),
                    travels.len() / 10
                );
                for &idx in &[17usize, 31, 32, 33] {
                    if (idx + 1) * 10 <= travels.len() {
                        let cfg = KeyTravelConfig::decode(&travels[idx * 10..(idx + 1) * 10]);
                        let step = dev.device_info.key_step_mm;
                        println!(
                            "  Tecla {:>4} (idx {:02}): atuacao={:.2}mm, release={:.2}mm, RT={}, rt_down={:.2}mm, rt_up={:.2}mm, deadzone={:.2}mm",
                            layout::key_label(idx as u8),
                            idx,
                            cfg.press_marker as f32 * step,
                            cfg.release_marker as f32 * step,
                            cfg.rapid_trigger_en,
                            cfg.rt_press_marker as f32 * step,
                            cfg.rt_release_marker as f32 * step,
                            cfg.base_deadzone as f32 * step
                        );
                    }
                }
            }

            if let Ok(km) = dev.read_keymap() {
                println!("\nKeymap lido: {} bytes ({} slots)", km.len(), km.len() / 3);
                if let Ok(adv) = dev.read_advanced_keys() {
                    let parsed = protocol::parse_advanced_keys(&km, &adv);
                    println!(
                        "AdvancedKeys: {} bytes, {} entradas ativas: {:?}",
                        adv.len(),
                        parsed.len(),
                        parsed
                    );
                }
            }
        }
        Err(e) => {
            eprintln!("\nFalha ao conectar no teclado: {}", e);
        }
    }

    println!("\n=== AJAZZ AJ139 V2 MC — Read-Only HID Probe ===");
    match AjazzMouseDevice::connect() {
        Ok(mouse) => {
            println!("Mouse conectado: {:#?}", mouse.info);
            match mouse.read_battery() {
                Ok(bat) => println!("Bateria: {}% (carregando={})", bat.percent, bat.charging),
                Err(e) => println!("Erro lendo bateria: {}", e),
            }
            match mouse.read_config() {
                Ok(cfg) => {
                    println!(
                        "Config: polling={}, stages={}, active_stage={} ({} DPI), LOD={}mm, debounce={}ms, sleep={}min, wake={}, reverse_scroll={}",
                        cfg.polling_rate().label(),
                        cfg.dpi_count(),
                        cfg.active_dpi_index() + 1,
                        cfg.active_dpi(),
                        cfg.lod_mm(),
                        cfg.debounce_ms(),
                        cfg.sleep_minutes(),
                        if cfg.move_to_wake() { "Movimento" } else { "Clique" },
                        cfg.reverse_scroll()
                    );
                    println!(
                        "Sensor flags (raw[50]=0x{:02X}): Ripple={}, AngleSnap={}, MotionSync={}",
                        cfg.raw[50],
                        cfg.ripple_control(),
                        cfg.angle_snapping(),
                        cfg.motion_sync()
                    );
                    let dpis: Vec<u16> = (0..6).map(|i| cfg.dpi(i)).collect();
                    println!("DPI stages: {:?}", dpis);
                }
                Err(e) => println!("Erro lendo config do mouse: {}", e),
            }
            match mouse.read_buttons() {
                Ok(btns) => {
                    println!("Botões mapeados:");
                    for (i, b) in btns.iter().enumerate() {
                        println!(
                            "  [{}] {}: {} ({:02X} {:02X} {:02X} {:02X})",
                            i + 1,
                            mouse_protocol::MOUSE_BUTTON_NAMES[i],
                            b.preset_label(),
                            b.kind,
                            b.code1,
                            b.code2,
                            b.code3
                        );
                    }
                }
                Err(e) => println!("Erro lendo botões do mouse: {}", e),
            }
        }
        Err(e) => println!("Falha ao conectar no mouse: {}", e),
    }

    println!("\n=== Windows Core Audio / WASAPI — L80 & Dispositivos ===");
    match WindowsAudioEngine::new() {
        Ok(audio) => {
            let snap = audio.snapshot(true);
            println!("Saídas (Render): {}", snap.render_endpoints.len());
            for ep in &snap.render_endpoints {
                println!(
                    "  {} [{}] vol={:.0}% (L={:.0}% R={:.0}%) mute={} {}Hz/{}bit peak={:.2} hw={:?}",
                    ep.name,
                    if ep.is_l80 { "L80" } else if ep.is_default { "PADRÃO" } else { "ATIVO" },
                    ep.volume_percent,
                    ep.left_percent,
                    ep.right_percent,
                    ep.muted,
                    ep.sample_rate_hz,
                    ep.bits_per_sample,
                    ep.peak_level,
                    ep.hardware_controls
                );
            }
            println!("Entradas (Capture): {}", snap.capture_endpoints.len());
            for ep in &snap.capture_endpoints {
                println!(
                    "  {} [{}] vol={:.0}% mute={} {}Hz/{}bit peak={:.2} hw={:?}",
                    ep.name,
                    if ep.is_l80 {
                        "L80"
                    } else if ep.is_default {
                        "PADRÃO"
                    } else {
                        "ATIVO"
                    },
                    ep.volume_percent,
                    ep.muted,
                    ep.sample_rate_hz,
                    ep.bits_per_sample,
                    ep.peak_level,
                    ep.hardware_controls
                );
            }
            println!("Sessões de áudio ativas: {}", snap.active_sessions.len());
            for s in &snap.active_sessions {
                println!(
                    "  {} (PID {}) vol={:.0}% mute={} peak={:.2}",
                    s.name, s.pid, s.volume_percent, s.muted, s.peak_level
                );
            }
        }
        Err(e) => println!("Erro ao inicializar WindowsAudioEngine: {}", e),
    }
}
