//! LLM 模块：OpenAI 兼容 Chat Completions 客户端与不依赖 GPUI 的对话控制器。

pub mod client;
pub mod controller;

pub use client::{
    CANCELED_MESSAGE, ChatMessage, ChatModel, ChatResponse, OpenAiClient, SseAccumulator,
    ToolCall, chat_completion, chat_completion_stream, list_models, parse_chat_response,
    parse_models_response, parse_sse_response, sse_data_payload,
};
pub use controller::{
    ChatController, ExecutedStep, MAX_MODEL_REQUESTS, SessionToolExecutor, SYSTEM_PROMPT,
    ToolExecutor,
};
