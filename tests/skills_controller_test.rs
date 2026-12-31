use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use rustps::llm::{
    ChatController, ChatMessage, ChatModel, ChatResponse, SYSTEM_PROMPT, Skill, ToolCall,
    ToolExecutor, memory_prompt, skills_index_prompt,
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

fn sample_skill() -> Skill {
    Skill {
        id: "portrait".to_string(),
        name: "人像精修".to_string(),
        description: "让人像肤色自然的标准流程".to_string(),
        body: "第一步：调用 get_image_state 查看当前参数；第二步：微调曝光。".to_string(),
    }
}

#[derive(Clone)]
struct ModelRequest {
    messages: Vec<ChatMessage>,
    tools: Vec<Value>,
}

fn system_content(request: &ModelRequest) -> &str {
    match request.messages.first() {
        Some(ChatMessage::System { content }) => content.as_str(),
        other => panic!("第一条消息应为系统提示：{other:?}"),
    }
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
struct RecordingTool {
    calls: Arc<Mutex<Vec<(String, Value)>>>,
    result: Value,
}

impl RecordingTool {
    fn new(result: Value) -> Self {
        Self {
            calls: Arc::new(Mutex::new(Vec::new())),
            result,
        }
    }

    fn calls(&self) -> Vec<(String, Value)> {
        self.calls.lock().unwrap().clone()
    }
}

impl ToolExecutor for RecordingTool {
    fn execute(&self, name: &str, arguments: &Value) -> Result<Value, String> {
        self.calls
            .lock()
            .unwrap()
            .push((name.to_string(), arguments.clone()));
        Ok(self.result.clone())
    }
}

#[test]
fn controller_without_skills_keeps_base_tools() {
    let model = FakeModel::new(vec![Ok(ChatResponse::text("好的"))]);
    let tool = RecordingTool::new(json!({ "ok": true }));
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(tool.clone()),
    );

    assert_eq!(controller.send("你好").unwrap(), "好的");
    let requests = model.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].tools.len(), rustps::mcp::TOOL_NAMES.len());
    assert!(
        requests[0]
            .tools
            .iter()
            .all(|definition| definition["function"]["name"] != "use_skill"),
        "无技能时不应出现 use_skill 工具"
    );
    let system = system_content(&requests[0]);
    assert!(system.contains("RustPS"), "{system}");
    assert!(!system.contains("可用技能"), "{system}");
    assert!(!system.contains("用户长期偏好与约定"), "{system}");
}

#[test]
fn controller_with_skills_exposes_use_skill_tool() {
    let model = FakeModel::new(vec![Ok(ChatResponse::text("完成"))]);
    let tool = RecordingTool::new(json!({ "ok": true }));
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(tool.clone()),
    );
    controller.set_skills(vec![sample_skill()]);

    assert_eq!(controller.send("修一下人像").unwrap(), "完成");
    let requests = model.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].tools.len(), rustps::mcp::TOOL_NAMES.len() + 1);
    assert!(requests[0].tools.iter().any(|definition| {
        definition["function"]["name"] == "use_skill"
            && definition["function"]["parameters"]["type"] == "object"
    }));
    assert!(requests[0].tools.iter().any(|definition| {
        definition["function"]["name"] == "adjust_exposure"
    }));
}

#[test]
fn controller_system_prompt_includes_skill_index_when_skills_set() {
    let model = FakeModel::new(vec![Ok(ChatResponse::text("好"))]);
    let tool = RecordingTool::new(json!({ "ok": true }));
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(tool.clone()),
    );
    assert_eq!(controller.system_prompt(), SYSTEM_PROMPT);

    let skills = vec![sample_skill()];
    controller.set_skills(skills.clone());
    let prompt = controller.system_prompt();
    let expected = format!("{SYSTEM_PROMPT}{}", skills_index_prompt(&skills));
    assert_eq!(prompt, expected);
    assert!(prompt.contains("可用技能（需要时调用 use_skill 工具读取正文）："), "{prompt}");
    assert!(prompt.contains("- portrait：让人像肤色自然的标准流程"), "{prompt}");
    assert!(
        !prompt.contains(&skills[0].body),
        "技能正文不应注入系统提示：{prompt}"
    );
    assert_eq!(controller.history()[0], ChatMessage::system(prompt.clone()));

    assert_eq!(controller.send("修人像").unwrap(), "好");
    let requests = model.requests();
    assert_eq!(system_content(&requests[0]), prompt.as_str());
}

