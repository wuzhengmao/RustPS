use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use image::RgbaImage;
use rustps::engine::{EditSession, ImageDocument};
use rustps::llm::{
    ChatController, ChatMessage, ChatModel, ChatResponse, SessionToolExecutor, ToolCall,
};
use rustps::mcp::SharedSession;
use rustps::settings::LlmConfig;
use serde_json::Value;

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
struct ModelRequest {
    config: LlmConfig,
    messages: Vec<ChatMessage>,
}

#[derive(Clone)]
struct FakeModel {
    responses: Arc<Mutex<VecDeque<Result<ChatResponse, String>>>>,
    requests: Arc<Mutex<Vec<ModelRequest>>>,
}

impl FakeModel {
    fn new(responses: Vec<Result<ChatResponse, String>>) -> Self {
        Self {
            responses: Arc::new(Mutex::new(responses.into())),
            requests: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn requests(&self) -> Vec<ModelRequest> {
        self.requests.lock().unwrap().clone()
    }
}

impl ChatModel for FakeModel {
    fn complete(
        &self,
        config: &LlmConfig,
        messages: &[ChatMessage],
        _tools: &[Value],
    ) -> Result<ChatResponse, String> {
        self.requests.lock().unwrap().push(ModelRequest {
            config: config.clone(),
            messages: messages.to_vec(),
        });
        match self.responses.lock().unwrap().pop_front() {
            Some(response) => response,
            None => Err("假模型没有更多预设响应".to_string()),
        }
    }
}

fn sample_document() -> ImageDocument {
    let pixels = RgbaImage::from_pixel(4, 4, image::Rgba([100, 120, 140, 255]));
    ImageDocument::new(pixels, "sample.png")
}

fn shared_session(document: ImageDocument) -> SharedSession {
    Arc::new(Mutex::new(Some(EditSession::new(document))))
}

fn brightness_sum(document: &ImageDocument) -> u64 {
    document
        .pixels
        .pixels()
        .map(|pixel| u64::from(pixel[0]) + u64::from(pixel[1]) + u64::from(pixel[2]))
        .sum()
}

#[test]
fn e2e_natural_language_adjust_exposure_updates_session_and_preview() {
    let original = sample_document();
    let session = shared_session(original.clone());
    let model = FakeModel::new(vec![
        Ok(ChatResponse::with_tool_calls(vec![tool_call(
            "call_exposure",
            "adjust_exposure",
            "{\"ev\":1.0}",
        )])),
        Ok(ChatResponse::text("已把曝光提升到 1 EV")),
    ]);
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(SessionToolExecutor::new(session.clone())),
    );

    let reply = controller
        .send("把照片调亮一点")
        .expect("对话应成功返回文本");
    assert_eq!(reply, "已把曝光提升到 1 EV");

    let rendered = {
        let guard = session.lock().unwrap();
        let edit_session = guard.as_ref().expect("共享会话已打开图片");
        assert_eq!(edit_session.params().exposure_ev, 1.0);
        edit_session.render()
    };
    assert!(
        brightness_sum(&rendered) > brightness_sum(&original),
        "曝光提升后画面应更亮"
    );

    let steps = controller.steps();
    assert_eq!(steps.len(), 1);
    assert!(steps[0].ok);
    assert_eq!(steps[0].tool, "adjust_exposure");
    assert_eq!(steps[0].summary(), "adjust_exposure(ev=1.0) · 成功");
    assert_eq!(model.requests().len(), 2);
}

#[test]
fn e2e_two_turns_keep_history_and_steps_reset() {
    let session = shared_session(sample_document());
    let model = FakeModel::new(vec![
        Ok(ChatResponse::with_tool_calls(vec![tool_call(
            "call_1",
            "adjust_exposure",
            "{\"ev\":1.0}",
        )])),
        Ok(ChatResponse::text("已把曝光提升到 1 EV")),
        Ok(ChatResponse::with_tool_calls(vec![tool_call(
            "call_2",
            "get_image_state",
            "{}",
        )])),
        Ok(ChatResponse::text("当前曝光为 1.0 EV")),
    ]);
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(SessionToolExecutor::new(session.clone())),
    );

    assert_eq!(
        controller.send("把照片调亮一点").unwrap(),
        "已把曝光提升到 1 EV"
    );
    assert_eq!(
        controller.send("现在参数是什么").unwrap(),
        "当前曝光为 1.0 EV"
    );

    let requests = model.requests();
    assert_eq!(requests.len(), 4);
    let turn_two_messages = &requests[2].messages;
    let tool_result = turn_two_messages
        .iter()
        .filter_map(|message| match message {
            ChatMessage::Tool { content, .. } => Some(content.as_str()),
            _ => None,
        })
        .find(|content| content.contains("\"exposure_ev\""))
        .expect("第二轮请求应携带上一轮工具结果");
    assert!(
        tool_result.contains("\"exposure_ev\":1.0"),
        "tool result: {tool_result}"
    );

