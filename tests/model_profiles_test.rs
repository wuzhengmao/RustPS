use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use rustps::settings::{
    DEFAULT_LLM_BASE_URL, DEFAULT_LLM_MODEL, DEFAULT_PROFILE_ID, DEFAULT_PROFILE_NAME, LlmConfig,
    ModelProfile, ModelSettings, Settings, ThemeMode, effective_model_config, load_from,
    load_llm_config_from, load_model_settings_from, save_model_settings_to, save_to,
    validate_profile_name,
};
use serde_json::Value;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-model-profiles-{}-{tag}-{id}",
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

fn env_from<const N: usize>(pairs: [(&str, &str); N]) -> impl Fn(&str) -> Option<OsString> {
    let map: HashMap<String, String> = pairs
        .into_iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect();
    move |key| map.get(key).map(OsString::from)
}

fn profile_with_id(id: &str) -> ModelProfile {
    ModelProfile {
        id: id.to_string(),
        name: format!("档案 {id}"),
        base_url: format!("https://{id}.example/v1"),
        model: format!("model-{id}"),
        api_key: format!("key-{id}"),
        supports_vision: true,
    }
}

#[test]
fn model_settings_migrates_from_llm_config_key() {
    let dir = TempDir::new("migrate");
    let path = dir.path().join("settings.json");
    let legacy = LlmConfig {
        base_url: "http://127.0.0.1:9999/v1".to_string(),
        model: "legacy-model".to_string(),
        api_key: "sk-legacy".to_string(),
    };
    std::fs::write(
        &path,
        r#"{"theme":"dark","llm":{"base_url":"http://127.0.0.1:9999/v1","model":"legacy-model","api_key":"sk-legacy"}}"#,
    )
    .unwrap();
    let loaded = load_model_settings_from(&path);
    assert_eq!(loaded.profiles.len(), 1);
    let profile = &loaded.profiles[0];
    assert_eq!(profile.id, DEFAULT_PROFILE_ID);
    assert_eq!(profile.name, DEFAULT_PROFILE_NAME);
    assert_eq!(profile.base_url, legacy.base_url);
    assert_eq!(profile.model, legacy.model);
    assert_eq!(profile.api_key, legacy.api_key);
    assert_eq!(loaded.active_id.as_deref(), Some(DEFAULT_PROFILE_ID));
    assert_eq!(loaded.active(), Some(profile));
    assert_eq!(loaded.active_config(), legacy);

    // 缺失、无效或空 profiles 的 models 键都回退到由 llm 迁移
    for raw in [
        r#"{"llm":{"model":"legacy-model"}}"#,
        r#"{"models":"broken","llm":{"model":"legacy-model"}}"#,
        r#"{"models":{},"llm":{"model":"legacy-model"}}"#,
        r#"{"models":{"profiles":[]},"llm":{"model":"legacy-model"}}"#,
    ] {
        std::fs::write(&path, raw).unwrap();
        let migrated = load_model_settings_from(&path);
        assert_eq!(migrated.profiles.len(), 1, "raw: {raw}");
        assert_eq!(migrated.profiles[0].id, DEFAULT_PROFILE_ID);
        assert_eq!(migrated.profiles[0].name, DEFAULT_PROFILE_NAME);
        assert_eq!(migrated.profiles[0].model, "legacy-model");
        assert_eq!(migrated.active_id.as_deref(), Some(DEFAULT_PROFILE_ID));
    }
}

#[test]
fn model_settings_missing_file_gives_default_profile() {
    let dir = TempDir::new("missing");
    let missing = dir.path().join("missing.json");
    let loaded = load_model_settings_from(&missing);
    assert_eq!(loaded.profiles.len(), 1);
    let profile = &loaded.profiles[0];
    assert_eq!(profile.id, "default");
    assert_eq!(profile.id, DEFAULT_PROFILE_ID);
    assert_eq!(profile.name, "默认");
    assert_eq!(profile.name, DEFAULT_PROFILE_NAME);
    assert_eq!(profile.base_url, DEFAULT_LLM_BASE_URL);
    assert_eq!(profile.model, DEFAULT_LLM_MODEL);
    assert!(profile.api_key.is_empty());
    assert_eq!(loaded.active_id.as_deref(), Some(DEFAULT_PROFILE_ID));
    assert_eq!(loaded.active_config(), LlmConfig::default());
}

