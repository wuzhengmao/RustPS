use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use rustps::llm::context::{estimate_message_chars, trim_history};
use rustps::llm::{
    CANCELED_MESSAGE, ChatController, ChatMessage, ChatModel, ChatResponse, SYSTEM_PROMPT,
    ToolCall, ToolExecutor,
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
struct RecordingModel {
    replies: Arc<Mutex<VecDeque<Result<ChatResponse, String>>>>,
    requests: Arc<Mutex<Vec<Vec<ChatMessage>>>>,
    cancel: Arc<AtomicBool>,
    cancel_on_call: Option<usize>,
}

impl RecordingModel {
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

impl ChatModel for RecordingModel {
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

#[derive(Clone)]
struct ScriptedTool {
    results: Arc<Mutex<VecDeque<Result<Value, String>>>>,
    calls: Arc<Mutex<Vec<(String, Value)>>>,
}

impl ScriptedTool {
    fn new(results: Vec<Result<Value, String>>) -> Self {
        Self {
            results: Arc::new(Mutex::new(results.into())),
            calls: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn calls(&self) -> Vec<(String, Value)> {
        self.calls.lock().unwrap().clone()
    }
}

impl ToolExecutor for ScriptedTool {
    fn execute(&self, name: &str, arguments: &Value) -> Result<Value, String> {
        self.calls
            .lock()
            .unwrap()
            .push((name.to_string(), arguments.clone()));
        self.results
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Err("假工具没有更多预设结果".to_string()))
    }
}

fn rotate_call() -> ToolCall {
    ToolCall {
        id: "call_1".to_string(),
        name: "rotate".to_string(),
        arguments: "{\"degrees\":90}".to_string(),
    }
}

fn preview_call() -> ToolCall {
    ToolCall {
        id: "call_preview".to_string(),
        name: "get_image_preview".to_string(),
        arguments: "{}".to_string(),
    }
}

const IMAGE_URL: &str = "data:image/jpeg;base64,AAAA";

#[test]
fn estimate_counts_image_message_without_data_url() {
    let long_url = format!("data:image/jpeg;base64,{}", "A".repeat(50_000));
    let with_long_url = ChatMessage::user_with_image("看看", long_url);
    let with_short_url = ChatMessage::user_with_image("看看", IMAGE_URL);
    assert_eq!(estimate_message_chars(&with_long_url), "看看".chars().count() + 64 + 8);
    assert_eq!(estimate_message_chars(&with_long_url), 2 + 72);
    assert_eq!(
        estimate_message_chars(&with_long_url),
        estimate_message_chars(&with_short_url),
        "估算不应计入 data URL 长度"
    );
}

#[test]
fn trim_history_treats_user_with_image_as_boundary() {
    let mut history = vec![
        ChatMessage::system("系统"),
        ChatMessage::user(format!("旧问题 {}", "x".repeat(2000))),
        ChatMessage::assistant_text(format!("旧回答 {}", "y".repeat(2000))),
        ChatMessage::user_with_image("带图问题", IMAGE_URL),
        ChatMessage::assistant_tool_calls(None, vec![rotate_call()]),
        ChatMessage::tool_result("call_1", "{}"),
        ChatMessage::assistant_text("最终"),
    ];
    let tail_chars: usize = history[4..].iter().map(estimate_message_chars).sum();
    let image_chars = estimate_message_chars(&history[3]);
    let budget = tail_chars + image_chars + 2;
    assert!(
        budget
            < tail_chars + image_chars + estimate_message_chars(&history[2]),
        "预算应够保留图片消息及其后的消息，但不够保留旧助手消息"
    );

    let removed = trim_history(&mut history, budget);
    assert_eq!(removed, 2, "应裁掉两条旧的纯文本消息");
    assert!(matches!(&history[0], ChatMessage::System { content } if content == "系统"));
    assert_eq!(
        history[1],
        ChatMessage::user_with_image("带图问题", IMAGE_URL),
        "切点应对齐到 UserWithImage 用户边界"
    );
    assert_eq!(history.len(), 5);
    assert!(matches!(history.last(), Some(ChatMessage::Assistant { content: Some(text), .. }) if text == "最终"));
}

#[test]
fn send_stream_with_image_attaches_image_in_first_request() {
    let model = RecordingModel::new(vec![Ok(ChatResponse::text("收到"))]);
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(ScriptedTool::new(vec![Ok(json!({ "ok": true }))])),
    );
    let mut deltas = Vec::new();
    let reply = controller
        .send_stream_with_image("看看这张图", Some(IMAGE_URL), &mut |delta| {
            deltas.push(delta.to_string())
        }, &|| false)
        .expect("发送应成功");
    assert_eq!(reply, "收到");

    let requests = model.requests();
    assert_eq!(requests.len(), 1);
    let last = requests[0].last().expect("请求应包含用户消息");
    assert_eq!(last, &ChatMessage::user_with_image("看看这张图", IMAGE_URL));
    let serialized = last.to_json();
    assert_eq!(serialized["role"], "user");
    assert_eq!(serialized["content"][0]["type"], "text");
    assert_eq!(serialized["content"][0]["text"], "看看这张图");
    assert_eq!(serialized["content"][1]["type"], "image_url");
    assert_eq!(serialized["content"][1]["image_url"]["url"], IMAGE_URL);

    let history = controller.history();
    assert!(
        history
            .iter()
            .all(|message| !matches!(message, ChatMessage::UserWithImage { .. })),
        "返回后历史不应含图片消息"
    );
    assert!(history.contains(&ChatMessage::user("看看这张图")));
}

#[test]
fn send_stream_without_image_uses_plain_user_message() {
    let model = RecordingModel::new(vec![
        Ok(ChatResponse::text("好")),
        Ok(ChatResponse::text("再来")),
    ]);
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(ScriptedTool::new(vec![])),
    );
    let reply = controller
        .send_stream_with_image("你好", None, &mut |_| {}, &|| false)
        .expect("发送应成功");
    assert_eq!(reply, "好");
    let reply = controller
        .send_stream("下次见", &mut |_| {}, &|| false)
        .expect("发送应成功");
    assert_eq!(reply, "再来");

    let requests = model.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(
        requests[0].last(),
        Some(&ChatMessage::User {
            content: "你好".to_string()
        })
    );
    assert_eq!(
        requests[1].last(),
        Some(&ChatMessage::User {
            content: "下次见".to_string()
        })
    );
    assert!(
        controller
            .history()
            .iter()
            .all(|message| !matches!(message, ChatMessage::UserWithImage { .. }))
    );
}

#[test]
fn send_stream_with_image_dehydrates_after_tool_loop() {
    let model = RecordingModel::new(vec![
        Ok(ChatResponse::with_tool_calls(vec![rotate_call()])),
        Ok(ChatResponse::text("完成")),
    ]);
    let tool = ScriptedTool::new(vec![Ok(json!({ "ok": true }))]);
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(tool.clone()),
    );
    let reply = controller
        .send_stream_with_image("看看", Some(IMAGE_URL), &mut |_| {}, &|| false)
        .expect("发送应成功");
    assert_eq!(reply, "完成");

    let requests = model.requests();
    assert_eq!(requests.len(), 2, "应有工具调用与最终回复两次请求");
    assert_eq!(
        requests[0].last(),
        Some(&ChatMessage::user_with_image("看看", IMAGE_URL))
    );
    assert!(
        requests[1].iter().any(|message| matches!(
            message,
            ChatMessage::UserWithImage { content, image_url }
                if content == "看看" && image_url == IMAGE_URL
        )),
        "本轮工具循环中的后续请求仍保留图片消息"
    );
    assert_eq!(tool.calls().len(), 1);
    assert_eq!(tool.calls()[0].0, "rotate");
    assert_eq!(controller.steps().len(), 1);

    let history = controller.history();
    assert!(
        history
            .iter()
            .all(|message| !matches!(message, ChatMessage::UserWithImage { .. })),
        "工具循环结束后历史应脱水"
    );
    assert!(history.contains(&ChatMessage::user("看看")));
    assert!(history.contains(&ChatMessage::assistant_text("完成")));
}

#[test]
fn controller_get_image_preview_result_strips_base64_and_appends_image_message() {
    let model = RecordingModel::new(vec![
        Ok(ChatResponse::with_tool_calls(vec![preview_call()])),
        Ok(ChatResponse::text("我看到了")),
    ]);
    let tool = ScriptedTool::new(vec![Ok(json!({
        "ok": true,
        "media_type": "image/jpeg",
        "width": 768,
        "height": 384,
        "image_base64": "QUJD",
    }))]);
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(tool.clone()),
    );
    let reply = controller
        .send_stream("看看当前图片", &mut |_| {}, &|| false)
        .expect("发送应成功");
    assert_eq!(reply, "我看到了");
    assert_eq!(tool.calls()[0].0, "get_image_preview");

    let requests = model.requests();
    assert_eq!(requests.len(), 2);
    let second = &requests[1];
    assert!(second.len() >= 2);
    let tool_message = &second[second.len() - 2];
    let preview_message = &second[second.len() - 1];
    let ChatMessage::Tool { content, .. } = tool_message else {
        panic!("倒数第二条应为工具结果：{tool_message:?}");
    };
    assert!(
        !content.contains("image_base64"),
        "回传给模型的工具结果不应含 base64：{content}"
    );
    let parsed: Value = serde_json::from_str(content).expect("工具结果应为 JSON");
    assert_eq!(parsed["ok"], true);
    assert_eq!(parsed["media_type"], "image/jpeg");
    assert_eq!(parsed["width"], 768);
    assert_eq!(parsed["height"], 384);
    assert!(parsed.get("image_base64").is_none());
    assert_eq!(
        preview_message,
        &ChatMessage::user_with_image(
            "当前图片预览（768x384）",
            "data:image/jpeg;base64,QUJD"
        )
    );

    let history = controller.history();
    assert!(
        history
            .iter()
            .all(|message| !matches!(message, ChatMessage::UserWithImage { .. })),
        "返回后历史应脱水"
    );
    assert!(history.contains(&ChatMessage::user("当前图片预览（768x384）")));
    assert_eq!(controller.steps().len(), 1);
    assert!(controller.steps()[0].ok);
    assert_eq!(controller.steps()[0].tool, "get_image_preview");

    // 系统提示应说明该工具
    assert!(SYSTEM_PROMPT.contains("get_image_preview"));
}

