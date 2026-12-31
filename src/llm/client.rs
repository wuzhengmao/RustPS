//! OpenAI 兼容 Chat Completions HTTP 客户端，支持 tools / tool_calls。

use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};

use crate::settings::LlmConfig;

/// 单次模型请求超时时间（60 秒）。
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);
/// 错误信息中响应正文的最大截断字符数。
pub const ERROR_BODY_LIMIT: usize = 300;

/// 模型返回的一次工具调用。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: String,
}

impl ToolCall {
    /// 序列化为 OpenAI 兼容的 tool_calls 数组元素。
    pub fn to_api_json(&self) -> Value {
        json!({
            "id": self.id,
            "type": "function",
            "function": {
                "name": self.name,
                "arguments": self.arguments,
            }
        })
    }

    fn parse(value: &Value) -> Result<Self, String> {
        let id = value
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| "LLM 响应的工具调用缺少 id".to_string())?;
        let function = value
            .get("function")
            .ok_or_else(|| "LLM 响应的工具调用缺少 function".to_string())?;
        let name = function
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| "LLM 响应的工具调用缺少 function.name".to_string())?;
        let arguments = function
            .get("arguments")
            .and_then(Value::as_str)
            .ok_or_else(|| "LLM 响应的工具调用缺少 function.arguments 字符串".to_string())?;
        Ok(Self {
            id: id.to_string(),
            name: name.to_string(),
            arguments: arguments.to_string(),
        })
    }
}

/// 对话历史中的一条消息（OpenAI Chat Completions 消息格式）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatMessage {
    System { content: String },
    User { content: String },
    Assistant {
        content: Option<String>,
        tool_calls: Vec<ToolCall>,
    },
    Tool { tool_call_id: String, content: String },
}

impl ChatMessage {
    pub fn system(content: impl Into<String>) -> Self {
        Self::System {
            content: content.into(),
        }
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self::User {
            content: content.into(),
        }
    }

    pub fn assistant_text(content: impl Into<String>) -> Self {
        Self::Assistant {
            content: Some(content.into()),
            tool_calls: Vec::new(),
        }
    }

    pub fn assistant_tool_calls(content: Option<String>, tool_calls: Vec<ToolCall>) -> Self {
        Self::Assistant {
            content,
            tool_calls,
        }
    }

    pub fn tool_result(tool_call_id: impl Into<String>, content: impl Into<String>) -> Self {
        Self::Tool {
            tool_call_id: tool_call_id.into(),
            content: content.into(),
        }
    }

    /// 转换为请求体中的消息 JSON。
    pub fn to_json(&self) -> Value {
        match self {
            Self::System { content } => json!({ "role": "system", "content": content }),
            Self::User { content } => json!({ "role": "user", "content": content }),
            Self::Assistant {
                content,
                tool_calls,
            } => {
                let mut value = json!({
                    "role": "assistant",
                    "content": content.clone().map(Value::String).unwrap_or(Value::Null),
                });
                if !tool_calls.is_empty() {
                    value["tool_calls"] = Value::Array(
                        tool_calls.iter().map(ToolCall::to_api_json).collect(),
                    );
                }
                value
            }
            Self::Tool {
                tool_call_id,
                content,
            } => json!({
                "role": "tool",
                "tool_call_id": tool_call_id,
                "content": content,
            }),
        }
    }
}

impl Serialize for ChatMessage {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.to_json().serialize(serializer)
    }
}

/// 模型一次响应的解析结果。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChatResponse {
    pub content: Option<String>,
    pub tool_calls: Vec<ToolCall>,
}

impl ChatResponse {
    pub fn text(content: impl Into<String>) -> Self {
        Self {
            content: Some(content.into()),
            tool_calls: Vec::new(),
        }
    }

    pub fn with_tool_calls(tool_calls: Vec<ToolCall>) -> Self {
        Self {
            content: None,
            tool_calls,
        }
    }
}