#[test]
fn model_settings_save_roundtrip_syncs_llm_and_preserves_theme() {
    let dir = TempDir::new("roundtrip");
    let path = dir.path().join("nested").join("settings.json");
    save_to(&path, &Settings { theme: ThemeMode::Dark }).unwrap();

    let first = ModelProfile::from_llm_config(
        "default",
        "默认",
        &LlmConfig {
            base_url: "https://one.example/v1".to_string(),
            model: "model-one".to_string(),
            api_key: "sk-one".to_string(),
        },
    );
    let second = ModelProfile {
        id: "profile-1".to_string(),
        name: "工作".to_string(),
        base_url: "https://two.example/v1".to_string(),
        model: "model-two".to_string(),
        api_key: "sk-two".to_string(),
        supports_vision: true,
    };
    let mut settings = ModelSettings::with_default_profile(&first.to_llm_config());
    settings.upsert_profile(second.clone());
    assert!(settings.set_active("profile-1"));
    save_model_settings_to(&path, &settings).unwrap();

    assert_eq!(load_model_settings_from(&path), settings);
    assert_eq!(load_llm_config_from(&path), second.to_llm_config());
    assert_eq!(load_from(&path).theme, ThemeMode::Dark);

    let raw: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(raw["theme"], "dark");
    assert_eq!(raw["models"]["active_id"], "profile-1");
    assert_eq!(raw["models"]["profiles"].as_array().unwrap().len(), 2);
    assert_eq!(raw["llm"]["base_url"], "https://two.example/v1");
    assert_eq!(raw["llm"]["model"], "model-two");
    assert_eq!(raw["llm"]["api_key"], "sk-two");
}

#[test]
fn model_settings_set_active_drives_effective_config() {
    let first = ModelProfile {
        id: "a".to_string(),
        name: "A".to_string(),
        base_url: "https://a.example/v1".to_string(),
        model: "model-a".to_string(),
        api_key: "key-a".to_string(),
        supports_vision: true,
    };
    let second = ModelProfile {
        id: "b".to_string(),
        name: "B".to_string(),
        base_url: "https://b.example/v1".to_string(),
        model: "model-b".to_string(),
        api_key: "key-b".to_string(),
        supports_vision: true,
    };
    let mut settings = ModelSettings::default();
    settings.upsert_profile(first.clone());
    settings.upsert_profile(second.clone());
    assert_eq!(settings.active_id.as_deref(), Some("a"));
    assert_eq!(settings.active_config(), first.to_llm_config());

    assert!(settings.set_active("b"));
    assert_eq!(settings.active_id.as_deref(), Some("b"));
    assert_eq!(settings.active().unwrap(), &second);
    assert_eq!(settings.active_config(), second.to_llm_config());

    assert!(!settings.set_active("missing"));
    assert_eq!(settings.active_id.as_deref(), Some("b"));
    assert_eq!(settings.active_config(), second.to_llm_config());

    let no_env = |_: &str| None::<OsString>;
    assert_eq!(
        effective_model_config(&settings, no_env),
        second.to_llm_config()
    );
}

#[test]
fn model_settings_effective_config_applies_env_overrides() {
    let profile = ModelProfile {
        id: "p".to_string(),
        name: "P".to_string(),
        base_url: "https://file.example/v1".to_string(),
        model: "file-model".to_string(),
        api_key: "file-key".to_string(),
        supports_vision: true,
    };
    let mut settings = ModelSettings::with_default_profile(&LlmConfig::default());
    settings.upsert_profile(profile.clone());
    assert!(settings.set_active("p"));

    let resolved = effective_model_config(
        &settings,
        env_from([
            ("RUSTPS_LLM_API_KEY", "env-key"),
            ("RUSTPS_LLM_BASE_URL", "https://env.example/v1"),
            ("RUSTPS_LLM_MODEL", "env-model"),
        ]),
    );
    assert_eq!(resolved.base_url, "https://env.example/v1");
    assert_eq!(resolved.model, "env-model");
    assert_eq!(resolved.api_key, "env-key");

    let unchanged = effective_model_config(
        &settings,
        env_from([
            ("RUSTPS_LLM_API_KEY", ""),
            ("RUSTPS_LLM_BASE_URL", ""),
            ("RUSTPS_LLM_MODEL", ""),
        ]),
    );
    assert_eq!(unchanged, profile.to_llm_config());
}

#[test]
fn model_settings_upsert_and_remove_profiles() {
    let mut settings = ModelSettings::default();
    assert_eq!(settings.active(), None);
    assert_eq!(settings.active_config(), LlmConfig::default());

    let first = profile_with_id("p1");
    let second = profile_with_id("p2");
    settings.upsert_profile(first.clone());
    assert_eq!(settings.profiles.len(), 1);
    assert_eq!(settings.active_id.as_deref(), Some("p1"));

    let updated = ModelProfile {
        name: "一改".to_string(),
        model: "m1-new".to_string(),
        ..first.clone()
    };
    settings.upsert_profile(updated.clone());
    assert_eq!(settings.profiles.len(), 1, "同 id 应替换而不是追加");
    assert_eq!(settings.profiles[0], updated);

    settings.upsert_profile(second.clone());
    assert_eq!(settings.profiles.len(), 2);
    assert_eq!(settings.active_id.as_deref(), Some("p1"));

    assert!(settings.remove_profile("p2"));
    assert!(!settings.remove_profile("p2"));
    assert_eq!(settings.active_id.as_deref(), Some("p1"));

    settings.upsert_profile(second.clone());
    assert!(settings.set_active("p2"));
    assert!(settings.remove_profile("p2"));
    assert_eq!(settings.active_id.as_deref(), Some("p1"));
    assert_eq!(settings.active().unwrap().id, "p1");

    assert!(settings.remove_profile("p1"));
    assert!(settings.profiles.is_empty());
    assert_eq!(settings.active_id, None);
    assert_eq!(settings.active(), None);
}

