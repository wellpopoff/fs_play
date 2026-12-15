use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::platform::registry;

pub const APP_FOLDER: &str = "fs_play";
const LEGACY_APP_FOLDER: &str = "RustPlayer";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "fs_play";
const LEGACY_RUN_VALUE: &str = "RustPlayer";
/// Bumped when defaults change and older settings files must be migrated.
const SETTINGS_VERSION: u32 = 3;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    pub settings_version: u32,
    pub volume: f32,
    pub muted: bool,
    /// "off" | "one" | "all"
    pub repeat: String,
    pub shuffle: bool,
    pub close_to_tray: bool,
    pub autostart: bool,
    pub hardware_decoding: bool,
    pub start_fullscreen: bool,
    pub kiosk_mode: bool,
    pub fullscreen_monitor: Option<String>,
    pub last_folder: Option<String>,
    pub show_playlist: bool,
    pub window_size: Option<[f32; 2]>,
    pub window_pos: Option<[f32; 2]>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            settings_version: SETTINGS_VERSION,
            volume: 0.8,
            muted: false,
            repeat: "one".to_string(),
            shuffle: false,
            close_to_tray: true,
            autostart: false,
            hardware_decoding: true,
            start_fullscreen: true,
            kiosk_mode: false,
            fullscreen_monitor: None,
            last_folder: None,
            show_playlist: false,
            window_size: None,
            window_pos: None,
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        let path = config_path();
        let legacy_path = legacy_config_path();
        let (source, is_legacy) = if path.exists() {
            (path.clone(), false)
        } else if legacy_path.exists() {
            (legacy_path, true)
        } else {
            return Self::default();
        };

        let text = match fs::read_to_string(&source) {
            Ok(text) => text,
            Err(_) => return Self::default(),
        };
        let text = text.trim_start_matches('\u{feff}');
        let value: serde_json::Value = match serde_json::from_str(text) {
            Ok(value) => value,
            Err(err) => {
                log::warn!("cannot parse {}: {err}", source.display());
                return Self::default();
            }
        };
        // The container-level `#[serde(default)]` fills missing fields from
        // `Settings::default()` (which already has the new version number), so
        // remember whether the file actually carried the marker.
        let has_version = value.get("settings_version").is_some();
        let mut settings: Settings = match serde_json::from_value(value) {
            Ok(settings) => settings,
            Err(err) => {
                log::warn!("cannot parse {}: {err}", source.display());
                return Self::default();
            }
        };

        // Files written by versions before 0.2.0 have no `settings_version`.
        // The new defaults are: fullscreen on start, repeat one file.
        let needs_migration = !has_version || settings.settings_version < SETTINGS_VERSION;
        if needs_migration {
            if !has_version || settings.settings_version < 2 {
                settings.start_fullscreen = true;
                settings.repeat = "one".to_string();
            }
            settings.settings_version = SETTINGS_VERSION;
        }
        // Moving from the old product folder always enables the new default
        // (fullscreen on start), even if the old file explicitly disabled it.
        if is_legacy {
            settings.start_fullscreen = true;
        }
        if needs_migration || is_legacy {
            // Always write to the new location (this also completes the rename
            // from the old `RustPlayer` settings folder).
            settings.save();
        }
        settings
    }

    pub fn save(&self) {
        let path = config_path();
        if let Some(dir) = path.parent()
            && let Err(err) = fs::create_dir_all(dir)
        {
            log::warn!("cannot create config dir {}: {err}", dir.display());
            return;
        }
        match serde_json::to_string_pretty(self) {
            Ok(text) => {
                // Write atomically: a crash mid-write must not corrupt the
                // existing settings file.
                let tmp = path.with_extension("json.tmp");
                if let Err(err) = fs::write(&tmp, text) {
                    log::warn!("cannot write {}: {err}", tmp.display());
                    return;
                }
                if let Err(err) = fs::rename(&tmp, &path) {
                    log::warn!("cannot replace {}: {err}", path.display());
                    let _ = fs::remove_file(&tmp);
                }
            }
            Err(err) => log::warn!("cannot serialize settings: {err}"),
        }
    }
}

pub fn config_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join(APP_FOLDER)
}

pub fn config_path() -> PathBuf {
    config_dir().join("settings.json")
}

fn legacy_config_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join(LEGACY_APP_FOLDER).join("settings.json")
}

/// Remove the `Run` value created by versions named "RustPlayer".
pub fn cleanup_legacy_autostart() {
    registry::delete_value(RUN_KEY, LEGACY_RUN_VALUE);
}

pub fn exe_path() -> Option<PathBuf> {
    std::env::current_exe().ok()
}

pub fn is_autostart_enabled() -> bool {
    let Some(command) = autostart_command() else {
        return false;
    };
    registry::get_string(RUN_KEY, RUN_VALUE)
        .is_some_and(|value| value.trim_matches('"') == command.trim_matches('"'))
}

/// Update the `HKCU\...\Run` entry. Returns true on success.
pub fn set_autostart(enabled: bool) -> bool {
    let Some(command) = autostart_command() else {
        return false;
    };
    if enabled {
        registry::set_path_string(RUN_KEY, Some(RUN_VALUE), &command)
    } else {
        registry::delete_value(RUN_KEY, RUN_VALUE)
    }
}

fn autostart_command() -> Option<String> {
    let exe = exe_path()?;
    Some(format!("\"{}\"", exe.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_settings_without_kiosk_mode_default_to_false() {
        let json = r##"{
            "settings_version": 2,
            "volume": 0.5,
            "muted": false,
            "repeat": "all",
            "shuffle": false,
            "close_to_tray": true,
            "autostart": false,
            "hardware_decoding": true,
            "start_fullscreen": false,
            "fullscreen_monitor": null,
            "last_folder": null,
            "show_playlist": false,
            "window_size": null,
            "window_pos": null
        }"##;
        let settings: Settings = serde_json::from_str(json).expect("valid settings");
        assert!(!settings.kiosk_mode);
        assert_eq!(settings.settings_version, 2);
    }

    #[test]
    fn kiosk_mode_roundtrips() {
        let settings = Settings {
            kiosk_mode: true,
            ..Settings::default()
        };
        let json = serde_json::to_string(&settings).expect("serialize");
        let restored: Settings = serde_json::from_str(&json).expect("deserialize");
        assert!(restored.kiosk_mode);
    }
}
