use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use crate::audio_engine::AudioProfileSettings;
use crate::mouse_protocol::{MouseButtonBinding, MouseConfig};
use crate::protocol::GeneralSettings;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyboardProfile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub general: GeneralSettings,
    pub key_travels: Vec<u8>,
    pub custom_rgb: Vec<u8>,
    #[serde(default)]
    pub keymap: Option<Vec<u8>>,
    #[serde(default)]
    pub advanced_keys: Option<Vec<u8>>,
    #[serde(default)]
    pub mouse_config: Option<MouseConfig>,
    #[serde(default)]
    pub mouse_buttons: Option<Vec<MouseButtonBinding>>,
    #[serde(default)]
    pub audio: Option<AudioProfileSettings>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AutoSwitchRule {
    pub id: String,
    /// Executable filename (case-insensitive, e.g. "cs2.exe", "VALORANT-Win64-Shipping.exe")
    pub exe_name: String,
    pub profile_id: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub profiles: Vec<KeyboardProfile>,
    pub active_profile_id: Option<String>,
    pub default_profile_id: Option<String>,
    pub auto_switch_enabled: bool,
    pub minimize_to_tray_on_close: bool,
    pub rules: Vec<AutoSwitchRule>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            profiles: Vec::new(),
            active_profile_id: None,
            default_profile_id: None,
            auto_switch_enabled: true,
            minimize_to_tray_on_close: true,
            rules: Vec::new(),
        }
    }
}

pub fn generate_id(prefix: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{}_{}", prefix, nanos)
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        if let Some(proj) = ProjectDirs::from("br", "virgopro", "virgopro-hub") {
            proj.config_dir().join("config.json")
        } else {
            PathBuf::from("virgopro_config.json")
        }
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(text) = fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<Self>(&text) {
                return cfg;
            }
        }
        Self::default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Falha ao criar pasta de config: {}", e))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Falha ao serializar config: {}", e))?;
        fs::write(&path, json).map_err(|e| format!("Falha ao salvar {}: {}", path.display(), e))
    }

    pub fn export_profile(profile: &KeyboardProfile, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(profile)
            .map_err(|e| format!("Falha ao serializar perfil: {}", e))?;
        fs::write(path, json).map_err(|e| format!("Falha ao exportar perfil: {}", e))
    }

    pub fn import_profile(path: &Path) -> Result<KeyboardProfile, String> {
        let text = fs::read_to_string(path).map_err(|e| format!("Falha ao ler arquivo: {}", e))?;
        let mut prof: KeyboardProfile =
            serde_json::from_str(&text).map_err(|e| format!("JSON de perfil inválido: {}", e))?;
        prof.id = generate_id("prof");
        Ok(prof)
    }

    pub fn find_profile(&self, id: &str) -> Option<&KeyboardProfile> {
        self.profiles.iter().find(|p| p.id == id)
    }

    pub fn find_profile_mut(&mut self, id: &str) -> Option<&mut KeyboardProfile> {
        self.profiles.iter_mut().find(|p| p.id == id)
    }

    /// Resolves which profile ID should be active for a given foreground executable name.
    /// Returns `None` if auto-switch is disabled or no matching rule / default profile exists.
    pub fn resolve_profile_for_exe(&self, exe_name: &str) -> Option<&str> {
        if !self.auto_switch_enabled {
            return None;
        }
        let needle = normalize_exe_name(exe_name);
        if needle.is_empty() {
            return None;
        }
        for rule in &self.rules {
            if !rule.enabled {
                continue;
            }
            if normalize_exe_name(&rule.exe_name) == needle
                && self.find_profile(&rule.profile_id).is_some()
            {
                return Some(rule.profile_id.as_str());
            }
        }
        if let Some(ref def_id) = self.default_profile_id {
            if self.find_profile(def_id).is_some() {
                return Some(def_id.as_str());
            }
        }
        None
    }
}

pub fn normalize_exe_name(raw: &str) -> String {
    let trimmed = raw.trim();
    let base = trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed);
    base.to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_profile(id: &str, name: &str) -> KeyboardProfile {
        KeyboardProfile {
            id: id.to_string(),
            name: name.to_string(),
            description: String::new(),
            general: GeneralSettings::default(),
            key_travels: vec![0; 750],
            custom_rgb: vec![0; 225],
            keymap: None,
            advanced_keys: None,
            mouse_config: None,
            mouse_buttons: None,
            audio: None,
        }
    }

    #[test]
    fn unified_profile_is_backwards_compatible_with_legacy_json() {
        let mut legacy_prof = sample_profile("p1", "Legacy");
        let json = serde_json::to_string(&legacy_prof).unwrap();
        let parsed: KeyboardProfile = serde_json::from_str(&json).unwrap();
        assert!(parsed.mouse_config.is_none());
        assert!(parsed.audio.is_none());

        let mut mc = MouseConfig::default();
        mc.set_dpi(0, 1600);
        mc.set_motion_sync(true);
        let aud = AudioProfileSettings {
            apply_on_switch: true,
            output_volume_percent: 65.0,
            ..Default::default()
        };
        legacy_prof.mouse_config = Some(mc.clone());
        legacy_prof.audio = Some(aud.clone());

        let json2 = serde_json::to_string(&legacy_prof).unwrap();
        let parsed2: KeyboardProfile = serde_json::from_str(&json2).unwrap();
        assert_eq!(parsed2.mouse_config.unwrap().dpi(0), 1600);
        assert_eq!(parsed2.audio.unwrap().output_volume_percent, 65.0);
    }

    #[test]
    fn auto_switch_matches_case_insensitively_and_falls_back_to_default() {
        let mut cfg = AppConfig::default();
        cfg.profiles.push(sample_profile("p_default", "Desktop"));
        cfg.profiles
            .push(sample_profile("p_fps", "CS2 Rapid Trigger"));
        cfg.default_profile_id = Some("p_default".to_string());
        cfg.rules.push(AutoSwitchRule {
            id: "r1".to_string(),
            exe_name: "CS2.exe".to_string(),
            profile_id: "p_fps".to_string(),
            enabled: true,
        });
        cfg.rules.push(AutoSwitchRule {
            id: "r2".to_string(),
            exe_name: "valorant.exe".to_string(),
            profile_id: "p_fps".to_string(),
            enabled: false,
        });

        assert_eq!(cfg.resolve_profile_for_exe("cs2.exe"), Some("p_fps"));
        assert_eq!(
            cfg.resolve_profile_for_exe(r"C:\Games\Counter-Strike\cs2.exe"),
            Some("p_fps")
        );
        // Disabled rule falls back to default
        assert_eq!(
            cfg.resolve_profile_for_exe("valorant.exe"),
            Some("p_default")
        );
        assert_eq!(cfg.resolve_profile_for_exe("chrome.exe"), Some("p_default"));

        cfg.auto_switch_enabled = false;
        assert_eq!(cfg.resolve_profile_for_exe("cs2.exe"), None);
    }
}
