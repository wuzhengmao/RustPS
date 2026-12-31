use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use rustps::llm::context::{
    MAX_HISTORY_CHARS, MAX_TOOL_RESULT_CHARS, TOOL_RESULT_HEAD_CHARS, TOOL_RESULT_TAIL_CHARS,
    compact_tool_result, estimate_history_chars, estimate_message_chars, trim_history,
};
use rustps::llm::{
    ChatController, ChatMessage, ChatModel, ChatResponse, ToolCall, ToolExecutor,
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
struct ScriptedModel {
    replies: Arc<Mutex<VecDeque<ChatResponse>>>,
    requests: Arc<Mutex<Vec<Vec<ChatMessage>>>>,
}

impl ScriptedModel {
    fn new(replies: Vec<ChatResponse>) -> Self {
        Self {
            replies: Arc::new(Mutex::new(replies.into())),
            requests: Arc::new(Mutex::new(Vec::new())),
        }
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
        self.requests.lock().unwrap().push(messages.to_vec());
        self.replies
            .lock()
            .unwrap()
            .pop_front()
            .ok_or_else(|| "假模型没有更多预设响应".to_string())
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

#[test]
fn estimate_message_chars_counts_content_and_tool_calls() {
    let system = ChatMessage::system("abc");
    assert_eq!(estimate_message_chars(&system), 3 + 8);

    let user = ChatMessage::user("你好世界");
    assert_eq!(estimate_message_chars(&user), 4 + 8, "按字符数而非字节数估算");

    let assistant_text = ChatMessage::assistant_text("abc");
    assert_eq!(estimate_message_chars(&assistant_text), 3 + 8);

    let arguments = "{\"degrees\":90}";
    assert_eq!(arguments.chars().count(), 14);
    let assistant_call = ChatMessage::Assistant {
        content: Some("ok".to_string()),
        tool_calls: vec![ToolCall {
            id: "call_1".to_string(),
            name: "rotate".to_string(),
            arguments: arguments.to_string(),
        }],
    };
    assert_eq!(
        estimate_message_chars(&assistant_call),
        2 + (6 + 6 + 14 + 8) + 8
    );

    let multi_call = ChatMessage::Assistant {
        content: None,
        tool_calls: vec![
            ToolCall {
                id: "c1".to_string(),
                name: "crop".to_string(),
                arguments: "{}".to_string(),
            },
            ToolCall {
                id: "c2".to_string(),
                name: "rotate".to_string(),
                arguments: "{\"degrees\":180}".to_string(),
            },
        ],
    };
    assert_eq!(
        estimate_message_chars(&multi_call),
        (2 + 4 + 2 + 8) + (2 + 6 + 15 + 8) + 8
    );

    let tool = ChatMessage::tool_result("call_1", "result");
    assert_eq!(estimate_message_chars(&tool), 6 + 6 + 8);

    let history = vec![
        system,
        user,
        assistant_text,
        assistant_call,
        multi_call,
        tool,
    ];
    let expected = (3 + 8) + (4 + 8) + (3 + 8) + (2 + (6 + 6 + 14 + 8) + 8)
        + ((2 + 4 + 2 + 8) + (2 + 6 + 15 + 8) + 8)
        + (6 + 6 + 8);
    assert_eq!(estimate_history_chars(&history), expected);
}

#[test]
fn compact_tool_result_keeps_short_content() {
    assert_eq!(MAX_HISTORY_CHARS, 24_000);
    assert_eq!(MAX_TOOL_RESULT_CHARS, 12_000);
    assert_eq!(TOOL_RESULT_HEAD_CHARS, 4_000);
    assert_eq!(TOOL_RESULT_TAIL_CHARS, 4_000);

    let short = "{\"ok\":true}";
    assert_eq!(compact_tool_result("rotate", short), short);
    assert_eq!(compact_tool_result("rotate", ""), "");

    let at_limit = "a".repeat(MAX_TOOL_RESULT_CHARS);
    assert_eq!(compact_tool_result("rotate", &at_limit), at_limit);

    let chinese_at_limit = "测".repeat(MAX_TOOL_RESULT_CHARS);
    assert_eq!(
        compact_tool_result("get_image_state", &chinese_at_limit),
        chinese_at_limit,
        "边界按字符数判断"
    );
}

#[test]
fn compact_tool_result_keeps_head_tail_and_marker() {
    let head = "头".repeat(7_000);
    let tail = "尾".repeat(7_000);
    let content = format!("{head}中{tail}");
    let total = content.chars().count();
    assert_eq!(total, 14_001);

    let compacted = compact_tool_result("get_image_state", &content);
    let omitted = total - 8_000;
    assert_eq!(omitted, 6_001);
    let marker = format!(
        "[TOOL RESULT COMPACTED FOR CONTEXT] 原始 {total} 字符，已省略 {omitted} 字符（工具 get_image_state）"
    );
    let expected = format!("{}\n{marker}\n{}", "头".repeat(4_000), "尾".repeat(4_000));
    assert_eq!(compacted, expected);
    assert!(compacted.contains("[TOOL RESULT COMPACTED FOR CONTEXT]"));
    assert!(compacted.contains("（工具 get_image_state）"));
}

#[test]
fn trim_history_noop_when_within_budget() {
    let mut history = vec![
        ChatMessage::system("系统"),
        ChatMessage::user("你好"),
        ChatMessage::assistant_text("回复"),
        ChatMessage::user("再来"),
        ChatMessage::assistant_text("好的"),
    ];
    let before = history.clone();
    assert!(estimate_history_chars(&history) <= MAX_HISTORY_CHARS);
    assert_eq!(trim_history(&mut history, MAX_HISTORY_CHARS), 0);
    assert_eq!(history, before);

    let exact_budget = estimate_history_chars(&history);
    assert_eq!(trim_history(&mut history, exact_budget), 0);
    assert_eq!(history, before);

    let mut empty: Vec<ChatMessage> = Vec::new();
    assert_eq!(trim_history(&mut empty, 0), 0);
    assert!(empty.is_empty());
}

#[test]
fn trim_history_keeps_system_and_newest_messages() {
    let mut history = vec![
        ChatMessage::system("sys"),
        ChatMessage::user("u1"),
        ChatMessage::assistant_text("a1"),
        ChatMessage::user("u2"),
        ChatMessage::assistant_text("a2"),
    ];
    assert_eq!(estimate_history_chars(&history), 51);

    let removed = trim_history(&mut history, 20);
    assert_eq!(removed, 2);
    assert_eq!(history.len(), 3);
    assert!(matches!(&history[0], ChatMessage::System { content } if content == "sys"));
    assert_eq!(history[1], ChatMessage::user("u2"));
    assert_eq!(history[2], ChatMessage::assistant_text("a2"));

    // 预算小于所有消息时仍保留系统提示与最后一条消息
    let mut tiny = vec![
        ChatMessage::system("系统提示很长很长"),
        ChatMessage::user("问题"),
        ChatMessage::assistant_text("回答"),
    ];
    let removed = trim_history(&mut tiny, 1);
    assert_eq!(removed, 1);
    assert_eq!(tiny.len(), 2);
    assert!(matches!(&tiny[0], ChatMessage::System { .. }));
    assert_eq!(tiny[1], ChatMessage::assistant_text("回答"));
}

#[test]
fn trim_history_starts_at_user_boundary() {
    let mut history = vec![
        ChatMessage::system("sys"),
        ChatMessage::user("old"),
        ChatMessage::assistant_text("a0"),
        ChatMessage::user("u1"),
        ChatMessage::assistant_text("a1"),
        ChatMessage::user("u2"),
        ChatMessage::assistant_text("a2"),
    ];
    // 预算 25 先保留 [a1, u2, a2]，起点 a1 非 User，应推进到 u2 边界
    let removed = trim_history(&mut history, 25);
    assert_eq!(removed, 4);
    assert_eq!(history.len(), 3);
    assert!(matches!(history[0], ChatMessage::System { .. }));
    assert_eq!(history[1], ChatMessage::user("u2"));
    assert_eq!(history[2], ChatMessage::assistant_text("a2"));
}

#[test]
fn trim_history_keeps_last_message_without_user_boundary() {
    let mut history = vec![
        ChatMessage::system("sys"),
        ChatMessage::assistant_text("a1"),
        ChatMessage::assistant_text("a2"),
        ChatMessage::assistant_text("a3"),
    ];
    // 预算 25 先保留 [a2, a3]，无 User 边界可用，只保留最后一条
    let removed = trim_history(&mut history, 25);
    assert_eq!(removed, 2);
    assert_eq!(history.len(), 2);
    assert!(matches!(history[0], ChatMessage::System { .. }));
    assert_eq!(history[1], ChatMessage::assistant_text("a3"));

    let mut no_system = vec![
        ChatMessage::assistant_text("b1"),
        ChatMessage::assistant_text("b2"),
        ChatMessage::assistant_text("b3"),
    ];
    let removed = trim_history(&mut no_system, 25);
    assert_eq!(removed, 2);
    assert_eq!(no_system, vec![ChatMessage::assistant_text("b3")]);
}

#[test]
fn controller_compacts_long_tool_result_in_history() {
    let result = json!({
        "ok": true,
        "payload": "x".repeat(20_000),
    });
    let raw = result.to_string();
    assert!(raw.chars().count() > MAX_TOOL_RESULT_CHARS);

    let model = ScriptedModel::new(vec![
        ChatResponse::with_tool_calls(vec![ToolCall {
            id: "call_big".to_string(),
            name: "get_image_state".to_string(),
            arguments: "{}".to_string(),
        }]),
        ChatResponse::text("完成"),
    ]);
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(FixedTool {
            result: result.clone(),
        }),
    );

    let reply = controller.send("查看状态").expect("工具调用应完成");
    assert_eq!(reply, "完成");

    let (tool_call_id, content) = controller
        .history()
        .iter()
        .find_map(|message| match message {
            ChatMessage::Tool {
                tool_call_id,
                content,
            } => Some((tool_call_id.clone(), content.clone())),
            _ => None,
        })
        .expect("历史中应有工具结果消息");
    assert_eq!(tool_call_id, "call_big");
    assert!(content.contains("[TOOL RESULT COMPACTED FOR CONTEXT]"));
    assert!(content.contains("get_image_state"));
    assert!(content.contains(&format!("原始 {} 字符", raw.chars().count())));
    assert!(content.chars().count() < raw.chars().count());
    assert!(content.chars().count() < MAX_TOOL_RESULT_CHARS);

    let raw_chars: Vec<char> = raw.chars().collect();
    let head: String = raw_chars.iter().take(TOOL_RESULT_HEAD_CHARS).collect();
    let tail: String = raw_chars
        .iter()
        .skip(raw_chars.len() - TOOL_RESULT_TAIL_CHARS)
        .collect();
    assert!(content.starts_with(&head));
    assert!(content.ends_with(&tail));

    let steps = controller.steps();
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].tool, "get_image_state");
    assert_eq!(steps[0].arguments, json!({}));
    assert!(steps[0].ok);
    assert_eq!(steps[0].error, None);

    let requests = model.requests();
    assert_eq!(requests.len(), 2);
    let sent_tool = requests[1].iter().find_map(|message| match message {
        ChatMessage::Tool { content, .. } => Some(content.clone()),
        _ => None,
    });
    assert_eq!(sent_tool.as_deref(), Some(content.as_str()));
}
