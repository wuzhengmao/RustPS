use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use rustps::settings::{
    Settings, SettingsPlatform, ThemeMode, load_from, save_to, settings_path_for,
};
use rustps::ui::theme;

fn env_from<const N: usize>(pairs: [(&str, &str); N]) -> impl Fn(&str) -> Option<OsString> {
    let map: std::collections::HashMap<String, String> = pairs
        .into_iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect();
    move |key| map.get(key).map(OsString::from)
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-ui-settings-{}-{tag}-{id}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn settings_roundtrip() {
    let dir = TempDir::new("roundtrip");
    let path = dir.path().join("nested").join("config").join("settings.json");
    assert!(!path.parent().unwrap().exists());

    for mode in [ThemeMode::Light, ThemeMode::Dark, ThemeMode::System] {
        let settings = Settings { theme: mode };
        save_to(&path, &settings).expect("save_to creates parent directories and writes");
        assert!(path.exists());
        assert_eq!(load_from(&path), settings);
    }

    let raw = std::fs::read_to_string(&path).unwrap();
    let value: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(value["theme"], "system");
}

#[test]
fn settings_falls_back_to_default_when_missing_or_corrupt() {
    let dir = TempDir::new("corrupt");
    let missing = dir.path().join("missing.json");
    let loaded = load_from(&missing);
    assert_eq!(loaded, Settings::default());
    assert_eq!(loaded.theme, ThemeMode::System);

    let corrupt_cases = ["", "{", "{\"theme\":\"neon\"}", "{}", "[]", "null"];
    for (index, contents) in corrupt_cases.iter().enumerate() {
        let path = dir.path().join(format!("corrupt-{index}.json"));
        std::fs::write(&path, contents).unwrap();
        let loaded = load_from(&path);
        assert_eq!(loaded, Settings::default(), "contents: {contents:?}");
        assert_eq!(loaded.theme, ThemeMode::System);
    }
}

#[test]
fn theme_mode_serialization() {
    let cases = [
        (ThemeMode::Light, "\"light\""),
        (ThemeMode::Dark, "\"dark\""),
        (ThemeMode::System, "\"system\""),
    ];
    for (mode, expected_json) in cases {
        let json = serde_json::to_string(&mode).unwrap();
        assert_eq!(json, expected_json);
        let roundtrip: ThemeMode = serde_json::from_str(&json).unwrap();
        assert_eq!(roundtrip, mode);

        let settings_json = serde_json::to_string(&Settings { theme: mode }).unwrap();
        assert_eq!(settings_json, format!("{{\"theme\":{expected_json}}}"));
        let settings: Settings = serde_json::from_str(&settings_json).unwrap();
        assert_eq!(settings.theme, mode);
    }

    assert_eq!(ThemeMode::default(), ThemeMode::System);
    assert_eq!(Settings::default().theme, ThemeMode::System);

    let empty: Settings = serde_json::from_str("{}").unwrap();
    assert_eq!(empty.theme, ThemeMode::System);

    // 未知主题值不是合法枚举值；读配置时由 load_from 回退到默认。
    assert!(serde_json::from_str::<Settings>("{\"theme\":\"neon\"}").is_err());
    assert!(serde_json::from_str::<ThemeMode>("\"neon\"").is_err());
}

#[test]
fn theme_resolution_follows_system_and_explicit_mode() {
    assert_eq!(*theme::resolve(ThemeMode::System, true), theme::DARK);
    assert_eq!(*theme::resolve(ThemeMode::System, false), theme::LIGHT);
    assert_eq!(*theme::resolve(ThemeMode::Light, true), theme::LIGHT);
    assert_eq!(*theme::resolve(ThemeMode::Light, false), theme::LIGHT);
    assert_eq!(*theme::resolve(ThemeMode::Dark, true), theme::DARK);
    assert_eq!(*theme::resolve(ThemeMode::Dark, false), theme::DARK);

    assert_ne!(theme::LIGHT.background, theme::DARK.background);
    assert_ne!(theme::LIGHT.text, theme::DARK.text);
}

#[test]
fn settings_path_rules() {
    assert_eq!(
        settings_path_for(
            SettingsPlatform::Windows,
            env_from([("APPDATA", "/tmp/x")])
        ),
        Some(PathBuf::from("/tmp/x/RustPS/settings.json"))
    );
    assert_eq!(
        settings_path_for(SettingsPlatform::Windows, env_from([])),
        None
    );

    assert_eq!(
        settings_path_for(
            SettingsPlatform::Other,
            env_from([("XDG_CONFIG_HOME", "/tmp/y")])
        ),
        Some(PathBuf::from("/tmp/y/rustps/settings.json"))
    );
    assert_eq!(
        settings_path_for(
            SettingsPlatform::Other,
            env_from([("XDG_CONFIG_HOME", ""), ("HOME", "/tmp/h")])
        ),
        Some(PathBuf::from("/tmp/h/.config/rustps/settings.json"))
    );
    assert_eq!(
        settings_path_for(
            SettingsPlatform::Other,
            env_from([("XDG_CONFIG_HOME", "relative/cfg"), ("HOME", "/tmp/h")])
        ),
        Some(PathBuf::from("/tmp/h/.config/rustps/settings.json"))
    );
    assert_eq!(
        settings_path_for(SettingsPlatform::Other, env_from([("HOME", "/tmp/h")])),
        Some(PathBuf::from("/tmp/h/.config/rustps/settings.json"))
    );
    assert_eq!(
        settings_path_for(
            SettingsPlatform::Other,
            env_from([("XDG_CONFIG_HOME", "/tmp/y")])
        ),
        Some(PathBuf::from("/tmp/y/rustps/settings.json"))
    );
    assert_eq!(
        settings_path_for(SettingsPlatform::Other, env_from([])),
        None
    );
}
