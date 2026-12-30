//! User settings: theme mode and persistence to `settings.json`.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// User-selectable theme modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    Light,
    Dark,
    #[default]
    System,
}

/// Persisted application settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeMode,
}

/// Platform family used to resolve the settings file location.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsPlatform {
    Windows,
    Other,
}

/// Resolve the `settings.json` path for the given platform and environment lookup.
pub fn settings_path_for(
    platform: SettingsPlatform,
    env: impl Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    match platform {
        SettingsPlatform::Windows => env("APPDATA")
            .filter(|value| !value.is_empty())
            .map(|value| PathBuf::from(value).join("RustPS").join("settings.json")),
        SettingsPlatform::Other => {
            let xdg_config_home = env("XDG_CONFIG_HOME")
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .map(|path| path.join("rustps"));
            if let Some(dir) = xdg_config_home {
                return Some(dir.join("settings.json"));
            }
            env("HOME")
                .filter(|value| !value.is_empty())
                .map(|value| {
                    PathBuf::from(value)
                        .join(".config")
                        .join("rustps")
                        .join("settings.json")
                })
        }
    }
}

/// Path of the user's `settings.json` on the current platform.
pub fn settings_path() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let platform = SettingsPlatform::Windows;
    #[cfg(not(target_os = "windows"))]
    let platform = SettingsPlatform::Other;
    settings_path_for(platform, |key| std::env::var_os(key))
}

/// Load settings from `path`, falling back to defaults when the file is missing or invalid.
pub fn load_from(path: &Path) -> Settings {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<Settings>(&text).ok())
        .unwrap_or_default()
}

/// Write settings to `path`, creating parent directories as needed.
pub fn save_to(path: &Path, settings: &Settings) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_vec_pretty(settings).map_err(io::Error::other)?;
    fs::write(path, json)
}

/// Load settings from the platform default location.
pub fn load() -> Settings {
    settings_path()
        .map(|path| load_from(&path))
        .unwrap_or_default()
}

/// Save settings to the platform default location.
pub fn save(settings: &Settings) -> io::Result<()> {
    let path = settings_path()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "settings directory unavailable"))?;
    save_to(&path, settings)
}