#[test]
fn controller_memory_notes_in_system_prompt() {
    let model = FakeModel::new(vec![Ok(ChatResponse::text("已调亮"))]);
    let tool = RecordingTool::new(json!({ "ok": true }));
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(tool.clone()),
    );
    assert_eq!(controller.system_prompt(), SYSTEM_PROMPT);

    let notes = "喜欢明亮通透的风格\n避免过曝";
    controller.set_memory(notes);
    let prompt = controller.system_prompt();
    assert_eq!(prompt, format!("{SYSTEM_PROMPT}{}", memory_prompt(notes)));
    assert!(prompt.contains("用户长期偏好与约定（请在修图时遵循）："), "{prompt}");
    assert!(prompt.contains("- 喜欢明亮通透的风格"), "{prompt}");
    assert!(prompt.contains("- 避免过曝"), "{prompt}");
    assert_eq!(controller.history()[0], ChatMessage::system(prompt.clone()));

    assert_eq!(controller.send("调亮一点").unwrap(), "已调亮");
    let requests = model.requests();
    assert!(system_content(&requests[0]).contains("- 喜欢明亮通透的风格"));

    controller.set_memory("");
    assert_eq!(controller.system_prompt(), SYSTEM_PROMPT);
}

#[test]
fn controller_use_skill_tool_call_returns_skill_body() {
    let model = FakeModel::new(vec![
        Ok(ChatResponse::with_tool_calls(vec![tool_call(
            "call_skill",
            "use_skill",
            "{\"name\":\"portrait\"}",
        )])),
        Ok(ChatResponse::text("已按技能完成")),
    ]);
    let tool = RecordingTool::new(json!({ "ok": true }));
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(tool.clone()),
    );
    let skill = sample_skill();
    controller.set_skills(vec![skill.clone()]);

    let reply = controller.send("按人像技能修图").unwrap();
    assert_eq!(reply, "已按技能完成");
    assert!(tool.calls().is_empty(), "use_skill 不应经过 MCP 工具执行器");
    let requests = model.requests();
    assert_eq!(requests.len(), 2);

    let tool_results: Vec<Value> = controller
        .history()
        .iter()
        .filter_map(|message| match message {
            ChatMessage::Tool {
                tool_call_id,
                content,
            } if tool_call_id == "call_skill" => Some(
                serde_json::from_str::<Value>(content).expect("工具结果应为 JSON 文本"),
            ),
            _ => None,
        })
        .collect();
    assert_eq!(tool_results.len(), 1);
    let result = &tool_results[0];
    assert_eq!(result["ok"], true);
    assert_eq!(result["skill"], "portrait");
    assert_eq!(result["name"], "人像精修");
    assert_eq!(result["description"], "让人像肤色自然的标准流程");
    assert_eq!(result["body"], skill.body);

    match requests[1].messages.last() {
        Some(ChatMessage::Tool { content, .. }) => {
            assert!(content.contains("get_image_state"), "{content}");
        }
        other => panic!("第二次请求的最后一条应为工具结果：{other:?}"),
    }

    let steps = controller.steps();
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].tool, "use_skill");
    assert_eq!(steps[0].arguments, json!({ "name": "portrait" }));
    assert!(steps[0].ok);
    assert_eq!(steps[0].error, None);
}

#[test]
fn controller_use_skill_unknown_records_failure_step() {
    let model = FakeModel::new(vec![
        Ok(ChatResponse::with_tool_calls(vec![tool_call(
            "call_unknown_skill",
            "use_skill",
            "{\"name\":\"missing\"}",
        )])),
        Ok(ChatResponse::text("技能不存在")),
    ]);
    let tool = RecordingTool::new(json!({ "ok": true }));
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(tool.clone()),
    );
    controller.set_skills(vec![sample_skill()]);

    let reply = controller.send("使用不存在的技能").unwrap();
    assert_eq!(reply, "技能不存在");
    assert!(tool.calls().is_empty(), "use_skill 不应经过 MCP 工具执行器");

    let tool_result = controller
        .history()
        .iter()
        .find_map(|message| match message {
            ChatMessage::Tool {
                tool_call_id,
                content,
            } if tool_call_id == "call_unknown_skill" => {
                Some(serde_json::from_str::<Value>(content).expect("工具结果应为 JSON 文本"))
            }
            _ => None,
        })
        .expect("历史中应包含 use_skill 的工具结果");
    assert_eq!(tool_result["ok"], false);
    assert_eq!(tool_result["error"], "未知技能：missing");

    let steps = controller.steps();
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].tool, "use_skill");
    assert!(!steps[0].ok);
    assert_eq!(steps[0].error, Some("未知技能：missing".to_string()));
}

