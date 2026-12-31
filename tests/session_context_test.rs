use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use rustps::chat_sessions::{
    ChatSession, ChatSessions, SessionMessage, SessionRole, SessionStep,
    chat_messages_from_session, llm_history_from_session, load_chat_sessions_from,
    save_chat_sessions_to, session_messages_from_chat,
};
use rustps::llm::context::{MAX_HISTORY_CHARS, estimate_message_chars};
use rustps::llm::{
    CANCELED_MESSAGE, COMPACT_SYSTEM_PROMPT, SUMMARY_PREFIX, ChatController, ChatMessage,
    ChatModel, ChatResponse, ExecutedStep, SYSTEM_PROMPT, ToolCall, ToolExecutor,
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

#[derive(Clone)]
struct ScriptedModel {
    replies: Arc<Mutex<VecDeque<Result<ChatResponse, String>>>>,
    requests: Arc<Mutex<Vec<Vec<ChatMessage>>>>,
    cancel: Arc<AtomicBool>,
    cancel_on_call: Option<usize>,
}

impl ScriptedModel {
    fn new(replies: Vec<Result<ChatResponse, String>>) -> Self {
        Self {
            replies: Arc::new(Mutex::new(replies.into())),
            requests: Arc::new(Mutex::new(Vec::new())),
            cancel: Arc::new(AtomicBool::new(false)),
            cancel_on_call: None,
        }
    }

    fn cancel_on_call(mut self, call: usize) -> Self {
        self.cancel_on_call = Some(call);
        self
    }

    fn requests(&self) -> Vec<Vec<ChatMessage>> {
        self.requests.lock().unwrap().clone()
    }
}

impl ChatModel for ScriptedModel {
    fn complete(
        &self,
        _config: &LlmConfig,
        messages: &[ChatMessage],
        _tools: &[Value],
    ) -> Result<ChatResponse, String> {
        let call = {
            let mut requests = self.requests.lock().unwrap();
            requests.push(messages.to_vec());
            requests.len()
        };
        let reply = self
            .replies
            .lock()
            .unwrap()
            .pop_front()
            .ok_or_else(|| "假模型没有更多预设响应".to_string())?;
        if self.cancel_on_call == Some(call) {
            self.cancel.store(true, Ordering::SeqCst);
        }
        reply
    }
}

struct FixedTool {
    result: Value,
}

impl ToolExecutor for FixedTool {
    fn execute(&self, _name: &str, _arguments: &Value) -> Result<Value, String> {
        Ok(self.result.clone())
    }
}

fn rotate_tool_call() -> ToolCall {
    ToolCall {
        id: "call_1".to_string(),
        name: "rotate".to_string(),
        arguments: "{\"degrees\":90}".to_string(),
    }
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-session-context-{}-{tag}-{id}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn controller_set_history_replaces_messages_and_keeps_system_prompt() {
    let model = ScriptedModel::new(vec![
        Ok(ChatResponse::with_tool_calls(vec![rotate_tool_call()])),
        Ok(ChatResponse::text("已旋转")),
    ]);
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model),
        Box::new(FixedTool {
            result: json!({ "ok": true }),
        }),
    );
    assert_eq!(controller.send("旧消息").unwrap(), "已旋转");
    assert_eq!(controller.steps().len(), 1);

    controller.set_history(vec![
        ChatMessage::system("旧系统提示"),
        ChatMessage::user("你好"),
        ChatMessage::assistant_text("你好！"),
        ChatMessage::user("再来"),
    ]);
    let history = controller.history();
    assert_eq!(history.len(), 4);
    assert!(
        matches!(&history[0], ChatMessage::System { content } if content.as_str() == SYSTEM_PROMPT),
        "历史应以内置系统提示开头"
    );
    assert_eq!(history[1], ChatMessage::user("你好"));
    assert_eq!(history[2], ChatMessage::assistant_text("你好！"));
    assert_eq!(history[3], ChatMessage::user("再来"));
    assert!(
        history
            .iter()
            .skip(1)
            .all(|message| !matches!(message, ChatMessage::System { .. })),
        "传入的系统消息应被过滤"
    );
    assert!(controller.steps().is_empty(), "替换历史应清空步骤");
}