#[test]
fn controller_get_image_preview_failure_does_not_append_image_message() {
    let model = RecordingModel::new(vec![
        Ok(ChatResponse::with_tool_calls(vec![preview_call()])),
        Ok(ChatResponse::text("没有图片")),
    ]);
    let tool = ScriptedTool::new(vec![Ok(json!({
        "ok": false,
        "error": "生成预览图失败：测试错误",
    }))]);
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(tool),
    );
    let reply = controller
        .send_stream("看看", &mut |_| {}, &|| false)
        .expect("发送应成功");
    assert_eq!(reply, "没有图片");

    let requests = model.requests();
    assert_eq!(requests.len(), 2);
    let second = &requests[1];
    assert_eq!(second.len(), 4, "失败时不应追加图片用户消息");
    let ChatMessage::Tool { content, .. } = &second[3] else {
        panic!("最后一条应为工具结果：{:?}", second[3]);
    };
    let parsed: Value = serde_json::from_str(content).expect("工具结果应为 JSON");
    assert_eq!(parsed["ok"], false);
    assert_eq!(parsed["error"], "生成预览图失败：测试错误");
    assert!(
        second
            .iter()
            .all(|message| !matches!(message, ChatMessage::UserWithImage { .. })),
        "失败时请求中不应包含图片消息"
    );
    assert!(
        controller
            .history()
            .iter()
            .all(|message| !matches!(message, ChatMessage::UserWithImage { .. }))
    );
    assert_eq!(controller.steps().len(), 1);
    assert!(!controller.steps()[0].ok);
}