#[test]
fn model_settings_new_profile_id_is_unique_and_normalize() {
    let mut settings = ModelSettings::default();
    assert_eq!(settings.new_profile_id(), "profile-1");
    settings.upsert_profile(profile_with_id("profile-1"));
    assert_eq!(settings.new_profile_id(), "profile-2");
    settings.upsert_profile(profile_with_id("profile-3"));
    assert_eq!(settings.new_profile_id(), "profile-2", "应取最小未占用编号");
    settings.upsert_profile(profile_with_id("profile-2"));
    assert_eq!(settings.new_profile_id(), "profile-4");

    let mut dangling = settings.clone();
    dangling.active_id = Some("missing".to_string());
    dangling.normalize();
    assert_eq!(dangling.active_id.as_deref(), Some("profile-1"));

    let mut none_active = settings.clone();
    none_active.active_id = None;
    none_active.normalize();
    assert_eq!(none_active.active_id.as_deref(), Some("profile-1"));

    let mut valid = settings.clone();
    valid.active_id = Some("profile-3".to_string());
    valid.normalize();
    assert_eq!(valid.active_id.as_deref(), Some("profile-3"));

    let mut empty = ModelSettings {
        profiles: Vec::new(),
        active_id: Some("ghost".to_string()),
    };
    empty.normalize();
    assert_eq!(empty.active_id, None);
    assert_eq!(empty.active(), None);
}

#[test]
fn model_profile_summary_and_llm_config_roundtrip() {
    let config = LlmConfig {
        base_url: "https://api.example.com/v1".to_string(),
        model: "gpt-4o-mini".to_string(),
        api_key: "sk-roundtrip".to_string(),
    };
    let profile = ModelProfile::from_llm_config("default", "默认", &config);
    assert_eq!(profile.id, "default");
    assert_eq!(profile.name, "默认");
    assert_eq!(profile.summary(), "默认 · gpt-4o-mini");
    assert_eq!(profile.to_llm_config(), config);
    let renamed = ModelProfile::from_llm_config("p1", "工作", &profile.to_llm_config());
    assert_eq!(renamed.summary(), "工作 · gpt-4o-mini");

    // 缺少 api_key 字段时按空字符串容错
    let legacy: ModelProfile = serde_json::from_str(
        r#"{"id":"x","name":"旧档案","base_url":"https://x.example/v1","model":"m"}"#,
    )
    .unwrap();
    assert_eq!(legacy.api_key, "");
    assert!(legacy.supports_vision, "缺少 supports_vision 时默认应为 true");
    assert_eq!(legacy.summary(), "旧档案 · m");
}

#[test]
fn validate_profile_name_rules() {
    assert_eq!(validate_profile_name("  默认  "), Ok("默认".to_string()));
    assert_eq!(validate_profile_name(""), Err("档案名称不能为空".to_string()));
    assert_eq!(
        validate_profile_name("   \t "),
        Err("档案名称不能为空".to_string())
    );
    let forty = "名".repeat(40);
    assert_eq!(validate_profile_name(&forty), Ok(forty.clone()));
    assert_eq!(validate_profile_name(&format!(" {forty} ")), Ok(forty));
    let forty_one = "名".repeat(41);
    assert_eq!(
        validate_profile_name(&forty_one),
        Err("档案名称不能超过 40 个字符".to_string())
    );
}

#[test]
fn save_model_settings_keeps_other_json_keys() {
    let dir = TempDir::new("keep");
    let path = dir.path().join("settings.json");
    std::fs::write(
        &path,
        r#"{
            "theme": "light",
            "custom_key": {"a": 1, "b": "保留"},
            "llm": {"base_url": "https://old.example/v1", "model": "old-model", "api_key": "old-key"}
        }"#,
    )
    .unwrap();

    let profile = ModelProfile {
        id: "default".to_string(),
        name: "默认".to_string(),
        base_url: "https://new.example/v1".to_string(),
        model: "new-model".to_string(),
        api_key: "new-key".to_string(),
        supports_vision: true,
    };
    let mut settings = ModelSettings::with_default_profile(&LlmConfig::default());
    settings.upsert_profile(profile);
    settings.set_active("default");
    save_model_settings_to(&path, &settings).unwrap();

    let raw: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(raw["theme"], "light");
    assert_eq!(raw["custom_key"]["a"], 1);
    assert_eq!(raw["custom_key"]["b"], "保留");
    assert_eq!(raw["llm"]["base_url"], "https://new.example/v1");
    assert_eq!(raw["llm"]["model"], "new-model");
    assert_eq!(raw["llm"]["api_key"], "new-key");
    assert_eq!(raw["models"]["profiles"][0]["id"], "default");
    assert_eq!(raw["models"]["active_id"], "default");
    assert_eq!(load_model_settings_from(&path), settings);
}
