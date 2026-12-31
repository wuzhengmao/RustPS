use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use rustps::settings::{
    LlmConfig, load_llm_config_from, resolve_llm_config, save_llm_config_to,
};
use rustps::ui::ai_settings::{AiSettingsDraft, env_override_hint, mask_secret};

fn env_from<const N: usize>(pairs: [(&str, &str); N]) -> impl Fn(&str) -> Option<OsString> {
    let map: HashMap<String, String> = pairs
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
            "rustps-ai-settings-{}-{tag}-{id}",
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

fn valid_config() -> LlmConfig {
    LlmConfig {
        base_url: "https://example.com/v1".to_string(),
        model: "demo-model".to_string(),
        api_key: "sk-demo".to_string(),
    }
}

#[test]
fn ai_settings_draft_from_config_roundtrip() {
    let config = valid_config();
    let draft = AiSettingsDraft::from_llm_config(&config);
    assert_eq!(draft.base_url, config.base_url);
    assert_eq!(draft.model, config.model);
    assert_eq!(draft.api_key, config.api_key);
    assert_eq!(draft.validate().expect("合法配置应通过校验"), config);
}

#[test]
fn ai_settings_validate_trims_fields() {
    let draft = AiSettingsDraft {
        base_url: "  https://example.com/v1  ".to_string(),
        model: "  demo-model  ".to_string(),
        api_key: "  sk-demo  ".to_string(),
    };
    let config = draft.validate().expect("trim 后应合法");
    assert_eq!(config.base_url, "https://example.com/v1");
    assert_eq!(config.model, "demo-model");
    assert_eq!(config.api_key, "sk-demo");
}

#[test]
fn ai_settings_validate_rejects_empty_and_bad_base_url() {
    for base_url in ["", "   "] {
        let draft = AiSettingsDraft {
            base_url: base_url.to_string(),
            model: "demo-model".to_string(),
            api_key: String::new(),
        };
        assert_eq!(draft.validate(), Err("Base URL 不能为空".to_string()));
    }
    for base_url in ["ftp://x", "example.com", "http:/x"] {
        let draft = AiSettingsDraft {
            base_url: base_url.to_string(),
            model: "demo-model".to_string(),
            api_key: String::new(),
        };
        assert_eq!(
            draft.validate(),
            Err("Base URL 必须以 http:// 或 https:// 开头".to_string()),
            "base_url: {base_url}"
        );
    }
    for base_url in ["http://localhost:8080/v1", "https://api.example.com/v1"] {
        let draft = AiSettingsDraft {
            base_url: base_url.to_string(),
            model: "demo-model".to_string(),
            api_key: String::new(),
        };
        assert!(draft.validate().is_ok(), "base_url: {base_url}");
    }
}

#[test]
fn ai_settings_validate_rejects_empty_model() {
    for model in ["", "   "] {
        let draft = AiSettingsDraft {
            base_url: "https://example.com/v1".to_string(),
            model: model.to_string(),
            api_key: String::new(),
        };
        assert_eq!(draft.validate(), Err("模型名称不能为空".to_string()));
    }
}

#[test]
fn ai_settings_validate_allows_empty_api_key() {
    let draft = AiSettingsDraft {
        base_url: "https://example.com/v1".to_string(),
        model: "demo-model".to_string(),
        api_key: String::new(),
    };
    let config = draft.validate().expect("API Key 允许为空");
    assert_eq!(config.api_key, "");

    let whitespace = AiSettingsDraft {
        api_key: "   ".to_string(),
        ..draft
    };
    let config = whitespace.validate().expect("空白 API Key 视为空");
    assert_eq!(config.api_key, "");
}

#[test]
fn mask_secret_replaces_each_char() {
    assert_eq!(mask_secret(""), "");
    assert_eq!(mask_secret("abc"), "•••");
    assert_eq!(mask_secret("中文ab"), "••••");
    assert_eq!(mask_secret("sk-123").chars().count(), 6);
    assert!(mask_secret("sk-123").chars().all(|character| character == '•'));
}

#[test]
fn env_override_hint_detects_any_non_empty_var() {
    const HINT: &str = "部分配置由环境变量覆盖，保存后仅对未被覆盖的项生效";
    assert_eq!(env_override_hint(&env_from([])), None);
    assert_eq!(
        env_override_hint(&env_from([
            ("RUSTPS_LLM_API_KEY", ""),
            ("RUSTPS_LLM_BASE_URL", ""),
            ("RUSTPS_LLM_MODEL", ""),
        ])),
        None
    );
    for key in [
        "RUSTPS_LLM_API_KEY",
        "RUSTPS_LLM_BASE_URL",
        "RUSTPS_LLM_MODEL",
    ] {
        let hint = env_override_hint(&env_from([(key, "value")]));
        assert_eq!(hint, Some(HINT), "key: {key}");
    }
    assert_eq!(
        env_override_hint(&env_from([
            ("RUSTPS_LLM_API_KEY", "k"),
            ("RUSTPS_LLM_MODEL", "m"),
        ])),
        Some(HINT)
    );
}

#[test]
fn ai_settings_save_load_roundtrip_and_env_override() {
    let dir = TempDir::new("roundtrip");
    let path = dir.path().join("nested").join("settings.json");

    let draft = AiSettingsDraft {
        base_url: "  https://saved.example/v1  ".to_string(),
        model: "  saved-model  ".to_string(),
        api_key: "  sk-saved  ".to_string(),
    };
    let config = draft.validate().expect("草稿应合法");
    save_llm_config_to(&path, &config).expect("保存配置");
    assert_eq!(load_llm_config_from(&path), config);

    let env = env_from([
        ("RUSTPS_LLM_API_KEY", "sk-env"),
        ("RUSTPS_LLM_MODEL", "env-model"),
    ]);
    let effective = resolve_llm_config(&config, env);
    assert_eq!(effective.base_url, "https://saved.example/v1");
    assert_eq!(effective.model, "env-model");
    assert_eq!(effective.api_key, "sk-env");
    assert_eq!(load_llm_config_from(&path), config, "环境变量不写回配置文件");
}