#[test]
fn send_stream_with_image_cancel_rolls_back_image_message() {
    let model = RecordingModel::new(vec![Ok(ChatResponse::text("半截回复"))]).cancel_on_call(1);
    let cancel = Arc::clone(&model.cancel);
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(ScriptedTool::new(vec![Ok(json!({ "ok": true }))])),
    );
    controller.set_history(vec![
        ChatMessage::user("旧问题"),
        ChatMessage::assistant_text("旧回答"),
    ]);
    let before = controller.history().to_vec();
    assert_eq!(before.len(), 3);

    let result = controller.send_stream_with_image(
        "新问题",
        Some(IMAGE_URL),
        &mut |_| {},
        &|| cancel.load(Ordering::SeqCst),
    );
    assert_eq!(result, Err(CANCELED_MESSAGE.to_string()));
    assert_eq!(controller.history(), before.as_slice(), "取消后应回滚到调用前");
    assert!(
        controller
            .history()
            .iter()
            .all(|message| !matches!(message, ChatMessage::UserWithImage { .. }))
    );
    assert!(
        controller
            .history()
            .iter()
            .all(|message| !matches!(message, ChatMessage::User { content } if content == "新问题"))
    );
    assert!(controller.steps().is_empty());

    let requests = model.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0].last(),
        Some(&ChatMessage::user_with_image("新问题", IMAGE_URL)),
        "取消前请求中应已附带图片消息"
    );
}