/// 可替换的模型客户端接口，控制器只依赖该 trait。
pub trait ChatModel: Send + Sync {
    fn complete(
        &self,
        config: &LlmConfig,
        messages: &[ChatMessage],
        tools: &[Value],
    ) -> Result<ChatResponse, String>;
}

/// 基于 ureq + rustls(ring) 的 OpenAI 兼容客户端。
#[derive(Debug, Clone, Copy, Default)]
pub struct OpenAiClient;

impl OpenAiClient {
    pub fn new() -> Self {
        Self
    }

    pub fn complete_chat(
        &self,
        config: &LlmConfig,
        messages: &[ChatMessage],
        tools: &[Value],
    ) -> Result<ChatResponse, String> {
        chat_completion(config, messages, tools)
    }
}

impl ChatModel for OpenAiClient {
    fn complete(
        &self,
        config: &LlmConfig,
        messages: &[ChatMessage],
        tools: &[Value],
    ) -> Result<ChatResponse, String> {
        chat_completion(config, messages, tools)
    }
}

fn truncate_snippet(body: &str, limit: usize) -> String {
    let trimmed = body.trim();
    if trimmed.chars().count() <= limit {
        return trimmed.to_string();
    }
    let mut snippet: String = trimmed.chars().take(limit.saturating_sub(1)).collect();
    snippet.push('…');
    snippet
}

/// 解析 Chat Completions 响应 JSON 文本。
pub fn parse_chat_response(body: &str) -> Result<ChatResponse, String> {
    let value: Value = serde_json::from_str(body).map_err(|error| {
        let snippet = truncate_snippet(body, ERROR_BODY_LIMIT);
        if snippet.is_empty() {
            format!("LLM 响应不是合法 JSON：{error}")
        } else {
            format!("LLM 响应不是合法 JSON：{error}（响应：{snippet}）")
        }
    })?;
    let choice = value
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|choices| choices.first())
        .ok_or_else(|| "LLM 响应缺少 choices[0]".to_string())?;
    let message = choice
        .get("message")
        .ok_or_else(|| "LLM 响应缺少 choices[0].message".to_string())?;
    let content = match message.get("content") {
        None | Some(Value::Null) => None,
        Some(Value::String(text)) => Some(text.clone()),
        Some(other) => {
            return Err(format!(
                "LLM 响应 choices[0].message.content 类型无效：{other}"
            ));
        }
    };
    let mut tool_calls = Vec::new();
    match message.get("tool_calls") {
        None | Some(Value::Null) => {}
        Some(Value::Array(items)) => {
            for item in items {
                tool_calls.push(ToolCall::parse(item)?);
            }
        }
        Some(other) => {
            return Err(format!(
                "LLM 响应 choices[0].message.tool_calls 类型无效：{other}"
            ));
        }
    }
    Ok(ChatResponse {
        content,
        tool_calls,
    })
}

