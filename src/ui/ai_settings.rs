//! AI 设置纯逻辑：草稿转换、校验、密文与环境变量覆盖提示。

use std::ffi::OsString;

use crate::settings::{LLM_API_KEY_ENV, LLM_BASE_URL_ENV, LLM_MODEL_ENV, LlmConfig};

/// 环境变量覆盖提示文案。
pub const ENV_OVERRIDE_HINT: &str = "部分配置由环境变量覆盖，保存后仅对未被覆盖的项生效";

/// AI 设置页的编辑草稿。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AiSettingsDraft {
    pub base_url: String,
    pub model: String,
    pub api_key: String,
}

impl AiSettingsDraft {
    /// 由已有配置生成草稿。
    pub fn from_llm_config(config: &LlmConfig) -> Self {
        Self {
            base_url: config.base_url.clone(),
            model: config.model.clone(),
            api_key: config.api_key.clone(),
        }
    }

    /// 校验草稿并生成配置；错误文案面向用户展示。
    pub fn validate(&self) -> Result<LlmConfig, String> {
        let base_url = self.base_url.trim();
        let model = self.model.trim();
        let api_key = self.api_key.trim();
        if base_url.is_empty() {
            return Err("Base URL 不能为空".to_string());
        }
        if !base_url.starts_with("http://") && !base_url.starts_with("https://") {
            return Err("Base URL 必须以 http:// 或 https:// 开头".to_string());
        }
        if model.is_empty() {
            return Err("模型名称不能为空".to_string());
        }
        Ok(LlmConfig {
            base_url: base_url.to_string(),
            model: model.to_string(),
            api_key: api_key.to_string(),
        })
    }
}

/// 把密钥按字符替换为圆点，避免明文展示。
pub fn mask_secret(secret: &str) -> String {
    secret.chars().map(|_| '•').collect()
}

/// 任一 `RUSTPS_LLM_*` 环境变量非空时返回覆盖提示。
pub fn env_override_hint(env: &impl Fn(&str) -> Option<OsString>) -> Option<&'static str> {
    let is_set = |key: &str| env(key).is_some_and(|value| !value.is_empty());
    if is_set(LLM_API_KEY_ENV) || is_set(LLM_BASE_URL_ENV) || is_set(LLM_MODEL_ENV) {
        Some(ENV_OVERRIDE_HINT)
    } else {
        None
    }
}
