use std::sync::{Arc, Mutex};

use rustps::llm::context::{COMPACT_SYSTEM_PROMPT, SUMMARY_PREFIX};
use rustps::llm::{
    CANCELED_MESSAGE, ChatController, ChatMessage, ChatModel, ChatResponse, SYSTEM_PROMPT,
    ToolExecutor,
};
use rustps::settings::LlmConfig;
use serde_json::{Value, json};

fn test_config() -> LlmConfig {
    LlmConfig {
        base_url: "http://127.0.0.1:1/v1".to_string(),
        model: "fake-model".to_string(),
        api_key: "test-key".to_string(),
    }
}

#[derive(Clone)]
struct RecordedRequest {
    messages: Vec<ChatMessage>,
    tools: Vec<Value>,
}

#[derive(Clone)]
struct FakeModel {
    summary: Arc<Mutex<Result<String, String>>>,
    final_text: Arc<Mutex<String>>,
    requests: Arc<Mutex<Vec<RecordedRequest>>>,
}

impl FakeModel {
    fn new(summary: Result<&str, &str>, final_text: &str) -> Self {
        Self {
            summary: Arc::new(Mutex::new(
                summary.map(str::to_string).map_err(str::to_string),
            )),
            final_text: Arc::new(Mutex::new(final_text.to_string())),
            requests: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn requests(&self) -> Vec<RecordedRequest> {
        self.requests.lock().unwrap().clone()
    }
}

fn is_summary_request(messages: &[ChatMessage]) -> bool {
    matches!(
        messages.first(),
        Some(ChatMessage::System { content }) if content == COMPACT_SYSTEM_PROMPT
    )
}

impl ChatModel for FakeModel {
    fn complete(
        &self,
        _config: &LlmConfig,
        messages: &[ChatMessage],
        tools: &[Value],
    ) -> Result<ChatResponse, String> {
        self.requests.lock().unwrap().push(RecordedRequest {
            messages: messages.to_vec(),
            tools: tools.to_vec(),
        });
        if is_summary_request(messages) {
            match self.summary.lock().unwrap().clone() {
                Ok(text) => Ok(ChatResponse::text(text)),
                Err(error) => Err(error),
            }
        } else {
            Ok(ChatResponse::text(
                self.final_text.lock().unwrap().clone(),
            ))
        }
    }
}

struct NoopTool;

impl ToolExecutor for NoopTool {
    fn execute(&self, _name: &str, _arguments: &Value) -> Result<Value, String> {
        Ok(json!({ "ok": true }))
    }
}

fn long_history() -> Vec<ChatMessage> {
    vec![
        ChatMessage::user(format!("旧问题一 {}", "旧".repeat(15_000))),
        ChatMessage::assistant_text(format!("旧回答一 {}", "答".repeat(15_000))),
        ChatMessage::user(format!("旧问题二 {}", "旧".repeat(15_000))),
        ChatMessage::assistant_text(format!("旧回答二 {}", "答".repeat(15_000))),
        ChatMessage::user("最近的问题"),
    ]
}

fn user_text(message: &ChatMessage) -> Option<&str> {
    match message {
        ChatMessage::User { content } | ChatMessage::UserWithImage { content, .. } => {
            Some(content)
        }
        _ => None,
    }
}

fn message_text(message: &ChatMessage) -> Option<&str> {
    match message {
        ChatMessage::System { content }
        | ChatMessage::User { content }
        | ChatMessage::UserWithImage { content, .. }
        | ChatMessage::Tool { content, .. } => Some(content),
        ChatMessage::Assistant { content, .. } => content.as_deref(),
    }
}

fn contains_old_text(messages: &[ChatMessage]) -> bool {
    messages.iter().any(|message| {
        message_text(message)
            .is_some_and(|text| text.contains("旧问题") || text.contains("旧回答"))
    })
}

#[test]
fn controller_compacts_history_before_model_request() {
    let model = FakeModel::new(Ok("摘要：用户调过曝光"), "最终回答");
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(NoopTool),
    );
    controller.set_history(long_history());

    let reply = controller.send("新问题").expect("send 应成功");
    assert_eq!(reply, "最终回答");

    let requests = model.requests();
    assert_eq!(requests.len(), 2);
    assert!(is_summary_request(&requests[0].messages));
    assert!(!is_summary_request(&requests[1].messages));

    let formal = &requests[1].messages;
    assert_eq!(formal[0], ChatMessage::system(SYSTEM_PROMPT));
    match &formal[1] {
        ChatMessage::System { content } => {
            assert!(content.starts_with(SUMMARY_PREFIX));
            assert!(content.contains("摘要：用户调过曝光"));
        }
        other => panic!("压缩后 messages[1] 应为摘要 System，实际为 {other:?}"),
    }
    assert!(formal
        .iter()
        .any(|message| user_text(message) == Some("新问题")));
    assert!(!contains_old_text(&formal), "旧消息原文不应出现在正式请求中");
}

#[test]
fn controller_skips_compaction_under_budget() {
    let model = FakeModel::new(Ok("不应使用"), "完成");
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(NoopTool),
    );
    controller.set_history(vec![
        ChatMessage::user("你好"),
        ChatMessage::assistant_text("嗨"),
    ]);