#[test]
fn controller_clear_history_keeps_system_prompt() {
    let model = ScriptedModel::new(vec![
        Ok(ChatResponse::with_tool_calls(vec![rotate_tool_call()])),
        Ok(ChatResponse::text("已旋转")),
    ]);
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model),
        Box::new(FixedTool {
            result: json!({ "ok": true }),
        }),
    );
    assert_eq!(controller.send("第一轮").unwrap(), "已旋转");
    assert!(controller.history().len() > 1);
    assert_eq!(controller.steps().len(), 1);

    controller.clear_history();
    let history = controller.history();
    assert_eq!(history.len(), 1);
    assert!(
        matches!(&history[0], ChatMessage::System { content } if content.as_str() == SYSTEM_PROMPT)
    );
    assert!(controller.steps().is_empty());

    controller.clear_history();
    assert_eq!(controller.history().len(), 1);
    assert!(controller.steps().is_empty());
}

#[test]
fn controller_send_stream_cancel_rolls_back_user_message() {
    let model = ScriptedModel::new(vec![
        Ok(ChatResponse::with_tool_calls(vec![rotate_tool_call()])),
        Ok(ChatResponse::text("半截回复")),
    ])
    .cancel_on_call(2);
    let cancel = Arc::clone(&model.cancel);
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(FixedTool {
            result: json!({ "ok": true }),
        }),
    );
    controller.set_history(vec![
        ChatMessage::user("旧问题"),
        ChatMessage::assistant_text("旧回答"),
    ]);
    let before = controller.history().to_vec();
    assert_eq!(before.len(), 3);

    let mut deltas = Vec::new();
    let result = controller.send_stream(
        "新问题",
        &mut |delta| deltas.push(delta.to_string()),
        &|| cancel.load(Ordering::SeqCst),
    );
    assert_eq!(result, Err(CANCELED_MESSAGE.to_string()));
    assert_eq!(controller.history(), before.as_slice());
    assert_eq!(controller.history().len(), 3);
    assert!(
        controller
            .history()
            .iter()
            .all(|message| !matches!(message, ChatMessage::User { content } if content == "新问题")),
        "本轮用户消息应被回滚"
    );
    assert!(matches!(
        controller.history().last(),
        Some(ChatMessage::Assistant { content: Some(text), tool_calls })
            if text == "旧回答" && tool_calls.is_empty()
    ));
    assert!(controller.steps().is_empty(), "回滚应清空步骤");
    assert!(deltas.is_empty());
    assert_eq!(model.requests().len(), 2, "模型应经历工具调用与第二次请求");
}

#[test]
fn controller_trims_history_before_model_request() {
    let model = ScriptedModel::new(vec![
        Ok(ChatResponse::text("较早对话的摘要")),
        Ok(ChatResponse::text("最终回复")),
    ]);
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(FixedTool {
            result: json!({ "ok": true }),
        }),
    );

    let mut history = Vec::new();
    for index in 0..30 {
        history.push(ChatMessage::user(format!("旧问题{index} {}", "x".repeat(900))));
        history.push(ChatMessage::assistant_text(format!(
            "旧回答{index} {}",
            "y".repeat(900)
        )));
    }
    let total_before = history.iter().map(estimate_message_chars).sum::<usize>();
    assert!(total_before > MAX_HISTORY_CHARS);
    controller.set_history(history);
    assert_eq!(controller.history().len(), 61);

    let reply = controller.send("现在的问题").expect("发送应成功");
    assert_eq!(reply, "最终回复");

    let requests = model.requests();
    assert_eq!(requests.len(), 2, "超预算历史先发送摘要请求，再发送正式请求");
    assert!(
        matches!(
            requests[0].first(),
            Some(ChatMessage::System { content }) if content == COMPACT_SYSTEM_PROMPT
        ),
        "首个请求应为摘要压缩请求"
    );
    let request = &requests[1];
    assert!(request.len() >= 3);
    assert!(request.len() < 62, "请求历史应已裁剪");
    assert!(
        matches!(&request[0], ChatMessage::System { content } if content.as_str() == SYSTEM_PROMPT),
        "系统提示应保留在首位"
    );
    assert!(
        matches!(
            &request[1],
            ChatMessage::System { content } if content.starts_with(SUMMARY_PREFIX)
        ),
        "摘要消息应紧随系统提示"
    );
    assert!(
        matches!(&request[2], ChatMessage::User { .. }),
        "压缩后保留的后缀应从 User 消息开始"
    );
    assert!(
        matches!(request.last(), Some(ChatMessage::User { content }) if content.as_str() == "现在的问题"),
        "最新用户消息应保留"
    );

    let suffix_chars: usize = request[1..].iter().map(estimate_message_chars).sum();
    assert!(suffix_chars <= MAX_HISTORY_CHARS);
    assert!(
        request.iter().all(|message| !matches!(
            message,
            ChatMessage::User { content } if content.starts_with("旧问题0 ")
        )),
        "最旧消息应被丢弃"
    );

    assert!(controller.history().len() < 62);
    assert!(matches!(
        controller.history().last(),
        Some(ChatMessage::Assistant { content: Some(text), tool_calls })
            if text == "最终回复" && tool_calls.is_empty()
    ));
}

