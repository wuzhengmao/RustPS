use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use rustps::llm::{
    ChatController, ChatMessage, ChatModel, ChatResponse, MAX_MODEL_REQUESTS, ToolCall,
    ToolExecutor,
};
use rustps::settings::{
    DEFAULT_MAX_MODEL_REQUESTS, LlmConfig, MAX_MAX_MODEL_REQUESTS, MIN_MAX_MODEL_REQUESTS,
    clamp_max_model_requests, load_max_model_requests_from, save_max_model_requests_to,
};
use serde_json::{Value, json};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-max-requests-{}-{tag}-{id}",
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
fn max_requests_default_when_key_absent() {
    let dir = TempDir::new("absent");
    let missing = dir.path().join("missing.json");
    assert_eq!(load_max_model_requests_from(&missing), 8);
    assert_eq!(DEFAULT_MAX_MODEL_REQUESTS, 8);

    let path = dir.path().join("settings.json");
    std::fs::write(&path, r#"{"theme":"dark"}"#).unwrap();
    assert_eq!(load_max_model_requests_from(&path), 8);

    // 非整数、越界与错误类型都回落到默认 8。
    for contents in [
        r#"{"max_model_requests":"abc"}"#,
        r#"{"max_model_requests":"12"}"#,
        r#"{"max_model_requests":8.5}"#,
        r#"{"max_model_requests":0}"#,
        r#"{"max_model_requests":1000}"#,
        r#"{"max_model_requests":-4}"#,
        r#"{"max_model_requests":null}"#,
        "[]",
        "not json",
    ] {
        std::fs::write(&path, contents).unwrap();
        assert_eq!(
            load_max_model_requests_from(&path),
            8,
            "contents: {contents}"
        );
    }

    // 范围内的整数正常读取。
    std::fs::write(&path, r#"{"max_model_requests":12}"#).unwrap();
    assert_eq!(load_max_model_requests_from(&path), 12);
    std::fs::write(&path, r#"{"max_model_requests":1}"#).unwrap();
    assert_eq!(load_max_model_requests_from(&path), 1);
    std::fs::write(&path, r#"{"max_model_requests":100}"#).unwrap();
    assert_eq!(load_max_model_requests_from(&path), 100);
}

#[test]
fn max_requests_roundtrip_through_settings_file() {
    let dir = TempDir::new("roundtrip");
    let path = dir.path().join("nested").join("settings.json");
    assert!(!path.parent().unwrap().exists());

    save_max_model_requests_to(&path, 20).expect("save creates parent dirs");
    assert_eq!(load_max_model_requests_from(&path), 20);

    save_max_model_requests_to(&path, 1).unwrap();
    assert_eq!(load_max_model_requests_from(&path), 1);

    save_max_model_requests_to(&path, 100).unwrap();
    assert_eq!(load_max_model_requests_from(&path), 100);

    save_max_model_requests_to(&path, 8).unwrap();
    let value: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(value["max_model_requests"], 8);
}

#[test]
fn max_requests_clamped_to_bounds() {
    assert_eq!(MIN_MAX_MODEL_REQUESTS, 1);
    assert_eq!(MAX_MAX_MODEL_REQUESTS, 100);
    assert_eq!(clamp_max_model_requests(0), 1);
    assert_eq!(clamp_max_model_requests(1), 1);
    assert_eq!(clamp_max_model_requests(8), 8);
    assert_eq!(clamp_max_model_requests(100), 100);
    assert_eq!(clamp_max_model_requests(101), 100);
    assert_eq!(clamp_max_model_requests(usize::MAX), 100);

    // 保存越界值会写回钳制后的值。
    let dir = TempDir::new("clamped");
    let path = dir.path().join("settings.json");
    save_max_model_requests_to(&path, 0).unwrap();
    assert_eq!(load_max_model_requests_from(&path), 1);
    save_max_model_requests_to(&path, 1000).unwrap();
    assert_eq!(load_max_model_requests_from(&path), 100);
}

#[test]
fn max_requests_save_preserves_other_keys() {
    let dir = TempDir::new("preserve");
    let path = dir.path().join("settings.json");
    std::fs::write(
        &path,
        r#"{
  "theme": "dark",
  "llm": { "base_url": "http://127.0.0.1:1/v1", "model": "m", "api_key": "k" },
  "custom": { "note": "保留我" }
}"#,
    )
    .unwrap();

    save_max_model_requests_to(&path, 15).unwrap();
    let value: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(value["max_model_requests"], 15);
    assert_eq!(value["theme"], "dark");
    assert_eq!(value["llm"]["model"], "m");
    assert_eq!(value["custom"]["note"], "保留我");
}

fn test_config() -> LlmConfig {
    LlmConfig {
        base_url: "http://127.0.0.1:1/v1".to_string(),
        model: "fake-model".to_string(),
        api_key: "test-key".to_string(),
    }
}

fn tool_call(id: &str, name: &str, arguments: &str) -> ToolCall {
    ToolCall {
        id: id.to_string(),
        name: name.to_string(),
        arguments: arguments.to_string(),
    }
}

#[derive(Clone)]
struct LoopModel {
    requests: Arc<Mutex<Vec<Vec<ChatMessage>>>>,
}

impl ChatModel for LoopModel {
    fn complete(
        &self,
        _config: &LlmConfig,
        messages: &[ChatMessage],
        _tools: &[Value],
    ) -> Result<ChatResponse, String> {
        let index = {
            let mut requests = self.requests.lock().unwrap();
            requests.push(messages.to_vec());
            requests.len()
        };
        Ok(ChatResponse::with_tool_calls(vec![tool_call(
            &format!("call_{index}"),
            "adjust_exposure",
            "{\"ev\":0.1}",
        )]))
    }
}

#[derive(Clone)]
struct CountingTool {
    calls: Arc<Mutex<usize>>,
}

impl ToolExecutor for CountingTool {
    fn execute(&self, _name: &str, _arguments: &Value) -> Result<Value, String> {
        *self.calls.lock().unwrap() += 1;
        Ok(json!({ "ok": true }))
    }
}

#[test]
fn controller_stops_at_custom_request_limit() {
    // 默认上限仍是常量 8。
    assert_eq!(MAX_MODEL_REQUESTS, 8);
    let requests = Arc::new(Mutex::new(Vec::new()));
    let calls = Arc::new(Mutex::new(0));
    let mut controller = ChatController::new(
        test_config(),
        Box::new(LoopModel {
            requests: Arc::clone(&requests),
        }),
        Box::new(CountingTool {
            calls: Arc::clone(&calls),
        }),
    );
    assert_eq!(controller.get_max_requests(), MAX_MODEL_REQUESTS);

    controller.set_max_requests(3);
    assert_eq!(controller.get_max_requests(), 3);

    let reply = controller.send("一直调整").expect("达到上限不是错误");
    assert!(reply.contains("达到工具调用上限"), "{reply}");
    assert!(reply.contains("最多 3 次"), "提示应包含实际次数: {reply}");
    assert_eq!(requests.lock().unwrap().len(), 3);
    assert_eq!(*calls.lock().unwrap(), 3);

    // set_max_requests 走钳制：0 按下限 1，超界按上限 100。
    controller.set_max_requests(0);
    assert_eq!(controller.get_max_requests(), MIN_MAX_MODEL_REQUESTS);
    controller.set_max_requests(999);
    assert_eq!(controller.get_max_requests(), MAX_MAX_MODEL_REQUESTS);

    // 上限设为 1 时只发起一次模型请求。
    requests.lock().unwrap().clear();
    *calls.lock().unwrap() = 0;
    controller.set_max_requests(1);
    let reply = controller.send("只请求一次").expect("达到上限不是错误");
    assert!(reply.contains("达到工具调用上限"), "{reply}");
    assert_eq!(requests.lock().unwrap().len(), 1);
    assert_eq!(*calls.lock().unwrap(), 1);
}
