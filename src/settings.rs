//! User settings: theme mode, LLM configuration and persistence to `settings.json`.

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
///
/// 说明：既有测试以结构体字面量 `Settings { theme: ... }` 构造该类型，因此这里不能新增字段；
/// LLM 配置以 `settings.json` 的 `llm` 对象持久化，通过 `load_llm_config_from` /
/// `save_llm_config_to` 等伴生 API 读写，保存主题时会保留已有的 `llm` 字段。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeMode,
}

/// Default base URL for the OpenAI-compatible Chat Completions API.
pub const DEFAULT_LLM_BASE_URL: &str = "https://api.openai.com/v1";
/// Default model name used when `settings.json` does not configure one.
pub const DEFAULT_LLM_MODEL: &str = "gpt-4o-mini";
/// Environment variable overriding the LLM API key.
pub const LLM_API_KEY_ENV: &str = "RUSTPS_LLM_API_KEY";
/// Environment variable overriding the LLM base URL.
pub const LLM_BASE_URL_ENV: &str = "RUSTPS_LLM_BASE_URL";
/// Environment variable overriding the LLM model.
pub const LLM_MODEL_ENV: &str = "RUSTPS_LLM_MODEL";

/// LLM configuration persisted under the `llm` key of `settings.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LlmConfig {
    pub base_url: String,
    pub model: String,
    pub api_key: String,
}

impl Default for LlmConfig {
    fn default() -> Self {
        Self {
            base_url: DEFAULT_LLM_BASE_URL.to_string(),
            model: DEFAULT_LLM_MODEL.to_string(),
            api_key: String::new(),
        }
    }
}

impl LlmConfig {
    /// 是否已配置 API Key（空白视为未配置）。
    pub fn is_configured(&self) -> bool {
        !self.api_key.trim().is_empty()
    }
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

fn current_platform() -> SettingsPlatform {
    #[cfg(target_os = "windows")]
    {
        SettingsPlatform::Windows
    }
    #[cfg(not(target_os = "windows"))]
    {
        SettingsPlatform::Other
    }
}

/// Path of the user's `settings.json` on the current platform.
pub fn settings_path() -> Option<PathBuf> {
    settings_path_for(current_platform(), |key| std::env::var_os(key))
}

/// Load settings from `path`, falling back to defaults when the file is missing or invalid.
pub fn load_from(path: &Path) -> Settings {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<Settings>(&text).ok())
        .unwrap_or_default()
}

/// Write settings to `path`, creating parent directories as needed.
///
/// 若已有配置文件包含 `llm` 字段，会一并保留，避免保存主题时丢失 LLM 配置。
pub fn save_to(path: &Path, settings: &Settings) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut root = read_json_object(path);
    let theme = serde_json::to_value(settings.theme).map_err(io::Error::other)?;
    root.insert("theme".to_string(), theme);
    let value = serde_json::Value::Object(root);
    let json = serde_json::to_vec_pretty(&value).map_err(io::Error::other)?;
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

fn read_json_object(path: &Path) -> serde_json::Map<String, serde_json::Value> {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|value| match value {
            serde_json::Value::Object(map) => Some(map),
            _ => None,
        })
        .unwrap_or_default()
}

/// Load the LLM configuration from `path`.
///
/// 文件不存在、`llm` 字段缺失或格式无效时返回默认配置；旧的 `settings.json`
/// （只有 `theme` 等字段）因此可以正常加载。
pub fn load_llm_config_from(path: &Path) -> LlmConfig {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|value| value.get("llm").cloned())
        .and_then(|llm| serde_json::from_value::<LlmConfig>(llm).ok())
        .unwrap_or_default()
}

/// Load the LLM configuration from the platform default `settings.json`.
pub fn load_llm_config() -> LlmConfig {
    settings_path()
        .map(|path| load_llm_config_from(&path))
        .unwrap_or_default()
}

/// Write the LLM configuration into `path` as the `llm` object, preserving other keys.
pub fn save_llm_config_to(path: &Path, llm: &LlmConfig) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut root = read_json_object(path);
    let value = serde_json::to_value(llm).map_err(io::Error::other)?;
    root.insert("llm".to_string(), value);
    let value = serde_json::Value::Object(root);
    let json = serde_json::to_vec_pretty(&value).map_err(io::Error::other)?;
    fs::write(path, json)
}

/// Save the LLM configuration to the platform default `settings.json`.
pub fn save_llm_config(llm: &LlmConfig) -> io::Result<()> {
    let path = settings_path()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "settings directory unavailable"))?;
    save_llm_config_to(&path, llm)
}

fn env_override(env: &impl Fn(&str) -> Option<OsString>, key: &str) -> Option<String> {
    env(key)
        .filter(|value| !value.is_empty())
        .and_then(|value| value.into_string().ok())
        .filter(|value| !value.is_empty())
}

/// 将环境变量覆盖应用到给定的 LLM 配置上（非空环境变量优先于配置文件值）。
pub fn resolve_llm_config(
    config: &LlmConfig,
    env: impl Fn(&str) -> Option<OsString>,
) -> LlmConfig {
    LlmConfig {
        base_url: env_override(&env, LLM_BASE_URL_ENV).unwrap_or_else(|| config.base_url.clone()),
        model: env_override(&env, LLM_MODEL_ENV).unwrap_or_else(|| config.model.clone()),
        api_key: env_override(&env, LLM_API_KEY_ENV).unwrap_or_else(|| config.api_key.clone()),
    }
}

/// 读取平台默认 `settings.json` 的 LLM 配置并应用环境变量覆盖，得到生效配置。
pub fn effective_llm_config(env: impl Fn(&str) -> Option<OsString>) -> LlmConfig {
    let base = settings_path_for(current_platform(), &env)
        .map(|path| load_llm_config_from(&path))
        .unwrap_or_default();
    resolve_llm_config(&base, env)
}
