use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use rustps::llm::{
    ChatController, ChatMessage, ChatModel, ChatResponse, MAX_MODEL_REQUESTS, ToolCall,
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

fn tool_call(id: &str, name: &str, arguments: &str) -> ToolCall {
    ToolCall {
        id: id.to_string(),
        name: name.to_string(),
        arguments: arguments.to_string(),
    }
}

#[derive(Clone)]
struct ModelRequest {
    messages: Vec<ChatMessage>,
    tools: Vec<Value>,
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
        _config: &LlmConfig,
        messages: &[ChatMessage],
        tools: &[Value],
    ) -> Result<ChatResponse, String> {
        self.requests.lock().unwrap().push(ModelRequest {
            messages: messages.to_vec(),
            tools: tools.to_vec(),
        });
        match self.responses.lock().unwrap().pop_front() {
            Some(response) => response,
            None => Err("假模型没有更多预设响应".to_string()),
        }
    }
}

#[derive(Clone)]
struct FakeTool {
    calls: Arc<Mutex<Vec<(String, Value)>>>,
    result: Value,
    fail: bool,
}

impl FakeTool {
    fn ok(result: Value) -> Self {
        Self {
            calls: Arc::new(Mutex::new(Vec::new())),
            result,
            fail: false,
        }
    }

    fn failing() -> Self {
        Self {
            calls: Arc::new(Mutex::new(Vec::new())),
            result: json!({ "ok": true }),
            fail: true,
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
        if self.fail {
            Err("模拟工具执行失败".to_string())
        } else {
            Ok(self.result.clone())
        }
    }
}

fn tool_result_contents(history: &[ChatMessage]) -> Vec<(String, Value)> {
    history
        .iter()
        .filter_map(|message| match message {
            ChatMessage::Tool {
                tool_call_id,
                content,
            } => Some((
                tool_call_id.clone(),
                serde_json::from_str::<Value>(content)
                    .unwrap_or_else(|error| panic!("tool result is not JSON `{content}`: {error}")),
            )),
            _ => None,
        })
        .collect()
}

#[test]
fn controller_executes_tool_and_returns_final_text() {
    let model = FakeModel::new(vec![
        Ok(ChatResponse::with_tool_calls(vec![tool_call(
            "call_1",
            "adjust_exposure",
            "{\"ev\":1.0}",
        )])),
        Ok(ChatResponse::text("已将曝光设为 1.0 EV")),
    ]);
    let tool = FakeTool::ok(json!({
        "ok": true,
        "before": { "exposure_ev": 0.0 },
        "after": { "exposure_ev": 1.0 },
    }));
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(tool.clone()),
    );

    let reply = controller
        .send("把照片调亮一点")
        .expect("tool loop should return final text");
    assert_eq!(reply, "已将曝光设为 1.0 EV");

    let calls = tool.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0, "adjust_exposure");
    assert_eq!(calls[0].1, json!({ "ev": 1.0 }));
    assert_eq!(model.requests().len(), 2);

    let history = controller.history();
    assert!(matches!(history.first(), Some(ChatMessage::System { .. })));
    assert!(history.iter().any(|message| {
        matches!(message, ChatMessage::User { content } if content == "把照片调亮一点")
    }));
    assert!(history.iter().any(|message| matches!(
        message,
        ChatMessage::Assistant { tool_calls, .. }
            if tool_calls.len() == 1 && tool_calls[0].id == "call_1"
    )));
    let tool_results = tool_result_contents(history);
    assert_eq!(tool_results.len(), 1);
    assert_eq!(tool_results[0].0, "call_1");
    assert_eq!(tool_results[0].1["ok"], true);
    assert!(matches!(
        history.last(),
        Some(ChatMessage::Assistant { content: Some(text), tool_calls })
            if text == "已将曝光设为 1.0 EV" && tool_calls.is_empty()
    ));
}

#[test]
fn controller_stops_after_eight_model_requests() {
    let responses: Vec<Result<ChatResponse, String>> = (0..9)
        .map(|index| {
            Ok(ChatResponse::with_tool_calls(vec![tool_call(
                &format!("call_{index}"),
                "adjust_exposure",
                "{\"ev\":0.1}",
            )]))
        })
        .collect();
    let model = FakeModel::new(responses);
    let tool = FakeTool::ok(json!({ "ok": true }));
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(tool.clone()),
    );

    let reply = controller
        .send("一直调整")
        .expect("达到上限不是错误，应返回提示");
    assert!(reply.contains("达到工具调用上限"), "{reply}");
    assert_eq!(MAX_MODEL_REQUESTS, 8);
    assert_eq!(model.requests().len(), 8);
    assert_eq!(tool.calls().len(), 8);
}

