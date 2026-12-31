//! LLM 模块：OpenAI 兼容 Chat Completions 客户端与不依赖 GPUI 的对话控制器。

pub mod client;
pub mod controller;

pub use client::{
    ChatMessage, ChatModel, ChatResponse, OpenAiClient, ToolCall, chat_completion, list_models,
    parse_chat_response, parse_models_response,
};
pub use controller::{
    ChatController, ExecutedStep, MAX_MODEL_REQUESTS, SessionToolExecutor, SYSTEM_PROMPT,
    ToolExecutor,
};
