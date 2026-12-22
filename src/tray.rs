use std::collections::HashMap;

use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::profiles::KeyboardProfile;

#[derive(Debug, Clone)]
pub enum TrayAction {
    ShowWindow,
    ToggleAutoSwitch,
    SelectProfile(String),
    Quit,
}

pub struct SystemTrayController {
    tray: TrayIcon,
    id_show: MenuId,
    id_auto_switch: MenuId,
    id_quit: MenuId,
    profile_ids: HashMap<MenuId, String>,
}

struct BuiltMenu {
    menu: Menu,
    id_show: MenuId,
    id_auto_switch: MenuId,
    id_quit: MenuId,
    profile_ids: HashMap<MenuId, String>,
}

impl SystemTrayController {
    pub fn new(
        profiles: &[KeyboardProfile],
        active_profile_id: Option<&str>,
        auto_switch_enabled: bool,
    ) -> Result<Self, String> {
        let icon = build_keyboard_icon()?;
        let built = build_menu(profiles, active_profile_id, auto_switch_enabled)?;

        let tray = TrayIconBuilder::new()
            .with_tooltip("VirgoPro Hub — Pichau Virgo Pro Magnetic")
            .with_icon(icon)
            .with_menu(Box::new(built.menu))
            .build()
            .map_err(|e| format!("Falha ao inicializar ícone na bandeja: {}", e))?;

        Ok(Self {
            tray,
            id_show: built.id_show,
            id_auto_switch: built.id_auto_switch,
            id_quit: built.id_quit,
            profile_ids: built.profile_ids,
        })
    }

    pub fn update_menu(
        &mut self,
        profiles: &[KeyboardProfile],
        active_profile_id: Option<&str>,
        auto_switch_enabled: bool,
        tooltip_suffix: &str,
    ) {
        if let Ok(built) = build_menu(profiles, active_profile_id, auto_switch_enabled) {
            self.tray.set_menu(Some(Box::new(built.menu)));
            let _ = self
                .tray
                .set_tooltip(Some(format!("VirgoPro Hub — {}", tooltip_suffix)));
            self.id_show = built.id_show;
            self.id_auto_switch = built.id_auto_switch;
            self.id_quit = built.id_quit;
            self.profile_ids = built.profile_ids;
        }
    }

    pub fn poll_actions(&self) -> Vec<TrayAction> {
        let mut actions = Vec::new();
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == self.id_show {
                actions.push(TrayAction::ShowWindow);
            } else if event.id == self.id_auto_switch {
                actions.push(TrayAction::ToggleAutoSwitch);
            } else if event.id == self.id_quit {
                actions.push(TrayAction::Quit);
            } else if let Some(prof_id) = self.profile_ids.get(&event.id) {
                actions.push(TrayAction::SelectProfile(prof_id.clone()));
            }
        }
        actions
    }
}

fn build_menu(
    profiles: &[KeyboardProfile],
    active_profile_id: Option<&str>,
    auto_switch_enabled: bool,
) -> Result<BuiltMenu, String> {
    let menu = Menu::new();
    let show_item = MenuItem::new("Abrir VirgoPro Hub", true, None);
    let id_show = show_item.id().clone();
    menu.append(&show_item).map_err(|e| e.to_string())?;

    let auto_item = CheckMenuItem::new("Auto-Switch por Jogo/App", true, auto_switch_enabled, None);
    let id_auto_switch = auto_item.id().clone();
    menu.append(&auto_item).map_err(|e| e.to_string())?;

    let mut profile_ids = HashMap::new();
    if !profiles.is_empty() {
        menu.append(&PredefinedMenuItem::separator())
            .map_err(|e| e.to_string())?;
        for prof in profiles {
            let checked = active_profile_id == Some(prof.id.as_str());
            let item = CheckMenuItem::new(format!("Perfil: {}", prof.name), true, checked, None);
            profile_ids.insert(item.id().clone(), prof.id.clone());
            menu.append(&item).map_err(|e| e.to_string())?;
        }
    }

    menu.append(&PredefinedMenuItem::separator())
        .map_err(|e| e.to_string())?;
    let quit_item = MenuItem::new("Sair", true, None);
    let id_quit = quit_item.id().clone();
    menu.append(&quit_item).map_err(|e| e.to_string())?;

    Ok(BuiltMenu {
        menu,
        id_show,
        id_auto_switch,
        id_quit,
        profile_ids,
    })
}

/// Generates a crisp 32x32 RGBA icon representing a glowing magnetic keyboard.
fn build_keyboard_icon() -> Result<Icon, String> {
    let w = 32usize;
    let h = 32usize;
    let mut rgba = vec![0u8; w * h * 4];

    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) * 4;
            // Rounded square background
            let in_box = (2..30).contains(&x) && (5..27).contains(&y);
            let corner = !(4..28).contains(&x) && !(7..25).contains(&y);
            if in_box && !corner {
                // Border accent (cyan-to-purple gradient)
                let is_border = x == 2 || x == 29 || y == 5 || y == 26;
                if is_border {
                    let t = x as f32 / 31.0;
                    rgba[idx] = (40.0 + t * 140.0) as u8;
                    rgba[idx + 1] = (220.0 - t * 110.0) as u8;
                    rgba[idx + 2] = 255;
                    rgba[idx + 3] = 255;
                } else {
                    // Dark body
                    rgba[idx] = 20;
                    rgba[idx + 1] = 22;
                    rgba[idx + 2] = 32;
                    rgba[idx + 3] = 255;

                    // Keycaps grid (3 rows of keys + spacebar)
                    let key_row = (9..=12).contains(&y) || (15..=18).contains(&y);
                    let key_col = ((x.saturating_sub(5)) % 6) < 4 && (5..=26).contains(&x);
                    let is_space = (21..=23).contains(&y) && (9..=22).contains(&x);

                    if key_row && key_col {
                        // Highlight WASD-like cyan key
                        let is_accent = ((9..=12).contains(&y) && (11..=14).contains(&x))
                            || ((15..=18).contains(&y) && (5..=20).contains(&x));
                        if is_accent {
                            rgba[idx] = 56;
                            rgba[idx + 1] = 217;
                            rgba[idx + 2] = 245;
                        } else {
                            rgba[idx] = 195;
                            rgba[idx + 1] = 205;
                            rgba[idx + 2] = 225;
                        }
                    } else if is_space {
                        rgba[idx] = 168;
                        rgba[idx + 1] = 85;
                        rgba[idx + 2] = 247;
                    }
                }
            }
        }
    }

    Icon::from_rgba(rgba, w as u32, h as u32).map_err(|e| format!("Ícone inválido: {}", e))
}