#[test]
fn controller_returns_error_without_fake_assistant_message() {
    let model = FakeModel::new(vec![
        Err("网络连接失败：模拟错误".to_string()),
        Ok(ChatResponse::text("不应到达")),
    ]);
    let tool = FakeTool::ok(json!({ "ok": true }));
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(tool.clone()),
    );

    let error = controller.send("你好").expect_err("模型调用失败应返回错误");
    assert!(error.contains("模拟错误"), "{error}");
    let history = controller.history();
    assert_eq!(history.len(), 2, "仅保留系统提示词与用户消息: {history:?}");
    assert!(matches!(history[0], ChatMessage::System { .. }));
    assert!(matches!(history[1], ChatMessage::User { .. }));
    assert!(
        !history
            .iter()
            .any(|message| matches!(message, ChatMessage::Assistant { .. })),
        "失败时不应追加虚假助手消息"
    );
    assert_eq!(model.requests().len(), 1);
    assert!(tool.calls().is_empty());
}

#[test]
fn controller_reports_unknown_tool_as_tool_error() {
    let model = FakeModel::new(vec![
        Ok(ChatResponse::with_tool_calls(vec![tool_call(
            "call_unknown",
            "no_such_tool",
            "{}",
        )])),
        Ok(ChatResponse::with_tool_calls(vec![tool_call(
            "call_bad_json",
            "adjust_exposure",
            "not-json",
        )])),
        Ok(ChatResponse::with_tool_calls(vec![tool_call(
            "call_fail",
            "crop",
            "{\"x\":0,\"y\":0,\"width\":1,\"height\":1}",
        )])),
        Ok(ChatResponse::text("已继续并完成")),
    ]);
    let tool = FakeTool::failing();
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(tool.clone()),
    );

    let reply = controller
        .send("执行一些操作")
        .expect("工具错误不应终止对话循环");
    assert_eq!(reply, "已继续并完成");
    assert_eq!(model.requests().len(), 4);

    // 未知工具与非法参数 JSON 不会到达执行器；执行失败只调用一次
    let calls = tool.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0, "crop");

    let tool_results = tool_result_contents(controller.history());
    assert_eq!(tool_results.len(), 3);
    for (_, result) in &tool_results {
        assert_eq!(result["ok"], false, "{result}");
        assert!(
            result["error"].as_str().is_some_and(|error| !error.is_empty()),
            "{result}"
        );
    }
    assert_eq!(tool_results[0].0, "call_unknown");
    assert!(
        tool_results[0].1["error"]
            .as_str()
            .unwrap()
            .contains("未知工具")
    );
    assert_eq!(tool_results[1].0, "call_bad_json");
    assert!(
        tool_results[1].1["error"]
            .as_str()
            .unwrap()
            .contains("JSON")
    );
    assert_eq!(tool_results[2].0, "call_fail");
    assert!(
        tool_results[2].1["error"]
            .as_str()
            .unwrap()
            .contains("模拟工具执行失败")
    );
}

#[test]
fn controller_sends_tool_result_back_to_model() {
    let expected_result = json!({
        "ok": true,
        "before": { "exposure_ev": 0.0 },
        "after": { "exposure_ev": 0.5 },
    });
    let model = FakeModel::new(vec![
        Ok(ChatResponse::with_tool_calls(vec![tool_call(
            "call_abc",
            "adjust_exposure",
            "{\"ev\":0.5}",
        )])),
        Ok(ChatResponse::text("完成")),
    ]);
    let tool = FakeTool::ok(expected_result.clone());
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(tool.clone()),
    );

    assert_eq!(controller.send("调亮一点").unwrap(), "完成");
    let requests = model.requests();
    assert_eq!(requests.len(), 2);

    let first = &requests[0];
    assert_eq!(first.tools.len(), rustps::mcp::TOOL_NAMES.len());
    assert!(first.tools.iter().any(|tool| {
        tool["function"]["name"].as_str() == Some("adjust_exposure")
            && tool["function"]["parameters"]["type"] == "object"
    }));
    let system = match first.messages.first() {
        Some(ChatMessage::System { content }) => content.as_str(),
        other => panic!("第一条消息应为系统提示词：{other:?}"),
    };
    assert!(system.contains("RustPS"), "{system}");
    assert!(system.contains("get_image_state"), "{system}");
    assert!(system.contains("绝对参数"), "{system}");
    assert!(system.contains("语言"), "{system}");

    let second = &requests[1];
    let last = second.messages.last().expect("工具结果消息");
    match last {
        ChatMessage::Tool {
            tool_call_id,
            content,
        } => {
            assert_eq!(tool_call_id, "call_abc");
            let parsed: Value = serde_json::from_str(content).expect("tool 内容是 JSON 文本");
            assert_eq!(parsed, expected_result);
        }
        other => panic!("最后一条消息应为工具结果：{other:?}"),
    }
    assert!(second.messages.iter().any(|message| matches!(
        message,
        ChatMessage::Assistant { tool_calls, .. }
            if tool_calls.len() == 1 && tool_calls[0].id == "call_abc"
    )));
}
