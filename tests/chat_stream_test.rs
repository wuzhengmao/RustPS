use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use rustps::llm::{
    CANCELED_MESSAGE, ChatController, ChatMessage, ChatModel, ChatResponse, ToolCall,
    ToolExecutor,
};
use rustps::settings::LlmConfig;
use rustps::ui::chat::ChatState;
use serde_json::{Value, json};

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
struct FakeStreamModel {
    replies: Arc<Mutex<VecDeque<(Vec<String>, Result<ChatResponse, String>)>>>,
    calls: Arc<AtomicUsize>,
}

impl FakeStreamModel {
    fn new(replies: Vec<(Vec<String>, Result<ChatResponse, String>)>) -> Self {
        Self {
            replies: Arc::new(Mutex::new(replies.into())),
            calls: Arc::new(AtomicUsize::new(0)),
        }
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl ChatModel for FakeStreamModel {
    fn complete(
        &self,
        _config: &LlmConfig,
        _messages: &[ChatMessage],
        _tools: &[Value],
    ) -> Result<ChatResponse, String> {
        Err("流式假模型不应调用 complete".to_string())
    }

    fn complete_stream(
        &self,
        _config: &LlmConfig,
        _messages: &[ChatMessage],
        _tools: &[Value],
        on_delta: &mut dyn FnMut(&str),
        _should_cancel: &dyn Fn() -> bool,
    ) -> Result<ChatResponse, String> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let (deltas, response) = match self.replies.lock().unwrap().pop_front() {
            Some(reply) => reply,
            None => return Err("假模型没有更多预设响应".to_string()),
        };
        for delta in deltas {
            on_delta(&delta);
        }
        response
    }
}

#[derive(Clone)]
struct CompleteOnlyModel {
    calls: Arc<AtomicUsize>,
}

impl CompleteOnlyModel {
    fn new() -> Self {
        Self {
            calls: Arc::new(AtomicUsize::new(0)),
        }
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl ChatModel for CompleteOnlyModel {
    fn complete(
        &self,
        _config: &LlmConfig,
        _messages: &[ChatMessage],
        _tools: &[Value],
    ) -> Result<ChatResponse, String> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(ChatResponse::text("非流式回复"))
    }
}

struct CancelDuringStreamModel {
    calls: Arc<AtomicUsize>,
    cancel: Arc<AtomicBool>,
}

impl ChatModel for CancelDuringStreamModel {
    fn complete(
        &self,
        _config: &LlmConfig,
        _messages: &[ChatMessage],
        _tools: &[Value],
    ) -> Result<ChatResponse, String> {
        Err("不应调用 complete".to_string())
    }

    fn complete_stream(
        &self,
        _config: &LlmConfig,
        _messages: &[ChatMessage],
        _tools: &[Value],
        on_delta: &mut dyn FnMut(&str),
        _should_cancel: &dyn Fn() -> bool,
    ) -> Result<ChatResponse, String> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        on_delta("半截回复");
        self.cancel.store(true, Ordering::SeqCst);
        Ok(ChatResponse::with_tool_calls(vec![tool_call(
            "call_1",
            "adjust_exposure",
            "{\"ev\":1.0}",
        )]))
    }
}

#[derive(Clone)]
struct FakeTool {
    calls: Arc<Mutex<Vec<(String, Value)>>>,
    result: Value,
}

impl FakeTool {
    fn ok(result: Value) -> Self {
        Self {
            calls: Arc::new(Mutex::new(Vec::new())),
            result,
        }
    }

    fn calls(&self) -> Vec<(String, Value)> {
        self.calls.lock().unwrap().clone()
    }
}

impl ToolExecutor for FakeTool {
    fn execute(&self, name: &str, arguments: &Value) -> Result<Value, String> {
        self.calls
            .lock()
            .unwrap()
            .push((name.to_string(), arguments.clone()));
        Ok(self.result.clone())
    }
}

#[test]
fn chat_state_streaming_delta_accumulates_and_clears() {
    let mut state = ChatState::default();
    assert!(state.streaming.is_empty());
    state.begin_streaming();
    state.append_streaming("你好");
    state.append_streaming("，世界");
    assert_eq!(state.streaming, "你好，世界");
    assert_eq!(state.take_streaming(), "你好，世界");
    assert!(state.streaming.is_empty());
    assert_eq!(state.take_streaming(), "");
}

#[test]
fn chat_state_begin_streaming_resets_previous_text() {
    let mut state = ChatState::default();
    state.append_streaming("上一轮残留");
    state.begin_streaming();
    assert!(state.streaming.is_empty());
    state.append_streaming("新回复");
    assert_eq!(state.streaming, "新回复");
}

#[test]
fn controller_send_stream_emits_deltas_and_returns_text() {
    let model = FakeStreamModel::new(vec![(
        vec!["你好".to_string(), "，世界".to_string()],
        Ok(ChatResponse::text("你好，世界")),
    )]);
    let tool = FakeTool::ok(json!({ "ok": true }));
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(tool),
    );
    let mut deltas = Vec::new();
    let reply = controller
        .send_stream("打个招呼", &mut |delta| deltas.push(delta.to_string()), &|| false)
        .expect("流式对话应成功");
    assert_eq!(reply, "你好，世界");
    assert_eq!(deltas, vec!["你好".to_string(), "，世界".to_string()]);
    assert!(matches!(
        controller.history().last(),
        Some(ChatMessage::Assistant { content: Some(text), tool_calls })
            if text == "你好，世界" && tool_calls.is_empty()
    ));
}

