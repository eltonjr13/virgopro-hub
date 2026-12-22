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
        let icon = Icon::from_rgba(mark_rgba(), 32, 32).map_err(|e| e.to_string())?;
        let built = build_menu(profiles, active_profile_id, auto_switch_enabled)?;

        let tray = TrayIconBuilder::new()
            .with_tooltip("kaoz.hard — VirgoPro Hub")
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
                .set_tooltip(Some(format!("kaoz.hard — {}", tooltip_suffix)));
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
    let show_item = MenuItem::new("Abrir kaoz.hard", true, None);
    let id_show = show_item.id().clone();
    menu.append(&show_item).map_err(|e| e.to_string())?;

    let auto_item = CheckMenuItem::new(
        "Troca automática de perfil",
        true,
        auto_switch_enabled,
        None,
    );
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

pub(crate) const MARK: [[(f32, f32); 4]; 3] = [
    [(0., 28.), (6., 0.), (13., 0.), (7., 28.)],
    [(10., 16.), (11., 9.), (23., 0.), (33., 0.)],
    [(10., 17.), (16., 12.), (28., 28.), (18., 28.)],
];

pub(crate) fn mark_rgba() -> Vec<u8> {
    let mut rgba = Vec::with_capacity(4096);
    for y in 0..32 {
        for x in 0..32 {
            let px = (x as f32 - 1.) * 1.10;
            let py = (y as f32 - 3.) * 1.10;
            let mark = MARK.iter().any(|path| {
                (0..4).all(|i| {
                    let (a, b) = path[i];
                    let (c, d) = path[(i + 1) % 4];
                    (c - a) * (py - b) >= (d - b) * (px - a)
                })
            });
            rgba.extend_from_slice(if mark {
                &[191, 246, 83, 255]
            } else {
                &[21, 22, 24, 255]
            });
        }
    }
    rgba
}