/// 发起一次 Chat Completions 请求。
pub fn chat_completion(
    config: &LlmConfig,
    messages: &[ChatMessage],
    tools: &[Value],
) -> Result<ChatResponse, String> {
    if !config.is_configured() {
        return Err(
            "未配置 LLM API Key：请在设置中填写 API Key，或设置环境变量 RUSTPS_LLM_API_KEY"
                .to_string(),
        );
    }
    let url = format!("{}/chat/completions", config.base_url.trim_end_matches('/'));
    let body = json!({
        "model": config.model,
        "messages": messages.iter().map(ChatMessage::to_json).collect::<Vec<_>>(),
        "tools": tools,
        "tool_choice": "auto",
    });
    let body_text =
        serde_json::to_string(&body).map_err(|error| format!("构造 LLM 请求失败：{error}"))?;

    let agent = ureq::AgentBuilder::new().timeout(REQUEST_TIMEOUT).build();
    let response = agent
        .post(&url)
        .set("Authorization", &format!("Bearer {}", config.api_key))
        .set("Content-Type", "application/json")
        .send_string(&body_text);

    let response = match response {
        Ok(response) => response,
        Err(ureq::Error::Status(code, response)) => {
            let body = response.into_string().unwrap_or_default();
            let snippet = truncate_snippet(&body, ERROR_BODY_LIMIT);
            return Err(if snippet.is_empty() {
                format!("LLM 请求失败：HTTP 状态码 {code}")
            } else {
                format!("LLM 请求失败：HTTP 状态码 {code}，响应：{snippet}")
            });
        }
        Err(ureq::Error::Transport(error)) => {
            return Err(format!("LLM 网络请求失败：{error}"));
        }
    };

    let status = response.status();
    let response_body = response
        .into_string()
        .map_err(|error| format!("读取 LLM 响应失败：{error}"))?;
    if !(200..300).contains(&status) {
        let snippet = truncate_snippet(&response_body, ERROR_BODY_LIMIT);
        return Err(if snippet.is_empty() {
            format!("LLM 请求失败：HTTP 状态码 {status}")
        } else {
            format!("LLM 请求失败：HTTP 状态码 {status}，响应：{snippet}")
        });
    }
    parse_chat_response(&response_body)
}

/// 解析 GET /models 响应：`{"data":[{"id":"..."}, ...]}` → id 列表（保持顺序；跳过非字符串或空 id）。
pub fn parse_models_response(body: &str) -> Result<Vec<String>, String> {
    let value: Value = serde_json::from_str(body).map_err(|error| {
        let snippet = truncate_snippet(body, ERROR_BODY_LIMIT);
        if snippet.is_empty() {
            format!("模型列表响应不是合法 JSON：{error}")
        } else {
            format!("模型列表响应不是合法 JSON：{error}（响应：{snippet}）")
        }
    })?;
    let data = value
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| "模型列表响应缺少 data 数组".to_string())?;
    let mut models = Vec::new();
    for item in data {
        let Some(id) = item.get("id").and_then(Value::as_str) else {
            continue;
        };
        if id.is_empty() {
            continue;
        }
        models.push(id.to_string());
    }
    Ok(models)
}

/// 拉取 OpenAI 兼容 `GET {base_url}/models` 返回的模型 id 列表。
pub fn list_models(config: &LlmConfig) -> Result<Vec<String>, String> {
    if !config.is_configured() {
        return Err(
            "未配置 LLM API Key：请在设置中填写 API Key，或设置环境变量 RUSTPS_LLM_API_KEY"
                .to_string(),
        );
    }
    let url = format!("{}/models", config.base_url.trim_end_matches('/'));
    let agent = ureq::AgentBuilder::new().timeout(REQUEST_TIMEOUT).build();
    let response = agent
        .get(&url)
        .set("Authorization", &format!("Bearer {}", config.api_key))
        .call();
    let response = match response {
        Ok(response) => response,
        Err(ureq::Error::Status(code, response)) => {
            let body = response.into_string().unwrap_or_default();
            let snippet = truncate_snippet(&body, ERROR_BODY_LIMIT);
            return Err(if snippet.is_empty() {
                format!("获取模型列表失败：HTTP 状态码 {code}")
            } else {
                format!("获取模型列表失败：HTTP 状态码 {code}，响应：{snippet}")
            });
        }
        Err(ureq::Error::Transport(error)) => {
            return Err(format!("获取模型列表网络请求失败：{error}"));
        }
    };
    let status = response.status();
    let response_body = response
        .into_string()
        .map_err(|error| format!("获取模型列表网络请求失败：{error}"))?;
    if !(200..300).contains(&status) {
        let snippet = truncate_snippet(&response_body, ERROR_BODY_LIMIT);
        return Err(if snippet.is_empty() {
            format!("获取模型列表失败：HTTP 状态码 {status}")
        } else {
            format!("获取模型列表失败：HTTP 状态码 {status}，响应：{snippet}")
        });
    }
    parse_models_response(&response_body)
}
