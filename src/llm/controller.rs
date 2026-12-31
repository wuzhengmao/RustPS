//! 不依赖 GPUI 的对话控制器：驱动模型调用工具并把结果回传，直到得到最终文本。

use serde_json::{Value, json};

use crate::llm::client::{CANCELED_MESSAGE, ChatMessage, ChatModel, ChatResponse, ToolCall};
use crate::llm::context::{
    COMPACT_TARGET_CHARS, MAX_HISTORY_CHARS, compact_tool_result, compaction_cut_index,
    compaction_request, estimate_history_chars, leading_system_count, summary_message,
    trim_history,
};
use crate::llm::memory::memory_prompt;
use crate::llm::skills::{
    Skill, USE_SKILL_TOOL_NAME, execute_skill_tool, skill_tool_definitions, skills_index_prompt,
};
use crate::mcp::executor::{SharedSession, execute_tool};
use crate::mcp::tools::{is_known_tool, llm_tools};
use crate::settings::LlmConfig;

/// 单次用户消息的默认模型请求上限（`Settings` 未配置时使用）。
pub const MAX_MODEL_REQUESTS: usize = 8;

/// 按实际配置生成达到上限的提示文案（保留「达到工具调用上限」子串）。
pub fn limit_message(limit: usize) -> String {
    format!("达到工具调用上限（每次用户消息最多 {limit} 次模型请求），已停止继续调用工具。")
}

/// 内置系统提示词：身份、工具用途、绝对参数与先查状态、语言要求。
pub const SYSTEM_PROMPT: &str = "你是 RustPS 的 AI 修图助手。你可以通过工具对当前打开的图片进行非破坏性编辑：\
open_image 打开图片、save_image 保存当前结果、get_image_state 查询图片尺寸与当前编辑参数、\
adjust_exposure 设置曝光（EV）、rotate 设置顺时针旋转角度、crop 按像素矩形裁剪、\
adjust_white_balance 设置色温与色调、apply_filter 设置滤镜预设（none、black_white、sepia、warm、cool、vivid）、\
adjust_levels 设置色阶（黑场 0–254、白场 1–255、伽马 0.1–10）、\
adjust_detail 设置细节（锐化 0–3、降噪 0–1）、\
adjust_curve 设置曲线（暗部、中间调、高光三个锚点输出值 0–255）、\
adjust_cutout 设置智能抠图/背景移除（enabled 是否启用、容差 0–100、羽化 0–10）、\
erase_region 擦除并修复指定矩形区域（用周围像素扩散填充）、\
adjust_tone_mapping 设置影调映射（阴影与高光均为 -1–1，0 为不变）、\
adjust_region 设置区域图层（index 0–3，shape 为 rect/ellipse，x/y/width/height 必填，羽化 0–50、曝光 -5–5、色温 2000–50000、色调 -1–1、invert 反选）、\
detect_faces 检测当前图片中的人脸，返回人脸框与 5 个关键点（右眼、左眼、鼻尖、右嘴角、左嘴角）、\
adjust_beauty 设置肤质美颜（磨皮/美白/祛斑 0–1、肤色 -1–1；一键美颜参考值 0.50/0.30/0.10/0.40）、\
adjust_face_shape 设置脸型五官液化变形（瘦脸/大眼/瘦鼻 0–1、下巴 -1–1，0 为不变）、\
get_image_preview 查看当前渲染结果的缩略预览图。所有调整参数都是绝对参数（直接设定目标值，而不是在当前值上累加）；\
调整前请先调用 get_image_state 查看当前图片状态与参数。回答要简洁清晰，并使用与用户相同的语言回复。";

/// 可替换的工具执行器接口。
pub trait ToolExecutor: Send + Sync {
    fn execute(&self, name: &str, arguments: &Value) -> Result<Value, String>;
}

