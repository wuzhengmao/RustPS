//! LLM 模块：OpenAI 兼容 Chat Completions 客户端与不依赖 GPUI 的对话控制器。

pub mod client;
pub mod context;
pub mod controller;
pub mod memory;
pub mod skills;
pub mod vision;

pub use client::{
    CANCELED_MESSAGE, ChatMessage, ChatModel, ChatResponse, OpenAiClient, SseAccumulator,
    ToolCall, chat_completion, chat_completion_stream, list_models, parse_chat_response,
    parse_models_response, parse_sse_response, sse_data_payload,
};
pub use context::{
    COMPACT_SYSTEM_PROMPT, COMPACT_TARGET_CHARS, MAX_HISTORY_CHARS, MAX_TOOL_RESULT_CHARS,
    SUMMARY_MAX_CHARS, SUMMARY_PREFIX, TOOL_RESULT_HEAD_CHARS, TOOL_RESULT_TAIL_CHARS,
    clamp_summary, compact_tool_result, compaction_cut_index, compaction_request,
    estimate_history_chars, estimate_message_chars, leading_system_count,
    serialize_messages_for_summary, summary_message, trim_history,
};
pub use controller::{
    ChatController, ExecutedStep, MAX_MODEL_REQUESTS, SessionToolExecutor, SYSTEM_PROMPT,
    ToolExecutor,
};
pub use memory::{
    MEMORY_PROMPT_PREFIX, load_memory, load_memory_from, memory_path_for, memory_prompt,
    normalize_memory_notes, save_memory, save_memory_to,
};
pub use skills::{
    Skill, USE_SKILL_TOOL_NAME, execute_skill_tool, find_skill, load_skills, load_skills_from,
    parse_skill, skill_tool_definitions, skills_dir, skills_index_prompt,
};
pub use vision::{
    PREVIEW_JPEG_QUALITY, PREVIEW_MAX_EDGE, PREVIEW_MEDIA_TYPE, failure_hint, preview_base64,
    preview_data_url, preview_jpeg,
};
