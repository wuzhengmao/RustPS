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
            env("HOME").filter(|value| !value.is_empty()).map(|value| {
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
pub fn resolve_llm_config(config: &LlmConfig, env: impl Fn(&str) -> Option<OsString>) -> LlmConfig {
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

/// 默认模型档案的 id。
pub const DEFAULT_PROFILE_ID: &str = "default";
/// 默认模型档案的名称。
pub const DEFAULT_PROFILE_NAME: &str = "默认";

/// 模型档案默认支持视觉输入（字段缺失时为 true）。
pub fn default_supports_vision() -> bool {
    true
}

/// 单套命名模型档案。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelProfile {
    pub id: String,
    pub name: String,
    pub base_url: String,
    pub model: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default = "default_supports_vision")]
    pub supports_vision: bool,
}

impl ModelProfile {
    /// 由 LLM 配置生成指定 id 与名称的档案。
    pub fn from_llm_config(
        id: impl Into<String>,
        name: impl Into<String>,
        config: &LlmConfig,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            base_url: config.base_url.clone(),
            model: config.model.clone(),
            api_key: config.api_key.clone(),
            supports_vision: true,
        }
    }

    /// 转为 LLM 配置。
    pub fn to_llm_config(&self) -> LlmConfig {
        LlmConfig {
            base_url: self.base_url.clone(),
            model: self.model.clone(),
            api_key: self.api_key.clone(),
        }
    }

    /// 展示文本：「{name} · {model}」。
    pub fn summary(&self) -> String {
        format!("{} · {}", self.name, self.model)
    }
}

/// 持久化到 `settings.json` 的 `models` 对象。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ModelSettings {
    pub profiles: Vec<ModelProfile>,
    pub active_id: Option<String>,
}

impl ModelSettings {
    /// 生成只包含单个「默认」档案的配置。
    pub fn with_default_profile(config: &LlmConfig) -> Self {
        Self {
            profiles: vec![ModelProfile::from_llm_config(
                DEFAULT_PROFILE_ID,
                DEFAULT_PROFILE_NAME,
                config,
            )],
            active_id: Some(DEFAULT_PROFILE_ID.to_string()),
        }
    }

    /// 当前选中档案；`active_id` 缺失或悬空时回退第一个档案，空列表返回 `None`。
    pub fn active(&self) -> Option<&ModelProfile> {
        if let Some(id) = self.active_id.as_deref() {
            if let Some(profile) = self.profiles.iter().find(|profile| profile.id == id) {
                return Some(profile);
            }
        }
        self.profiles.first()
    }

    /// 当前选中档案对应的 LLM 配置；无档案时为默认配置。
    pub fn active_config(&self) -> LlmConfig {
        self.active()
            .map(ModelProfile::to_llm_config)
            .unwrap_or_default()
    }

    /// 切换到指定 id 的档案；不存在时保持原状态并返回 `false`。
    pub fn set_active(&mut self, id: &str) -> bool {
        if self.profiles.iter().any(|profile| profile.id == id) {
            self.active_id = Some(id.to_string());
            true
        } else {
            false
        }
    }

    /// 按 id 替换或追加档案；`active_id` 为空时设为该档案 id。
    pub fn upsert_profile(&mut self, profile: ModelProfile) {
        let id = profile.id.clone();
        if let Some(existing) = self
            .profiles
            .iter_mut()
            .find(|existing| existing.id == profile.id)
        {
            *existing = profile;
        } else {
            self.profiles.push(profile);
        }
        if self
            .active_id
            .as_deref()
            .is_none_or(|active| active.is_empty())
        {
            self.active_id = Some(id);
        }
    }

    /// 按 id 删除档案；删除当前选中档案时回退到剩余第一个档案。
    pub fn remove_profile(&mut self, id: &str) -> bool {
        let Some(position) = self.profiles.iter().position(|profile| profile.id == id) else {
            return false;
        };
        let removed_active = self.active().is_some_and(|profile| profile.id == id);
        self.profiles.remove(position);
        if removed_active {
            self.active_id = self.profiles.first().map(|profile| profile.id.clone());
        }
        true
    }

    /// 生成最小未占用的 `profile-<n>` 档案 id。
    pub fn new_profile_id(&self) -> String {
        let mut index = 1_u32;
        loop {
            let candidate = format!("profile-{index}");
            if !self.profiles.iter().any(|profile| profile.id == candidate) {
                return candidate;
            }
            index += 1;
        }
    }

    /// 修正悬空或缺失的 `active_id`：档案非空时指向第一个档案。
    pub fn normalize(&mut self) {
        let valid = self
            .active_id
            .as_deref()
            .is_some_and(|id| self.profiles.iter().any(|profile| profile.id == id));
        if !valid {
            self.active_id = self.profiles.first().map(|profile| profile.id.clone());
        }
    }
}

