#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod hid_driver;
mod input_lab;
mod layout;
mod profiles;
mod protocol;
mod tray;
mod window_monitor;

use app::VirgoProApp;
use hid_driver::VirgoProDevice;
use protocol::KeyTravelConfig;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--probe") {
        run_probe();
        return;
    }

    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("VirgoPro Hub — Pichau Virgo Pro Magnetic")
            .with_inner_size([1320.0, 840.0])
            .with_min_inner_size([1060.0, 680.0]),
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
            eprintln!("\nFalha ao conectar: {}", e);
        }
    }
}