/// 基于共享非破坏性编辑会话的工具执行器（应用内对话与测试共用执行语义）。
#[derive(Clone)]
pub struct SessionToolExecutor {
    session: SharedSession,
}

impl SessionToolExecutor {
    pub fn new(session: SharedSession) -> Self {
        Self { session }
    }
}

impl ToolExecutor for SessionToolExecutor {
    fn execute(&self, name: &str, arguments: &Value) -> Result<Value, String> {
        Ok(execute_tool(&self.session, name, arguments))
    }
}

/// 一次用户消息中执行的单个工具调用记录。
#[derive(Debug, Clone, PartialEq)]
pub struct ExecutedStep {
    pub tool: String,
    pub arguments: Value,
    pub ok: bool,
    pub error: Option<String>,
}

impl ExecutedStep {
    /// 生成步骤摘要：`工具名(参数摘要) · 成功` 或 `工具名(参数摘要) · 失败：错误`。
    pub fn summary(&self) -> String {
        let args = match &self.arguments {
            Value::Object(map) => {
                let mut entries: Vec<(&String, &Value)> = map.iter().collect();
                entries.sort_by(|left, right| left.0.cmp(right.0));
                entries
                    .into_iter()
                    .map(|(key, value)| {
                        let text =
                            serde_json::to_string(value).unwrap_or_else(|_| "null".to_string());
                        format!("{key}={text}")
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            }
            Value::Null => String::new(),
            other => serde_json::to_string(other).unwrap_or_default(),
        };
        if self.ok {
            format!("{}({args}) · 成功", self.tool)
        } else {
            let error = self.error.as_deref().unwrap_or("");
            format!("{}({args}) · 失败：{error}", self.tool)
        }
    }
}

fn tool_error(message: impl Into<String>) -> Value {
    json!({ "ok": false, "error": message.into() })
}

fn interpret_tool_result(result: &Value) -> (bool, Option<String>) {
    if matches!(result.get("ok"), Some(Value::Bool(false))) {
        let error = result
            .get("error")
            .and_then(Value::as_str)
            .map(str::to_string);
        (false, error)
    } else {
        (true, None)
    }
}

/// 同步驱动的对话控制器：持有历史、生效 LLM 配置、模型客户端与工具执行器。
pub struct ChatController {
    config: LlmConfig,
    model: Box<dyn ChatModel>,
    executor: Box<dyn ToolExecutor>,
    history: Vec<ChatMessage>,
    steps: Vec<ExecutedStep>,
    skills: Vec<Skill>,
    memory: String,
    /// 单次用户消息允许的最大模型请求次数（可由设置项覆盖）。
    max_requests: usize,
}

impl ChatController {
    pub fn new(
        config: LlmConfig,
        model: Box<dyn ChatModel>,
        executor: Box<dyn ToolExecutor>,
    ) -> Self {
        Self {
            config,
            model,
            executor,
            history: vec![ChatMessage::system(SYSTEM_PROMPT)],
            steps: Vec::new(),
            skills: Vec::new(),
            memory: String::new(),
            max_requests: MAX_MODEL_REQUESTS,
        }
    }

    pub fn config(&self) -> &LlmConfig {
        &self.config
    }

    /// 设置单次用户消息的模型请求上限（钳制到配置允许的范围）。
    pub fn set_max_requests(&mut self, value: usize) {
        self.max_requests = crate::settings::clamp_max_model_requests(value);
    }

    /// 当前生效的模型请求上限。
    pub fn get_max_requests(&self) -> usize {
        self.max_requests
    }

    pub fn history(&self) -> &[ChatMessage] {
        &self.history
    }

    /// 最近一次 `send` 中执行过的工具调用步骤。
    pub fn steps(&self) -> &[ExecutedStep] {
        &self.steps
    }

    /// 替换生效配置，保留对话历史与步骤记录。
    pub fn set_config(&mut self, config: LlmConfig) {
        self.config = config;
    }

    /// 替换可用技能，并同步更新历史首条系统提示。
    pub fn set_skills(&mut self, skills: Vec<Skill>) {
        self.skills = skills;
        self.refresh_system_prompt();
    }

    /// 设置长期记忆文本，并同步更新历史首条系统提示。
    pub fn set_memory(&mut self, notes: impl Into<String>) {
        self.memory = notes.into();
        self.refresh_system_prompt();
    }

    /// 当前生效的系统提示：内置提示 + 技能索引 + 长期记忆。
    pub fn system_prompt(&self) -> String {
        format!(
            "{SYSTEM_PROMPT}{}{}",
            skills_index_prompt(&self.skills),
            memory_prompt(&self.memory)
        )
    }

    fn refresh_system_prompt(&mut self) {
        let prompt = self.system_prompt();
        if let Some(ChatMessage::System { content }) = self.history.first_mut() {
            *content = prompt;
        }
    }

    fn effective_tools(&self) -> Vec<Value> {
        let mut tools = llm_tools();
        if !self.skills.is_empty() {
            tools.extend(skill_tool_definitions());
        }
        tools
    }

    /// 按上下文预算裁剪历史，返回移除的消息条数。
    pub fn trim_context(&mut self) -> usize {
        trim_history(&mut self.history, MAX_HISTORY_CHARS)
    }

    /// 历史超出预算时调用模型把较早消息压缩成摘要系统消息，返回是否发生压缩。
    pub fn compact_context(&mut self) -> Result<bool, String> {
        if estimate_history_chars(&self.history) <= MAX_HISTORY_CHARS {
            return Ok(false);
        }
        let Some(cut) = compaction_cut_index(&self.history, COMPACT_TARGET_CHARS) else {
            return Ok(false);
        };
        let head = leading_system_count(&self.history);
        let dropped = self.history[head..cut].to_vec();
        let request = compaction_request(&dropped);
        let response = self.model.complete(&self.config, &request, &[])?;
        let summary = response.content.unwrap_or_default();
        if summary.trim().is_empty() {
            return Ok(false);
        }
        self.history.splice(head..cut, [summary_message(&summary)]);
        self.trim_context();
        Ok(true)
    }

    /// 用给定消息替换历史：过滤系统消息后前置系统提示，并清空步骤。
    pub fn set_history(&mut self, messages: Vec<ChatMessage>) {
        self.history = vec![ChatMessage::system(self.system_prompt())];
        self.history.extend(
            messages
                .into_iter()
                .filter(|message| !matches!(message, ChatMessage::System { .. })),
        );
        self.steps.clear();
    }

    /// 清空对话历史与步骤，只保留系统提示。
    pub fn clear_history(&mut self) {
        self.history = vec![ChatMessage::system(self.system_prompt())];
        self.steps.clear();
    }

    /// 发送一条用户消息并运行工具调用循环，返回助手最终文本或错误。
    pub fn send(&mut self, user_text: &str) -> Result<String, String> {
        self.send_stream(user_text, &mut |_| {}, &|| false)
    }

    /// 流式发送一条纯文本用户消息：文本增量经 `on_delta` 回调，请求前后与工具执行前检查取消。
    /// 取消时回滚本轮追加的历史与步骤并返回 `CANCELED_MESSAGE`。
    pub fn send_stream(
        &mut self,
        user_text: &str,
        on_delta: &mut dyn FnMut(&str),
        should_cancel: &dyn Fn() -> bool,
    ) -> Result<String, String> {
        self.send_stream_with_image(user_text, None, on_delta, should_cancel)
    }

    /// 流式发送一条用户消息，可附带图片 data URL（作为 `UserWithImage` 发送）。
    /// 本轮所有返回路径返回前都会把历史中的图片消息脱水为纯文本用户消息。
    pub fn send_stream_with_image(
        &mut self,
        user_text: &str,
        image_url: Option<&str>,
        on_delta: &mut dyn FnMut(&str),
        should_cancel: &dyn Fn() -> bool,
    ) -> Result<String, String> {
        self.send_stream_with_image_events(
            user_text,
            image_url,
            on_delta,
            &mut |_| {},
            should_cancel,
        )
    }

    /// 流式发送并在工具循环中同时上报文本与推理增量。
    pub fn send_stream_with_image_events(
        &mut self,
        user_text: &str,
        image_url: Option<&str>,
        on_delta: &mut dyn FnMut(&str),
        on_reasoning: &mut dyn FnMut(&str),
        should_cancel: &dyn Fn() -> bool,
    ) -> Result<String, String> {
        self.steps.clear();
        if !self.config.is_configured() {
            self.dehydrate_images();
            return Err(
                "未配置 LLM API Key：请在设置中填写 API Key，或设置环境变量 RUSTPS_LLM_API_KEY"
                    .to_string(),
            );
        }
        if should_cancel() {
            self.dehydrate_images();
            return Err(CANCELED_MESSAGE.to_string());
        }
        let message = match image_url {
            Some(url) => ChatMessage::user_with_image(user_text, url),
            None => ChatMessage::user(user_text),
        };
        self.history.push(message);
        let tools = self.effective_tools();
        let limit = self.max_requests;
        for request_index in 0..limit {
            if should_cancel() {
                self.rollback_turn(user_text);
                self.dehydrate_images();
                return Err(CANCELED_MESSAGE.to_string());
            }
            if estimate_history_chars(&self.history) > MAX_HISTORY_CHARS {
                if should_cancel() {
                    self.rollback_turn(user_text);
                    self.dehydrate_images();
                    return Err(CANCELED_MESSAGE.to_string());
                }
                match self.compact_context() {
                    Ok(_) => {}
                    Err(error) if error == CANCELED_MESSAGE => {
                        self.rollback_turn(user_text);
                        self.dehydrate_images();
                        return Err(error);
                    }
                    Err(_) => {}
                }
                if should_cancel() {
                    self.rollback_turn(user_text);
                    self.dehydrate_images();
                    return Err(CANCELED_MESSAGE.to_string());
                }
            }
            self.trim_context();
            let response: ChatResponse = match self.model.complete_stream_with_reasoning(
                &self.config,
                &self.history,
                &tools,
                on_delta,
                on_reasoning,
                should_cancel,
            ) {
                Ok(response) => response,
                Err(error) => {
                    if error == CANCELED_MESSAGE {
                        self.rollback_turn(user_text);
                    }
                    self.dehydrate_images();
                    return Err(error);
                }
            };
            if should_cancel() {
                self.rollback_turn(user_text);
                self.dehydrate_images();
                return Err(CANCELED_MESSAGE.to_string());
            }
            if response.tool_calls.is_empty() {
                let text = response.content.unwrap_or_default();
                self.history.push(ChatMessage::assistant_text(text.clone()));
                self.dehydrate_images();
                return Ok(text);
            }
            self.history.push(ChatMessage::Assistant {
                content: response.content.clone(),
                tool_calls: response.tool_calls.clone(),
            });
            for call in &response.tool_calls {
                if should_cancel() {
                    self.rollback_turn(user_text);
                    self.dehydrate_images();
                    return Err(CANCELED_MESSAGE.to_string());
                }
                let result = self.run_tool_call(call);
                if call.name == "get_image_preview"
                    && matches!(result.get("ok"), Some(Value::Bool(true)))
                {
                    if let Some(base64) = result
                        .get("image_base64")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                    {
                        let mut for_model = result.clone();
                        if let Some(object) = for_model.as_object_mut() {
                            object.remove("image_base64");
                        }
                        let compacted = compact_tool_result(&call.name, &for_model.to_string());
                        self.history
                            .push(ChatMessage::tool_result(call.id.clone(), compacted));
                        let width = result.get("width").and_then(Value::as_u64).unwrap_or(0);
                        let height = result.get("height").and_then(Value::as_u64).unwrap_or(0);
                        let media_type = result
                            .get("media_type")
                            .and_then(Value::as_str)
                            .unwrap_or("image/jpeg");
                        self.history.push(ChatMessage::user_with_image(
                            format!("当前图片预览（{width}x{height}）"),
                            format!("data:{media_type};base64,{base64}"),
                        ));
                        continue;
                    }
                }
                let compacted = compact_tool_result(&call.name, &result.to_string());
                self.history
                    .push(ChatMessage::tool_result(call.id.clone(), compacted));
            }
            if request_index + 1 == limit {
                self.dehydrate_images();
                return Ok(limit_message(limit));
            }
        }
        self.dehydrate_images();
        Ok(limit_message(limit))
    }

    /// 把历史中所有图片用户消息脱水为纯文本用户消息。
    fn dehydrate_images(&mut self) {
        for message in &mut self.history {
            let replacement = match &*message {
                ChatMessage::UserWithImage { content, .. } => {
                    Some(ChatMessage::user(content.clone()))
                }
                _ => None,
            };
            if let Some(replacement) = replacement {
                *message = replacement;
            }
        }
    }

    /// 回滚本轮对话历史与步骤记录：从末尾逐条弹出直到移除本轮用户消息。
    fn rollback_turn(&mut self, user_text: &str) {
        while let Some(last) = self.history.last() {
            if matches!(last, ChatMessage::System { .. }) {
                break;
            }
            let popped = self
                .history
                .pop()
                .expect("已检查历史非空且末尾不是系统提示");
            let content = match &popped {
                ChatMessage::User { content } => Some(content),
                ChatMessage::UserWithImage { content, .. } => Some(content),
                _ => None,
            };
            if content.is_some_and(|content| content == user_text) {
                break;
            }
        }
        self.steps.clear();
    }

    fn run_tool_call(&mut self, call: &ToolCall) -> Value {
        let is_skill_tool = call.name == USE_SKILL_TOOL_NAME;
        if !is_skill_tool && !is_known_tool(&call.name) {
            let parsed =
                serde_json::from_str::<Value>(call.arguments.trim()).unwrap_or_else(|_| json!({}));
            let step_arguments = if parsed.is_object() {
                parsed
            } else {
                json!({})
            };
            let error = format!("未知工具：{}", call.name);
            self.steps.push(ExecutedStep {
                tool: call.name.clone(),
                arguments: step_arguments,
                ok: false,
                error: Some(error.clone()),
            });
            return tool_error(error);
        }
        let trimmed = call.arguments.trim();
        let arguments: Value = if trimmed.is_empty() {
            json!({})
        } else {
            match serde_json::from_str::<Value>(trimmed) {
                Ok(value) => value,
                Err(error) => {
                    let error = format!("工具参数不是合法 JSON：{error}");
                    self.steps.push(ExecutedStep {
                        tool: call.name.clone(),
                        arguments: json!({}),
                        ok: false,
                        error: Some(error.clone()),
                    });
                    return tool_error(error);
                }
            }
        };
        if !arguments.is_object() {
            let error = "工具参数必须是 JSON 对象".to_string();
            self.steps.push(ExecutedStep {
                tool: call.name.clone(),
                arguments: arguments.clone(),
                ok: false,
                error: Some(error.clone()),
            });
            return tool_error(error);
        }
        let result = if is_skill_tool {
            execute_skill_tool(&self.skills, &call.name, &arguments)
        } else {
            match self.executor.execute(&call.name, &arguments) {
                Ok(result) => result,
                Err(error) => tool_error(format!("工具执行失败：{error}")),
            }
        };
        let (ok, error) = interpret_tool_result(&result);
        self.steps.push(ExecutedStep {
            tool: call.name.clone(),
            arguments,
            ok,
            error,
        });
        result
    }
}