/// 校验档案名称：去首尾空白后非空且不超过 40 个字符。
pub fn validate_profile_name(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("档案名称不能为空".to_string());
    }
    if trimmed.chars().count() > 40 {
        return Err("档案名称不能超过 40 个字符".to_string());
    }
    Ok(trimmed.to_string())
}

/// 从指定 `settings.json` 读取模型档案；缺失或无效时由 `llm` 配置迁移出「默认」档案。
pub fn load_model_settings_from(path: &Path) -> ModelSettings {
    let parsed = fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|value| value.get("models").cloned())
        .and_then(|models| serde_json::from_value::<ModelSettings>(models).ok())
        .filter(|settings| !settings.profiles.is_empty());
    match parsed {
        Some(mut settings) => {
            settings.normalize();
            settings
        }
        None => ModelSettings::with_default_profile(&load_llm_config_from(path)),
    }
}

/// 从平台默认 `settings.json` 读取模型档案。
pub fn load_model_settings() -> ModelSettings {
    settings_path()
        .map(|path| load_model_settings_from(&path))
        .unwrap_or_else(|| ModelSettings::with_default_profile(&LlmConfig::default()))
}

/// 把模型档案写入 `models` 键并同步 `llm` 键，保留文件其他键。
pub fn save_model_settings_to(path: &Path, settings: &ModelSettings) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut root = read_json_object(path);
    let models = serde_json::to_value(settings).map_err(io::Error::other)?;
    root.insert("models".to_string(), models);
    if let Some(profile) = settings.active() {
        let llm = serde_json::to_value(profile.to_llm_config()).map_err(io::Error::other)?;
        root.insert("llm".to_string(), llm);
    }
    let value = serde_json::Value::Object(root);
    let json = serde_json::to_vec_pretty(&value).map_err(io::Error::other)?;
    fs::write(path, json)
}

/// 把模型档案保存到平台默认 `settings.json`。
pub fn save_model_settings(settings: &ModelSettings) -> io::Result<()> {
    let path = settings_path()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "settings directory unavailable"))?;
    save_model_settings_to(&path, settings)
}

/// 当前选中档案配置再应用环境变量覆盖，得到生效配置。
pub fn effective_model_config(
    settings: &ModelSettings,
    env: impl Fn(&str) -> Option<OsString>,
) -> LlmConfig {
    resolve_llm_config(&settings.active_config(), env)
}

/// 单次用户消息允许的模型请求次数默认值。
pub const DEFAULT_MAX_MODEL_REQUESTS: usize = 8;
/// 单次用户消息允许的模型请求次数下限。
pub const MIN_MAX_MODEL_REQUESTS: usize = 1;
/// 单次用户消息允许的模型请求次数上限。
pub const MAX_MAX_MODEL_REQUESTS: usize = 100;

/// 把请求次数钳制到 `MIN_MAX_MODEL_REQUESTS..=MAX_MAX_MODEL_REQUESTS`（0 按下限处理）。
pub fn clamp_max_model_requests(value: usize) -> usize {
    value.clamp(MIN_MAX_MODEL_REQUESTS, MAX_MAX_MODEL_REQUESTS)
}

/// `settings.json` 顶层键名：单次用户消息的模型请求上限。
const MAX_MODEL_REQUESTS_KEY: &str = "max_model_requests";

/// 从指定 `settings.json` 读取模型请求上限；缺失、非整数或越界时回落到默认值。
pub fn load_max_model_requests_from(path: &Path) -> usize {
    read_json_object(path)
        .get(MAX_MODEL_REQUESTS_KEY)
        .and_then(|value| match value {
            serde_json::Value::Number(number) if number.is_u64() || number.is_i64() => {
                number.as_u64()
            }
            _ => None,
        })
        .map(|value| value as usize)
        .filter(|value| (MIN_MAX_MODEL_REQUESTS..=MAX_MAX_MODEL_REQUESTS).contains(value))
        .unwrap_or(DEFAULT_MAX_MODEL_REQUESTS)
}

/// 从平台默认 `settings.json` 读取模型请求上限。
pub fn load_max_model_requests() -> usize {
    settings_path()
        .map(|path| load_max_model_requests_from(&path))
        .unwrap_or(DEFAULT_MAX_MODEL_REQUESTS)
}

/// 把模型请求上限写入 `path` 的顶层键（钳制后保存），保留文件内其它键。
pub fn save_max_model_requests_to(path: &Path, value: usize) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut root = read_json_object(path);
    root.insert(
        MAX_MODEL_REQUESTS_KEY.to_string(),
        serde_json::Value::from(clamp_max_model_requests(value) as u64),
    );
    let value = serde_json::Value::Object(root);
    let json = serde_json::to_vec_pretty(&value).map_err(io::Error::other)?;
    fs::write(path, json)
}

/// 把模型请求上限保存到平台默认 `settings.json`。
pub fn save_max_model_requests(value: usize) -> io::Result<()> {
    let path = settings_path()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "settings directory unavailable"))?;
    save_max_model_requests_to(&path, value)
}