#[test]
fn controller_set_skills_updates_history_system_prompt() {
    let model = FakeModel::new(vec![
        Ok(ChatResponse::with_tool_calls(vec![tool_call(
            "call_rotate",
            "rotate",
            "{\"degrees\":90}",
        )])),
        Ok(ChatResponse::text("已旋转")),
    ]);
    let tool = RecordingTool::new(json!({ "ok": true }));
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(tool.clone()),
    );
    assert_eq!(controller.send("顺时针旋转 90 度").unwrap(), "已旋转");
    let before = controller.history().to_vec();
    let steps_before = controller.steps().to_vec();
    assert_eq!(before[0], ChatMessage::system(SYSTEM_PROMPT));
    assert!(before.len() >= 4);
    assert_eq!(steps_before.len(), 1);

    controller.set_skills(vec![sample_skill()]);
    let after = controller.history();
    assert_eq!(after.len(), before.len());
    assert_eq!(after[0], ChatMessage::system(controller.system_prompt()));
    assert!(
        matches!(&after[0], ChatMessage::System { content }
            if content.contains("可用技能") && content.contains("- portrait：让人像肤色自然的标准流程")),
        "历史首条系统提示应包含技能索引：{:?}",
        after[0]
    );
    assert_eq!(&after[1..], &before[1..], "其它历史消息应保留");
    assert_eq!(controller.steps(), steps_before.as_slice(), "步骤记录不应改变");

    controller.set_memory("喜欢明亮通透的风格");
    let after_memory = controller.history();
    assert_eq!(after_memory.len(), before.len());
    assert!(
        matches!(&after_memory[0], ChatMessage::System { content }
            if content.contains("- portrait：") && content.contains("- 喜欢明亮通透的风格")),
        "set_memory 也应更新系统提示：{:?}",
        after_memory[0]
    );
    assert_eq!(&after_memory[1..], &before[1..], "其它历史消息应保留");
    assert_eq!(controller.steps(), steps_before.as_slice(), "步骤记录不应改变");
}

#[test]
fn controller_set_history_keeps_skills_and_memory() {
    let model = FakeModel::new(vec![Ok(ChatResponse::text("好的"))]);
    let tool = RecordingTool::new(json!({ "ok": true }));
    let mut controller = ChatController::new(
        test_config(),
        Box::new(model.clone()),
        Box::new(tool.clone()),
    );
    controller.set_skills(vec![sample_skill()]);
    controller.set_memory("喜欢明亮通透的风格");

    controller.set_history(vec![
        ChatMessage::system("旧系统提示"),
        ChatMessage::user("你好"),
        ChatMessage::assistant_text("你好！"),
    ]);
    let expected = controller.system_prompt();
    assert!(expected.contains("可用技能（需要时调用 use_skill 工具读取正文）："), "{expected}");
    assert!(expected.contains("- portrait：让人像肤色自然的标准流程"), "{expected}");
    assert!(expected.contains("- 喜欢明亮通透的风格"), "{expected}");

    let history = controller.history();
    assert_eq!(history.len(), 3);
    assert_eq!(history[0], ChatMessage::system(expected));
    assert_eq!(history[1], ChatMessage::user("你好"));
    assert_eq!(history[2], ChatMessage::assistant_text("你好！"));

    controller.clear_history();
    let history = controller.history();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0], ChatMessage::system(controller.system_prompt()));
    assert!(
        matches!(&history[0], ChatMessage::System { content }
            if content.contains("可用技能") && content.contains("- 喜欢明亮通透的风格")),
        "clear_history 后系统提示仍应保留技能与记忆：{:?}",
        history[0]
    );
}