    let state_result = requests[3]
        .messages
        .iter()
        .rev()
        .find_map(|message| match message {
            ChatMessage::Tool { content, .. } => Some(content.as_str()),
            _ => None,
        })
        .expect("第二轮请求应携带 get_image_state 工具结果");
    let parsed: Value = serde_json::from_str(state_result).expect("工具结果是 JSON");
    assert_eq!(parsed["open"], true);
    assert_eq!(parsed["params"]["exposure_ev"], 1.0);
    assert!(state_result.contains("\"exposure_ev\":1.0"));

    let history = controller.history();
    let user_count = history
        .iter()
        .filter(|message| matches!(message, ChatMessage::User { .. }))
        .count();
    assert_eq!(user_count, 2, "两轮用户消息应保留在历史中");

    let steps = controller.steps();
    assert_eq!(steps.len(), 1, "步骤只应包含本轮");
    assert_eq!(steps[0].tool, "get_image_state");
    assert_eq!(steps[0].summary(), "get_image_state() · 成功");
}

#[test]
fn e2e_failed_tool_step_recorded_and_loop_continues() {
    let session = shared_session(sample_document());
    let model = FakeModel::new(vec![
        Ok(ChatResponse::with_tool_calls(vec![tool_call(
            "call_crop",
            "crop",
            "{\"x\":0,\"y\":0,\"width\":100,\"height\":100}",
        )])),
        Ok(ChatResponse::text("裁剪区域超出范围，已保留原图")),
    ]);
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(SessionToolExecutor::new(session.clone())),
    );

    let reply = controller
        .send("帮我裁剪一下")
        .expect("工具失败不应终止对话");
    assert_eq!(reply, "裁剪区域超出范围，已保留原图");
    assert_eq!(model.requests().len(), 2);

    let steps = controller.steps();
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].tool, "crop");
    assert!(!steps[0].ok);
    assert!(
        steps[0]
            .error
            .as_deref()
            .is_some_and(|error| !error.is_empty()),
        "失败步骤应记录错误文本"
    );
    assert!(steps[0].summary().starts_with("crop("));
    assert!(steps[0].summary().contains(" · 失败："));

    let guard = session.lock().unwrap();
    let edit_session = guard.as_ref().expect("共享会话存在");
    assert_eq!(edit_session.params().crop, None);
}

#[test]
fn e2e_set_config_used_for_next_turn() {
    let session = shared_session(sample_document());
    let model = FakeModel::new(vec![
        Ok(ChatResponse::text("第一轮回复")),
        Ok(ChatResponse::text("第二轮回复")),
    ]);
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(SessionToolExecutor::new(session)),
    );

    assert_eq!(controller.send("第一轮").unwrap(), "第一轮回复");
    let history_len_before = controller.history().len();
    let new_config = LlmConfig {
        base_url: "http://127.0.0.1:2/v1".to_string(),
        model: "new-model".to_string(),
        api_key: "new-key".to_string(),
    };
    controller.set_config(new_config.clone());
    assert_eq!(controller.config(), &new_config);
    assert_eq!(
        controller.history().len(),
        history_len_before,
        "set_config 应保留历史"
    );

    assert_eq!(controller.send("第二轮").unwrap(), "第二轮回复");
    let requests = model.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].config.api_key, "test-key");
    assert_eq!(requests[1].config.api_key, "new-key");
    assert_eq!(requests[1].config.base_url, "http://127.0.0.1:2/v1");
    assert_eq!(requests[1].config.model, "new-model");
}

#[test]
fn e2e_unconfigured_api_key_returns_error_no_steps() {
    let session = shared_session(sample_document());
    let model = FakeModel::new(vec![Ok(ChatResponse::text("不应到达"))]);
    let config = LlmConfig {
        base_url: "http://127.0.0.1:1/v1".to_string(),
        model: "fake-model".to_string(),
        api_key: String::new(),
    };
    let mut controller = ChatController::new(
        config,
        Box::new(model.clone()),
        Box::new(SessionToolExecutor::new(session)),
    );

    let error = controller
        .send("把照片调亮一点")
        .expect_err("未配置 API Key 应返回错误");
    assert!(error.contains("未配置 LLM API Key"), "{error}");
    assert!(controller.steps().is_empty());
    let history = controller.history();
    assert_eq!(history.len(), 1, "失败不应追加用户消息");
    assert!(matches!(history[0], ChatMessage::System { .. }));
    assert!(model.requests().is_empty());
}
