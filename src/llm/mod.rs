//! LLM 模块：OpenAI 兼容 Chat Completions 客户端与不依赖 GPUI 的对话控制器。

pub mod client;
pub mod context;
pub mod controller;

pub use client::{
    CANCELED_MESSAGE, ChatMessage, ChatModel, ChatResponse, OpenAiClient, SseAccumulator,
    ToolCall, chat_completion, chat_completion_stream, list_models, parse_chat_response,
    parse_models_response, parse_sse_response, sse_data_payload,
};
pub use context::{
    MAX_HISTORY_CHARS, MAX_TOOL_RESULT_CHARS, TOOL_RESULT_HEAD_CHARS, TOOL_RESULT_TAIL_CHARS,
    compact_tool_result, estimate_history_chars, estimate_message_chars, trim_history,
};
pub use controller::{
    ChatController, ExecutedStep, MAX_MODEL_REQUESTS, SessionToolExecutor, SYSTEM_PROMPT,
    ToolExecutor,
};