#[test]
fn controller_send_stream_runs_tools_after_streamed_reply() {
    let model = FakeStreamModel::new(vec![
        (
            vec!["正在调整".to_string()],
            Ok(ChatResponse::with_tool_calls(vec![tool_call(
                "call_1",
                "adjust_exposure",
                "{\"ev\": 1.0}",
            )])),
        ),
        (
            vec!["已".to_string(), "调亮".to_string()],
            Ok(ChatResponse::text("已调亮")),
        ),
    ]);
    let tool = FakeTool::ok(json!({ "ok": true }));
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(tool.clone()),
    );
    let mut deltas = Vec::new();
    let reply = controller
        .send_stream("把照片调亮", &mut |delta| deltas.push(delta.to_string()), &|| false)
        .expect("工具调用后应返回最终文本");
    assert_eq!(reply, "已调亮");

    let calls = tool.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0, "adjust_exposure");
    assert_eq!(calls[0].1, json!({ "ev": 1.0 }));

    let steps = controller.steps();
    assert_eq!(steps.len(), 1);
    assert!(steps[0].ok);
    assert_eq!(steps[0].tool, "adjust_exposure");
    assert_eq!(
        deltas,
        vec!["正在调整".to_string(), "已".to_string(), "调亮".to_string()]
    );
}

#[test]
fn controller_default_complete_stream_falls_back_to_complete() {
    let model = CompleteOnlyModel::new();
    let tool = FakeTool::ok(json!({ "ok": true }));
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(tool),
    );
    let mut deltas = Vec::new();
    let reply = controller
        .send_stream("调亮", &mut |delta| deltas.push(delta.to_string()), &|| false)
        .expect("默认流式实现应回退到 complete");
    assert_eq!(reply, "非流式回复");
    assert!(deltas.is_empty());
    assert_eq!(model.calls(), 1);
}

#[test]
fn controller_send_stream_cancelled_before_request_returns_error() {
    let model = FakeStreamModel::new(vec![(
        vec!["不应".to_string()],
        Ok(ChatResponse::text("不应到达")),
    )]);
    let tool = FakeTool::ok(json!({ "ok": true }));
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(tool),
    );
    let mut deltas = Vec::new();
    let result = controller.send_stream(
        "把照片调亮",
        &mut |delta| deltas.push(delta.to_string()),
        &|| true,
    );
    assert_eq!(result, Err(CANCELED_MESSAGE.to_string()));
    assert_eq!(model.calls(), 0);
    assert_eq!(controller.history().len(), 1);
    assert!(matches!(controller.history()[0], ChatMessage::System { .. }));
    assert!(controller.steps().is_empty());
    assert!(deltas.is_empty());
}

#[test]
fn controller_send_stream_cancelled_mid_turn_skips_tools() {
    let cancel = Arc::new(AtomicBool::new(false));
    let calls = Arc::new(AtomicUsize::new(0));
    let model = CancelDuringStreamModel {
        calls: Arc::clone(&calls),
        cancel: Arc::clone(&cancel),
    };
    let tool = FakeTool::ok(json!({ "ok": true }));
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model),
        Box::new(tool.clone()),
    );
    let mut deltas = Vec::new();
    let result = controller.send_stream(
        "把照片调亮",
        &mut |delta| deltas.push(delta.to_string()),
        &|| cancel.load(Ordering::SeqCst),
    );
    assert_eq!(result, Err(CANCELED_MESSAGE.to_string()));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(deltas, vec!["半截回复".to_string()]);
    assert!(tool.calls().is_empty());
    assert_eq!(controller.history().len(), 1);
    assert!(matches!(controller.history()[0], ChatMessage::System { .. }));
    assert!(controller.steps().is_empty());
}
