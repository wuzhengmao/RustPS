//! OpenAI 兼容 Chat Completions HTTP 客户端，支持 tools / tool_calls 与 SSE 流式响应。

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};

use crate::settings::LlmConfig;

/// 单次模型请求超时时间（60 秒）。
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);
/// 错误信息中响应正文的最大截断字符数。
pub const ERROR_BODY_LIMIT: usize = 300;
/// 生成被用户取消时返回的错误文案。
pub const CANCELED_MESSAGE: &str = "已取消生成";

/// 未配置 API Key 时的错误文案（流式与非流式共用）。
fn unconfigured_message() -> String {
    "未配置 LLM API Key：请在设置中填写 API Key，或设置环境变量 RUSTPS_LLM_API_KEY".to_string()
}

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
    System {
        content: String,
    },
    User {
        content: String,
    },
    UserWithImage {
        content: String,
        image_url: String,
    },
    Assistant {
        content: Option<String>,
        tool_calls: Vec<ToolCall>,
    },
    Tool {
        tool_call_id: String,
        content: String,
    },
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

    pub fn user_with_image(content: impl Into<String>, image_url: impl Into<String>) -> Self {
        Self::UserWithImage {
            content: content.into(),
            image_url: image_url.into(),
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
            Self::UserWithImage { content, image_url } => json!({
                "role": "user",
                "content": [
                    { "type": "text", "text": content },
                    { "type": "image_url", "image_url": { "url": image_url } },
                ],
            }),
            Self::Assistant {
                content,
                tool_calls,
            } => {
                let mut value = json!({
                    "role": "assistant",
                    "content": content.clone().map(Value::String).unwrap_or(Value::Null),
                });
                if !tool_calls.is_empty() {
                    value["tool_calls"] =
                        Value::Array(tool_calls.iter().map(ToolCall::to_api_json).collect());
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
    /// 推理（思考）文本：仅部分网关在 `reasoning_content` / `reasoning` 字段返回。
    pub reasoning: Option<String>,
}

impl ChatResponse {
    pub fn text(content: impl Into<String>) -> Self {
        Self {
            content: Some(content.into()),
            tool_calls: Vec::new(),
            reasoning: None,
        }
    }

    pub fn with_tool_calls(tool_calls: Vec<ToolCall>) -> Self {
        Self {
            content: None,
            tool_calls,
            reasoning: None,
        }
    }

    /// 带推理文本的纯文本响应。
    pub fn with_reasoning(content: impl Into<String>, reasoning: impl Into<String>) -> Self {
        Self {
            content: Some(content.into()),
            tool_calls: Vec::new(),
            reasoning: Some(reasoning.into()),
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

    /// 流式补全；默认实现忽略增量回调，检查取消后回退到非流式的 `complete`。
    fn complete_stream(
        &self,
        config: &LlmConfig,
        messages: &[ChatMessage],
        tools: &[Value],
        on_delta: &mut dyn FnMut(&str),
        should_cancel: &dyn Fn() -> bool,
    ) -> Result<ChatResponse, String> {
        let _ = on_delta;
        if should_cancel() {
            return Err(CANCELED_MESSAGE.to_string());
        }
        self.complete(config, messages, tools)
    }

    /// 带推理增量回调的流式补全；默认实现回落到 `complete_stream`（不上报推理）。
    fn complete_stream_with_reasoning(
        &self,
        config: &LlmConfig,
        messages: &[ChatMessage],
        tools: &[Value],
        on_delta: &mut dyn FnMut(&str),
        on_reasoning: &mut dyn FnMut(&str),
        should_cancel: &dyn Fn() -> bool,
    ) -> Result<ChatResponse, String> {
        let _ = on_reasoning;
        self.complete_stream(config, messages, tools, on_delta, should_cancel)
    }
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

    fn complete_stream(
        &self,
        config: &LlmConfig,
        messages: &[ChatMessage],
        tools: &[Value],
        on_delta: &mut dyn FnMut(&str),
        should_cancel: &dyn Fn() -> bool,
    ) -> Result<ChatResponse, String> {
        chat_completion_stream(config, messages, tools, on_delta, should_cancel)
    }

    fn complete_stream_with_reasoning(
        &self,
        config: &LlmConfig,
        messages: &[ChatMessage],
        tools: &[Value],
        on_delta: &mut dyn FnMut(&str),
        on_reasoning: &mut dyn FnMut(&str),
        should_cancel: &dyn Fn() -> bool,
    ) -> Result<ChatResponse, String> {
        chat_completion_stream_with_reasoning(
            config,
            messages,
            tools,
            on_delta,
            on_reasoning,
            should_cancel,
        )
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

/// 从消息对象中取出推理文本（兼容 `reasoning_content` 与 `reasoning` 两种字段名）。
fn parse_reasoning(message: &Value) -> Option<String> {
    ["reasoning_content", "reasoning"]
        .iter()
        .filter_map(|key| message.get(*key).and_then(Value::as_str))
        .find(|text| !text.is_empty())
        .map(str::to_string)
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
        reasoning: parse_reasoning(message),
    })
}

/// 发起一次 Chat Completions 请求。
pub fn chat_completion(
    config: &LlmConfig,
    messages: &[ChatMessage],
    tools: &[Value],
) -> Result<ChatResponse, String> {
    if !config.is_configured() {
        return Err(unconfigured_message());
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

/// 从一行 SSE 文本中取出 `data:` 载荷；非 data 行返回 `None`。
pub fn sse_data_payload(line: &str) -> Option<&str> {
    let trimmed = line.trim_end_matches(['\r', '\n']).trim();
    trimmed.strip_prefix("data:").map(str::trim)
}

/// 增量累积 SSE 流式响应：文本片段、推理片段与工具调用分片。
#[derive(Debug, Default)]
pub struct SseAccumulator {
    content: String,
    reasoning: String,
    tool_calls: BTreeMap<usize, ToolCall>,
    saw_choice: bool,
    finish_reason: Option<String>,
    done: bool,
}

impl SseAccumulator {
    pub fn new() -> Self {
        Self::default()
    }

    /// 处理一行 SSE 文本；文本增量会立即通过 `on_delta` 回调。
    pub fn push_line(&mut self, line: &str, on_delta: &mut dyn FnMut(&str)) -> Result<(), String> {
        self.push_line_with_reasoning(line, on_delta, &mut |_| {})
    }

    /// 处理一行 SSE 文本；文本与推理增量分别经 `on_delta` / `on_reasoning` 回调。
    pub fn push_line_with_reasoning(
        &mut self,
        line: &str,
        on_delta: &mut dyn FnMut(&str),
        on_reasoning: &mut dyn FnMut(&str),
    ) -> Result<(), String> {
        if self.done {
            return Ok(());
        }
        let Some(payload) = sse_data_payload(line) else {
            return Ok(());
        };
        if payload.is_empty() {
            return Ok(());
        }
        if payload == "[DONE]" {
            self.done = true;
            return Ok(());
        }
        let value: Value = serde_json::from_str(payload)
            .map_err(|error| format!("SSE 行不是合法 JSON：{error}"))?;
        // 服务端错误帧：部分网关以 200 + `data: {"error":{...}}` 返回真实错误。
        if let Some(error) = value.get("error") {
            let summary = error
                .get("message")
                .and_then(Value::as_str)
                .or_else(|| error.as_str())
                .unwrap_or(payload);
            return Err(format!(
                "LLM 流式响应错误：{}",
                truncate_snippet(summary, 200)
            ));
        }
        // 用量/保活控制帧：usage-only 帧的 `choices` 为空数组，部分网关保活帧为 `null`。
        let choices_value = value.get("choices");
        if matches!(choices_value, Some(Value::Null))
            || matches!(choices_value, Some(Value::Array(items)) if items.is_empty())
        {
            return Ok(());
        }
        let choice = choices_value
            .and_then(Value::as_array)
            .and_then(|choices| choices.first())
            .filter(|choice| choice.is_object())
            .ok_or_else(|| "SSE 响应缺少 choices[0]".to_string())?;
        self.saw_choice = true;

        if let Some(reason) = choice.get("finish_reason").and_then(Value::as_str) {
            self.finish_reason = Some(reason.to_string());
        }

        if let Some(delta) = choice.get("delta") {
            if let Some(content) = delta.get("content").and_then(Value::as_str) {
                if !content.is_empty() {
                    self.content.push_str(content);
                    on_delta(content);
                }
            }
            if let Some(reasoning) = parse_reasoning(delta) {
                self.reasoning.push_str(&reasoning);
                on_reasoning(&reasoning);
            }
            if let Some(calls) = delta.get("tool_calls").and_then(Value::as_array) {
                for item in calls {
                    let index = item.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                    let entry = self.tool_calls.entry(index).or_insert_with(|| ToolCall {
                        id: String::new(),
                        name: String::new(),
                        arguments: String::new(),
                    });
                    if let Some(id) = item.get("id").and_then(Value::as_str) {
                        entry.id.push_str(id);
                    }
                    if let Some(function) = item.get("function") {
                        if let Some(name) = function.get("name").and_then(Value::as_str) {
                            entry.name.push_str(name);
                        }
                        if let Some(arguments) = function.get("arguments").and_then(Value::as_str) {
                            entry.arguments.push_str(arguments);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    pub fn is_done(&self) -> bool {
        self.done
    }

    /// 最近一次记录到的 finish_reason。
    pub fn finish_reason(&self) -> Option<&str> {
        self.finish_reason.as_deref()
    }

    /// 结束累积，返回拼接后的完整响应。
    pub fn finish(self) -> Result<ChatResponse, String> {
        if !self.saw_choice {
            return Err("流式响应为空".to_string());
        }
        let content = if self.content.is_empty() {
            None
        } else {
            Some(self.content)
        };
        let reasoning = if self.reasoning.is_empty() {
            None
        } else {
            Some(self.reasoning)
        };
        let tool_calls = self.tool_calls.into_values().collect();
        Ok(ChatResponse {
            content,
            tool_calls,
            reasoning,
        })
    }
}

/// 解析完整 SSE 响应文本：逐行喂入累积器，遇到 `[DONE]` 即停止。
pub fn parse_sse_response(
    body: &str,
    on_delta: &mut dyn FnMut(&str),
) -> Result<ChatResponse, String> {
    let mut accumulator = SseAccumulator::new();
    for line in body.lines() {
        accumulator.push_line(line, on_delta)?;
        if accumulator.is_done() {
            break;
        }
    }
    accumulator.finish()
}

/// 发起一次流式 Chat Completions 请求（请求体带 `"stream": true`）。
pub fn chat_completion_stream(
    config: &LlmConfig,
    messages: &[ChatMessage],
    tools: &[Value],
    on_delta: &mut dyn FnMut(&str),
    should_cancel: &dyn Fn() -> bool,
) -> Result<ChatResponse, String> {
    chat_completion_stream_with_reasoning(
        config,
        messages,
        tools,
        on_delta,
        &mut |_| {},
        should_cancel,
    )
}

/// 发起一次流式请求，文本与推理增量分别经 `on_delta` / `on_reasoning` 回调。
pub fn chat_completion_stream_with_reasoning(
    config: &LlmConfig,
    messages: &[ChatMessage],
    tools: &[Value],
    on_delta: &mut dyn FnMut(&str),
    on_reasoning: &mut dyn FnMut(&str),
    should_cancel: &dyn Fn() -> bool,
) -> Result<ChatResponse, String> {
    if should_cancel() {
        return Err(CANCELED_MESSAGE.to_string());
    }
    if !config.is_configured() {
        return Err(unconfigured_message());
    }
    let url = format!("{}/chat/completions", config.base_url.trim_end_matches('/'));
    let body = json!({
        "model": config.model,
        "messages": messages.iter().map(ChatMessage::to_json).collect::<Vec<_>>(),
        "tools": tools,
        "tool_choice": "auto",
        "stream": true,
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
    if !(200..300).contains(&status) {
        let body = response.into_string().unwrap_or_default();
        let snippet = truncate_snippet(&body, ERROR_BODY_LIMIT);
        return Err(if snippet.is_empty() {
            format!("LLM 请求失败：HTTP 状态码 {status}")
        } else {
            format!("LLM 请求失败：HTTP 状态码 {status}，响应：{snippet}")
        });
    }

    let reader = response.into_reader();
    let mut lines = BufReader::new(reader).lines();
    let mut accumulator = SseAccumulator::new();
    loop {
        if should_cancel() {
            return Err(CANCELED_MESSAGE.to_string());
        }
        let line = match lines.next() {
            Some(Ok(line)) => line,
            Some(Err(error)) => return Err(format!("LLM 响应读取失败：{error}")),
            None => break,
        };
        accumulator.push_line_with_reasoning(&line, on_delta, on_reasoning)?;
        if should_cancel() {
            return Err(CANCELED_MESSAGE.to_string());
        }
        if accumulator.is_done() {
            break;
        }
    }
    accumulator.finish()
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
        return Err(unconfigured_message());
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
