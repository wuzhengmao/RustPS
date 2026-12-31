use std::sync::{Arc, Mutex};

use rustps::llm::{
    CANCELED_MESSAGE, ChatController, ChatMessage, ChatModel, ChatResponse, SseAccumulator,
    ToolExecutor, parse_chat_response,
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

#[test]
fn sse_accumulator_collects_reasoning_delta() {
    let mut accumulator = SseAccumulator::new();
    let mut deltas: Vec<String> = Vec::new();
    let mut reasonings: Vec<String> = Vec::new();

    let frames = [
        r#"data: {"choices":[{"delta":{"reasoning_content":"先想"}}]}"#,
        r#"data: {"choices":[{"delta":{"reasoning":"再想"}}]}"#,
        r#"data: {"choices":[{"delta":{"reasoning_content":"","content":"答案"}}]}"#,
        "data: [DONE]",
    ];
    for line in frames {
        accumulator
            .push_line_with_reasoning(
                line,
                &mut |delta| deltas.push(delta.to_string()),
                &mut |reasoning| reasonings.push(reasoning.to_string()),
            )
            .expect("合法 SSE 帧应解析成功");
    }

    assert_eq!(deltas, vec!["答案"]);
    assert_eq!(reasonings, vec!["先想", "再想"]);
    let response = accumulator.finish().expect("至少有一个 choices 帧");
    assert_eq!(response.content.as_deref(), Some("答案"));
    assert_eq!(response.reasoning.as_deref(), Some("先想再想"));
    assert!(response.tool_calls.is_empty());
}

#[test]
fn sse_accumulator_without_reasoning_is_unchanged() {
    let mut accumulator = SseAccumulator::new();
    let mut deltas: Vec<String> = Vec::new();
    // 旧接口签名不变：只有文本增量，无推理。
    accumulator
        .push_line(
            r#"data: {"choices":[{"delta":{"content":"你好"}}]}"#,
            &mut |delta| deltas.push(delta.to_string()),
        )
        .unwrap();
    accumulator
        .push_line(
            r#"data: {"choices":[{"delta":{"content":"世界"}}]}"#,
            &mut |delta| deltas.push(delta.to_string()),
        )
        .unwrap();
    accumulator.push_line("data: [DONE]", &mut |_| {}).unwrap();
    assert!(accumulator.is_done());

    let response = accumulator.finish().unwrap();
    assert_eq!(deltas, vec!["你好", "世界"]);
    assert_eq!(response.content.as_deref(), Some("你好世界"));
    assert_eq!(response.reasoning, None);
    // 不带推理时空响应仍按原逻辑报错。
    let mut empty = SseAccumulator::new();
    empty.push_line("data: [DONE]", &mut |_| {}).unwrap();
    assert!(empty.finish().is_err());
}

#[test]
fn parse_chat_response_extracts_reasoning_content() {
    let body = r#"{"choices":[{"message":{"role":"assistant","content":"答案","reasoning_content":"详细思考"}}]}"#;
    let response = parse_chat_response(body).unwrap();
    assert_eq!(response.content.as_deref(), Some("答案"));
    assert_eq!(response.reasoning.as_deref(), Some("详细思考"));
    assert!(response.tool_calls.is_empty());

    // 兼容 `reasoning` 字段名。
    let body = r#"{"choices":[{"message":{"content":"答","reasoning":"另一字段"}}]}"#;
    let response = parse_chat_response(body).unwrap();
    assert_eq!(response.content.as_deref(), Some("答"));
    assert_eq!(response.reasoning.as_deref(), Some("另一字段"));

    // 空推理串视为无推理；缺失字段同样为 None。
    let body = r#"{"choices":[{"message":{"content":"答","reasoning_content":""}}]}"#;
    assert_eq!(parse_chat_response(body).unwrap().reasoning, None);
    let body = r#"{"choices":[{"message":{"content":"答"}}]}"#;
    assert_eq!(parse_chat_response(body).unwrap().reasoning, None);

    // 构造器：text 不带推理，with_reasoning 带推理。
    assert_eq!(ChatResponse::text("x").reasoning, None);
    let with = ChatResponse::with_reasoning("正文", "思考");
    assert_eq!(with.content.as_deref(), Some("正文"));
    assert_eq!(with.reasoning.as_deref(), Some("思考"));
    assert!(with.tool_calls.is_empty());
}

fn stream_only_model() -> impl ChatModel {
    #[derive(Clone)]
    struct StreamOnlyModel;

    impl ChatModel for StreamOnlyModel {
        fn complete(
            &self,
            _config: &LlmConfig,
            _messages: &[ChatMessage],
            _tools: &[Value],
        ) -> Result<ChatResponse, String> {
            Err("不应直接调用 complete".to_string())
        }

        fn complete_stream(
            &self,
            _config: &LlmConfig,
            _messages: &[ChatMessage],
            _tools: &[Value],
            on_delta: &mut dyn FnMut(&str),
            should_cancel: &dyn Fn() -> bool,
        ) -> Result<ChatResponse, String> {
            if should_cancel() {
                return Err(CANCELED_MESSAGE.to_string());
            }
            on_delta("增量");
            Ok(ChatResponse::text("完整"))
        }
    }

    StreamOnlyModel
}

#[test]
fn complete_stream_with_reasoning_falls_back_to_complete_stream() {
    let model = stream_only_model();
    let mut deltas: Vec<String> = Vec::new();
    let mut reasonings: Vec<String> = Vec::new();
    let response = model
        .complete_stream_with_reasoning(
            &test_config(),
            &[ChatMessage::user("你好")],
            &[],
            &mut |delta| deltas.push(delta.to_string()),
            &mut |reasoning| reasonings.push(reasoning.to_string()),
            &|| false,
        )
        .expect("默认实现应回落到 complete_stream");
    assert_eq!(response.content.as_deref(), Some("完整"));
    assert_eq!(response.reasoning, None);
    // 默认实现不上报推理，但文本增量照常转发。
    assert_eq!(deltas, vec!["增量"]);
    assert!(reasonings.is_empty());

    // 取消检查同样生效。
    let cancelled = model.complete_stream_with_reasoning(
        &test_config(),
        &[ChatMessage::user("你好")],
        &[],
        &mut |_| {},
        &mut |_| {},
        &|| true,
    );
    assert_eq!(cancelled.unwrap_err(), CANCELED_MESSAGE);
}

#[derive(Clone)]
struct ReasoningModel;

impl ChatModel for ReasoningModel {
    fn complete(
        &self,
        _config: &LlmConfig,
        _messages: &[ChatMessage],
        _tools: &[Value],
    ) -> Result<ChatResponse, String> {
        Err("不应直接调用 complete".to_string())
    }

    fn complete_stream_with_reasoning(
        &self,
        _config: &LlmConfig,
        _messages: &[ChatMessage],
        _tools: &[Value],
        on_delta: &mut dyn FnMut(&str),
        on_reasoning: &mut dyn FnMut(&str),
        should_cancel: &dyn Fn() -> bool,
    ) -> Result<ChatResponse, String> {
        if should_cancel() {
            return Err(CANCELED_MESSAGE.to_string());
        }
        on_reasoning("思考");
        on_reasoning("中");
        on_delta("答");
        Ok(ChatResponse::with_reasoning("答", "思考中"))
    }
}

#[derive(Clone)]
struct RecordingTool {
    calls: Arc<Mutex<usize>>,
}

impl ToolExecutor for RecordingTool {
    fn execute(&self, _name: &str, _arguments: &Value) -> Result<Value, String> {
        *self.calls.lock().unwrap() += 1;
        Ok(json!({ "ok": true }))
    }
}

#[test]
fn controller_forwards_reasoning_delta() {
    let calls = Arc::new(Mutex::new(0));
    let mut controller = ChatController::new(
        test_config(),
        Box::new(ReasoningModel),
        Box::new(RecordingTool {
            calls: Arc::clone(&calls),
        }),
    );
    let mut deltas: Vec<String> = Vec::new();
    let mut reasonings: Vec<String> = Vec::new();
    let reply = controller
        .send_stream_with_image_events(
            "把图片调亮",
            None,
            &mut |delta| deltas.push(delta.to_string()),
            &mut |reasoning| reasonings.push(reasoning.to_string()),
            &|| false,
        )
        .expect("流式对话应成功");
    assert_eq!(reply, "答");
    assert_eq!(deltas, vec!["答"]);
    assert_eq!(reasonings, vec!["思考", "中"]);
    assert_eq!(*calls.lock().unwrap(), 0);

    // 助手历史只写正文，推理文本不进入模型上下文。
    let history = controller.history();
    assert_eq!(history.len(), 3);
    match history.last().unwrap() {
        ChatMessage::Assistant {
            content,
            tool_calls,
        } => {
            assert_eq!(content.as_deref(), Some("答"));
            assert!(tool_calls.is_empty());
        }
        other => panic!("最后一条应为助手消息：{other:?}"),
    }

    // 旧的 send_stream / send_stream_with_image 保持原签名并委托。
    let reply = controller
        .send_stream("再问一次", &mut |_| {}, &|| false)
        .expect("旧接口仍然可用");
    assert_eq!(reply, "答");
    let reply = controller
        .send_stream_with_image("带图", None, &mut |_| {}, &|| false)
        .expect("带图旧接口仍然可用");
    assert_eq!(reply, "答");
}
