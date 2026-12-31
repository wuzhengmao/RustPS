//! 不依赖 GPUI 的对话控制器：驱动模型调用工具并把结果回传，直到得到最终文本。

use serde_json::{Value, json};

use crate::llm::client::{ChatMessage, ChatModel, ChatResponse, ToolCall};
use crate::mcp::executor::{SharedSession, execute_tool};
use crate::mcp::tools::{is_known_tool, llm_tools};
use crate::settings::LlmConfig;

/// 每次用户消息最多发起的模型请求次数。
pub const MAX_MODEL_REQUESTS: usize = 8;

/// 内置系统提示词：身份、工具用途、绝对参数与先查状态、语言要求。
pub const SYSTEM_PROMPT: &str = "你是 RustPS 的 AI 修图助手。你可以通过工具对当前打开的图片进行非破坏性编辑：\
open_image 打开图片、save_image 保存当前结果、get_image_state 查询图片尺寸与当前编辑参数、\
adjust_exposure 设置曝光（EV）、rotate 设置顺时针旋转角度、crop 按像素矩形裁剪、\
adjust_white_balance 设置色温与色调。所有调整参数都是绝对参数（直接设定目标值，而不是在当前值上累加）；\
调整前请先调用 get_image_state 查看当前图片状态与参数。回答要简洁清晰，并使用与用户相同的语言回复。";

const LIMIT_MESSAGE: &str =
    "达到工具调用上限（每次用户消息最多 8 次模型请求），已停止继续调用工具。";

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

fn tool_error(message: impl Into<String>) -> Value {
    json!({ "ok": false, "error": message.into() })
}

/// 同步驱动的对话控制器：持有历史、生效 LLM 配置、模型客户端与工具执行器。
pub struct ChatController {
    config: LlmConfig,
    model: Box<dyn ChatModel>,
    executor: Box<dyn ToolExecutor>,
    history: Vec<ChatMessage>,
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
        }
    }

    pub fn config(&self) -> &LlmConfig {
        &self.config
    }

    pub fn history(&self) -> &[ChatMessage] {
        &self.history
    }

    /// 发送一条用户消息并运行工具调用循环，返回助手最终文本或错误。
    pub fn send(&mut self, user_text: &str) -> Result<String, String> {
        if !self.config.is_configured() {
            return Err(
                "未配置 LLM API Key：请在设置中填写 API Key，或设置环境变量 RUSTPS_LLM_API_KEY"
                    .to_string(),
            );
        }
        self.history.push(ChatMessage::user(user_text));
        let tools = llm_tools();
        for request_index in 0..MAX_MODEL_REQUESTS {
            let response: ChatResponse =
                self.model.complete(&self.config, &self.history, &tools)?;
            if response.tool_calls.is_empty() {
                let text = response.content.unwrap_or_default();
                self.history.push(ChatMessage::assistant_text(text.clone()));
                return Ok(text);
            }
            self.history.push(ChatMessage::Assistant {
                content: response.content.clone(),
                tool_calls: response.tool_calls.clone(),
            });
            for call in &response.tool_calls {
                let result = self.run_tool_call(call);
                self.history
                    .push(ChatMessage::tool_result(call.id.clone(), result.to_string()));
            }
            if request_index + 1 == MAX_MODEL_REQUESTS {
                return Ok(LIMIT_MESSAGE.to_string());
            }
        }
        Ok(LIMIT_MESSAGE.to_string())
    }

    fn run_tool_call(&self, call: &ToolCall) -> Value {
        if !is_known_tool(&call.name) {
            return tool_error(format!("未知工具：{}", call.name));
        }
        let trimmed = call.arguments.trim();
        let arguments: Value = if trimmed.is_empty() {
            json!({})
        } else {
            match serde_json::from_str::<Value>(trimmed) {
                Ok(value) => value,
                Err(error) => {
                    return tool_error(format!("工具参数不是合法 JSON：{error}"));
                }
            }
        };
        if !arguments.is_object() {
            return tool_error("工具参数必须是 JSON 对象");
        }
        match self.executor.execute(&call.name, &arguments) {
            Ok(result) => result,
            Err(error) => tool_error(format!("工具执行失败：{error}")),
        }
    }
}