    assert_eq!(controller.compact_context(), Ok(false));

    let reply = controller.send("短问题").expect("send 应成功");
    assert_eq!(reply, "完成");

    let requests = model.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].messages[0], ChatMessage::system(SYSTEM_PROMPT));
    assert!(!requests[0].messages.iter().any(|message| matches!(
        message,
        ChatMessage::System { content } if content.starts_with(SUMMARY_PREFIX)
    )));
}

#[test]
fn controller_compaction_model_error_falls_back_to_trim() {
    let error_model = FakeModel::new(Err("boom"), "不应返回");
    let mut controller = ChatController::new(
        test_config(),
        Box::new(error_model),
        Box::new(NoopTool),
    );
    controller.set_history(long_history());
    let before = controller.history().to_vec();

    assert_eq!(controller.compact_context(), Err("boom".to_string()));
    assert_eq!(controller.history(), before.as_slice(), "摘要失败不改历史");
    let removed = controller.trim_context();
    assert!(removed > 0);
    assert!(controller.history().len() < before.len());

    let send_model = FakeModel::new(Err("boom"), "done");
    let mut sender = ChatController::new(
        test_config(),
        Box::new(send_model.clone()),
        Box::new(NoopTool),
    );
    sender.set_history(long_history());
    let before_len = sender.history().len();
    assert_eq!(sender.send("新问题"), Ok("done".to_string()));
    let requests = send_model.requests();
    assert_eq!(requests.len(), 2, "摘要失败请求 + 正式请求");
    assert!(is_summary_request(&requests[0].messages));
    assert!(!is_summary_request(&requests[1].messages));
    assert!(sender.history().len() < before_len);
    assert!(sender.history().iter().all(|message| !matches!(
        message,
        ChatMessage::System { content } if content.starts_with(SUMMARY_PREFIX)
    )));
}

#[test]
fn controller_compaction_empty_summary_falls_back_to_trim() {
    let model = FakeModel::new(Ok("   "), "仍然成功");
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(NoopTool),
    );
    controller.set_history(long_history());
    let before = controller.history().to_vec();
    let before_len = before.len();

    assert_eq!(controller.compact_context(), Ok(false));
    assert_eq!(controller.history().len(), before_len);
    assert_eq!(controller.history(), before.as_slice());

    let reply = controller.send("新问题").expect("send 应成功");
    assert_eq!(reply, "仍然成功");

    let requests = model.requests();
    assert!(requests.len() >= 2);
    let formal = requests.last().unwrap();
    assert!(!is_summary_request(&formal.messages));
    assert_eq!(formal.messages[0], ChatMessage::system(SYSTEM_PROMPT));
    assert!(!formal.messages.iter().any(|message| matches!(
        message,
        ChatMessage::System { content } if content.starts_with(SUMMARY_PREFIX)
    )));
    assert!(formal.messages.iter().all(|message| matches!(
        message,
        ChatMessage::System { .. } | ChatMessage::User { .. }
    )));
    assert!(formal
        .messages
        .iter()
        .any(|message| user_text(message) == Some("新问题")));
}

#[test]
fn controller_compaction_keeps_recent_messages() {
    let model = FakeModel::new(Ok("摘要文本"), "好");
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(NoopTool),
    );
    controller.set_history(long_history());

    controller.send("新问题").expect("send 应成功");

    let requests = model.requests();
    assert_eq!(requests.len(), 2);
    let formal = &requests[1].messages;
    assert!(formal
        .iter()
        .any(|message| user_text(message) == Some("最近的问题")));
    assert!(formal.iter().any(|message| matches!(
        message,
        ChatMessage::System { content }
            if content.starts_with(SUMMARY_PREFIX) && content.contains("摘要文本")
    )));
    assert!(!contains_old_text(formal));
    assert!(formal.len() < 6);
}

#[test]
fn controller_compaction_cancelled_before_summarize_rolls_back() {
    let model = FakeModel::new(Ok("摘要文本"), "不应返回");
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(NoopTool),
    );
    controller.set_history(long_history());
    let before = controller.history().to_vec();

    let result = controller.send_stream_with_image("查询", None, &mut |_| {}, &|| true);
    assert_eq!(result, Err(CANCELED_MESSAGE.to_string()));
    assert_eq!(controller.history(), before.as_slice());
    assert!(model.requests().is_empty());
}

#[test]
fn controller_compaction_requests_no_tools() {
    let model = FakeModel::new(Ok("摘要文本"), "完成");
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(NoopTool),
    );
    controller.set_history(long_history());

    controller.send("新问题").expect("send 应成功");

    let requests = model.requests();
    assert_eq!(requests.len(), 2);
    assert!(is_summary_request(&requests[0].messages));
    assert_eq!(requests[0].tools.len(), 0);
    assert!(!is_summary_request(&requests[1].messages));
    assert_eq!(requests[1].tools.len(), rustps::mcp::TOOL_NAMES.len());
}
