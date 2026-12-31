use std::collections::HashMap;
use std::ffi::OsString;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::Arc;

use rustps::llm::{ChatController, ChatMessage, ChatModel, ChatResponse, ToolExecutor};
use rustps::settings::{
    DEFAULT_LLM_BASE_URL, DEFAULT_LLM_MODEL, LlmConfig, Settings, ThemeMode,
    effective_llm_config, load_from, load_llm_config_from, resolve_llm_config,
    save_llm_config_to, save_to,
};
use serde_json::{Value, json};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-llm-config-{}-{tag}-{id}",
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

#[test]
fn llm_defaults_when_missing() {
    let defaults = LlmConfig::default();
    assert_eq!(defaults.base_url, "https://api.openai.com/v1");
    assert_eq!(defaults.base_url, DEFAULT_LLM_BASE_URL);
    assert_eq!(defaults.model, "gpt-4o-mini");
    assert_eq!(defaults.model, DEFAULT_LLM_MODEL);
    assert!(defaults.api_key.is_empty());
    assert!(!defaults.is_configured());

    let dir = TempDir::new("defaults");
    let missing = dir.path().join("settings.json");
    assert_eq!(load_llm_config_from(&missing), LlmConfig::default());

    // 旧 settings.json（无 llm）加载正常且保留主题
    std::fs::write(&missing, r#"{"theme":"dark"}"#).unwrap();
    assert_eq!(load_llm_config_from(&missing), LlmConfig::default());
    assert_eq!(load_from(&missing).theme, ThemeMode::Dark);

    // 只有部分 llm 字段时其余使用默认值
    let partial = dir.path().join("partial.json");
    std::fs::write(&partial, r#"{"llm":{"model":"deepseek-chat"}}"#).unwrap();
    let loaded = load_llm_config_from(&partial);
    assert_eq!(loaded.model, "deepseek-chat");
    assert_eq!(loaded.base_url, "https://api.openai.com/v1");
    assert!(loaded.api_key.is_empty());

    // 空文件/损坏文件回退到默认值
    let corrupt = dir.path().join("corrupt.json");
    std::fs::write(&corrupt, "{").unwrap();
    assert_eq!(load_llm_config_from(&corrupt), LlmConfig::default());
}

#[test]
fn llm_settings_roundtrip() {
    let dir = TempDir::new("roundtrip");
    let path = dir.path().join("nested").join("settings.json");

    save_to(&path, &Settings { theme: ThemeMode::Dark }).unwrap();
    let custom = LlmConfig {
        base_url: "http://127.0.0.1:9999/v1".to_string(),
        model: "local-model".to_string(),
        api_key: "sk-test-roundtrip".to_string(),
    };
    save_llm_config_to(&path, &custom).unwrap();
    assert_eq!(load_llm_config_from(&path), custom);
    assert_eq!(load_from(&path).theme, ThemeMode::Dark);

    // 保存主题不会丢失 llm 配置
    save_to(&path, &Settings { theme: ThemeMode::Light }).unwrap();
    assert_eq!(load_llm_config_from(&path), custom);
    assert_eq!(load_from(&path).theme, ThemeMode::Light);

    let raw: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(raw["theme"], "light");
    assert_eq!(raw["llm"]["base_url"], "http://127.0.0.1:9999/v1");
    assert_eq!(raw["llm"]["model"], "local-model");
    assert_eq!(raw["llm"]["api_key"], "sk-test-roundtrip");

    // 默认值也能往返
    save_llm_config_to(&path, &LlmConfig::default()).unwrap();
    assert_eq!(load_llm_config_from(&path), LlmConfig::default());
    assert_eq!(load_from(&path).theme, ThemeMode::Light);
}

#[test]
fn llm_env_overrides_settings() {
    let base = LlmConfig {
        base_url: "https://file.example/v1".to_string(),
        model: "file-model".to_string(),
        api_key: "file-key".to_string(),
    };
    let resolved = resolve_llm_config(
        &base,
        env_from([
            ("RUSTPS_LLM_API_KEY", "env-key"),
            ("RUSTPS_LLM_BASE_URL", "https://env.example/v1"),
            ("RUSTPS_LLM_MODEL", "env-model"),
        ]),
    );
    assert_eq!(resolved.base_url, "https://env.example/v1");
    assert_eq!(resolved.model, "env-model");
    assert_eq!(resolved.api_key, "env-key");

    // 空环境变量不覆盖配置文件值
    let unchanged = resolve_llm_config(
        &base,
        env_from([
            ("RUSTPS_LLM_API_KEY", ""),
            ("RUSTPS_LLM_BASE_URL", ""),
            ("RUSTPS_LLM_MODEL", ""),
        ]),
    );
    assert_eq!(unchanged, base);

    // 只覆盖其中一个变量
    let partial = resolve_llm_config(&base, env_from([("RUSTPS_LLM_MODEL", "only-env-model")]));
    assert_eq!(partial.base_url, "https://file.example/v1");
    assert_eq!(partial.model, "only-env-model");
    assert_eq!(partial.api_key, "file-key");

    // effective_llm_config 从 settings.json 读取并应用环境变量覆盖
    let dir = TempDir::new("effective");
    let settings_file = dir.path().join("rustps").join("settings.json");
    save_llm_config_to(&settings_file, &base).unwrap();
    let home = dir.path().to_string_lossy().to_string();
    let env = env_from([("XDG_CONFIG_HOME", &home), ("RUSTPS_LLM_MODEL", "env-model-2")]);
    let effective = effective_llm_config(env);
    assert_eq!(effective.base_url, "https://file.example/v1");
    assert_eq!(effective.model, "env-model-2");
    assert_eq!(effective.api_key, "file-key");
}

struct CountingModel {
    calls: Arc<AtomicUsize>,
}

impl ChatModel for CountingModel {
    fn complete(
        &self,
        _config: &LlmConfig,
        _messages: &[ChatMessage],
        _tools: &[Value],
    ) -> Result<ChatResponse, String> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(ChatResponse::text("不应被调用"))
    }
}

struct NoopExecutor;

impl ToolExecutor for NoopExecutor {
    fn execute(&self, _name: &str, _arguments: &Value) -> Result<Value, String> {
        Ok(json!({ "ok": true }))
    }
}

#[test]
fn llm_missing_api_key_fails_before_network() {
    // 用非阻塞本地监听端口证明没有发起任何连接
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let base_url = format!("http://{}/v1", listener.local_addr().unwrap());

    let config = LlmConfig {
        base_url,
        model: DEFAULT_LLM_MODEL.to_string(),
        api_key: String::new(),
    };
    let calls = Arc::new(AtomicUsize::new(0));
    let model = CountingModel {
        calls: Arc::clone(&calls),
    };
    let mut controller = ChatController::new(config, Box::new(model), Box::new(NoopExecutor));

    let error = controller
        .send("把照片调亮一点")
        .expect_err("缺少 API Key 应返回错误");
    assert!(error.contains("API Key"), "{error}");
    assert_eq!(calls.load(Ordering::SeqCst), 0, "不应调用模型客户端");
    assert!(
        listener.accept().is_err(),
        "不应发起任何网络连接"
    );
    assert_eq!(controller.history().len(), 1, "失败不应追加对话消息");

    // 空白 API Key 同样视为未配置
    let blank = LlmConfig {
        base_url: "http://127.0.0.1:1/v1".to_string(),
        model: "fake".to_string(),
        api_key: "   ".to_string(),
    };
    let mut blank_controller =
        ChatController::new(blank, Box::new(CountingModel { calls: Arc::clone(&calls) }), Box::new(NoopExecutor));
    let error = blank_controller.send("你好").expect_err("空白 API Key 应返回错误");
    assert!(error.contains("API Key"), "{error}");
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}