#[test]
fn session_roundtrip_after_chat_messages() {
    let dir = TempDir::new("roundtrip");
    let path = dir.path().join("sessions.json");

    let mut chat = ChatState::default();
    chat.push_user("把照片调亮");
    let steps = vec![ExecutedStep {
        tool: "adjust_exposure".to_string(),
        arguments: json!({ "ev": 0.8 }),
        ok: true,
        error: None,
    }];
    chat.push_assistant("已调亮到 0.8 EV", steps);
    chat.push_system("系统提示");

    let mut sessions = ChatSessions::default();
    sessions.upsert(ChatSession {
        image_path: String::new(),
        title: ChatSessions::auto_title("把照片调亮"),
        messages: session_messages_from_chat(&chat.messages),
    });
    save_chat_sessions_to(&path, &sessions).expect("保存会话");

    let loaded = load_chat_sessions_from(&path);
    let active = loaded.session_for("").expect("应恢复当前会话");
    assert_eq!(active.title, "把照片调亮");
    assert_eq!(active.messages.len(), chat.messages.len());

    let restored = chat_messages_from_session(&active.messages);
    assert_eq!(restored.len(), chat.messages.len());
    for (before, after) in chat.messages.iter().zip(restored.iter()) {
        assert_eq!(before.role, after.role);
        assert_eq!(before.content, after.content);
        assert_eq!(before.steps.len(), after.steps.len());
        for (step_before, step_after) in before.steps.iter().zip(after.steps.iter()) {
            assert_eq!(step_before.summary(), step_after.summary());
        }
    }
    assert_eq!(restored[1].steps[0].summary(), "adjust_exposure(ev=0.8) · 成功");
}

#[test]
fn session_history_rebuilds_controller_history() {
    let messages = vec![
        SessionMessage {
            role: SessionRole::System,
            content: "旧系统提示".to_string(),
            steps: Vec::new(),
        },
        SessionMessage {
            role: SessionRole::User,
            content: "第一问".to_string(),
            steps: Vec::new(),
        },
        SessionMessage {
            role: SessionRole::Assistant,
            content: "第一答".to_string(),
            steps: vec![SessionStep {
                tool: "rotate".to_string(),
                arguments: json!({ "degrees": 90 }),
                ok: true,
                error: None,
            }],
        },
        SessionMessage {
            role: SessionRole::User,
            content: "第二问".to_string(),
            steps: Vec::new(),
        },
        SessionMessage {
            role: SessionRole::Assistant,
            content: "第二答".to_string(),
            steps: Vec::new(),
        },
    ];

    let history = llm_history_from_session(&messages);
    assert_eq!(history.len(), 4, "应跳过系统消息且不重放步骤");
    assert_eq!(history[0], ChatMessage::user("第一问"));
    assert_eq!(history[1], ChatMessage::assistant_text("第一答"));
    assert_eq!(history[2], ChatMessage::user("第二问"));
    assert_eq!(history[3], ChatMessage::assistant_text("第二答"));
    assert!(history.iter().all(|message| !matches!(
        message,
        ChatMessage::System { .. } | ChatMessage::Tool { .. }
    )));

    let mut controller = ChatController::new(
        test_config(),
        Box::new(ScriptedModel::new(Vec::new())),
        Box::new(FixedTool {
            result: json!({ "ok": true }),
        }),
    );
    controller.set_history(history);
    let full = controller.history();
    assert_eq!(full.len(), 5);
    assert!(
        matches!(&full[0], ChatMessage::System { content } if content.as_str() == SYSTEM_PROMPT)
    );
    assert_eq!(full[1], ChatMessage::user("第一问"));
    assert_eq!(full[2], ChatMessage::assistant_text("第一答"));
    assert_eq!(full[3], ChatMessage::user("第二问"));
    assert_eq!(full[4], ChatMessage::assistant_text("第二答"));
}
