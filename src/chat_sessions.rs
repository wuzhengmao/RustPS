//! 对话会话模型、UI / LLM 消息转换与 `sessions.json` 持久化。
//!
//! v0.1.2 起会话以图片路径为键（空串表示未打开图片），移除手动多会话管理。

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::llm::client::ChatMessage as LlmChatMessage;
use crate::llm::controller::ExecutedStep;
use crate::settings::SettingsPlatform;
use crate::ui::chat::{ChatMessage as UiChatMessage, ChatRole};

/// 会话消息的发送方角色（序列化为小写）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SessionRole {
    #[default]
    User,
    Assistant,
    System,
}

/// 会话消息中记录的一次工具调用。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SessionStep {
    pub tool: String,
    pub arguments: Value,
    pub ok: bool,
    pub error: Option<String>,
}

impl From<&ExecutedStep> for SessionStep {
    fn from(step: &ExecutedStep) -> Self {
        Self {
            tool: step.tool.clone(),
            arguments: step.arguments.clone(),
            ok: step.ok,
            error: step.error.clone(),
        }
    }
}

impl From<&SessionStep> for ExecutedStep {
    fn from(step: &SessionStep) -> Self {
        Self {
            tool: step.tool.clone(),
            arguments: step.arguments.clone(),
            ok: step.ok,
            error: step.error.clone(),
        }
    }
}

/// 持久化的单条会话消息。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SessionMessage {
    pub role: SessionRole,
    pub content: String,
    pub steps: Vec<SessionStep>,
}

/// 单个对话会话（以图片路径为键）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ChatSession {
    pub image_path: String,
    pub title: String,
    pub messages: Vec<SessionMessage>,
}

/// 持久化到 `sessions.json` 的会话集合。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ChatSessions {
    pub sessions: Vec<ChatSession>,
}

impl ChatSessions {
    /// 按图片路径查找会话。
    pub fn session_for(&self, image_path: &str) -> Option<&ChatSession> {
        self.sessions
            .iter()
            .find(|session| session.image_path == image_path)
    }

    /// 按图片路径查找可变会话。
    pub fn session_for_mut(&mut self, image_path: &str) -> Option<&mut ChatSession> {
        self.sessions
            .iter_mut()
            .find(|session| session.image_path == image_path)
    }

    /// 返回指定图片路径的会话；不存在时追加一个空会话。
    pub fn ensure_session(&mut self, image_path: &str) -> &mut ChatSession {
        if let Some(position) = self
            .sessions
            .iter()
            .position(|session| session.image_path == image_path)
        {
            return &mut self.sessions[position];
        }
        self.sessions.push(ChatSession {
            image_path: image_path.to_string(),
            title: "新会话".to_string(),
            messages: Vec::new(),
        });
        self.sessions.last_mut().expect("刚追加的会话必然存在")
    }

    /// 按图片路径替换已有会话，否则追加。
    pub fn upsert(&mut self, session: ChatSession) {
        if let Some(existing) = self
            .sessions
            .iter_mut()
            .find(|existing| existing.image_path == session.image_path)
        {
            *existing = session;
        } else {
            self.sessions.push(session);
        }
    }

    /// 删除指定图片路径的会话。
    pub fn remove(&mut self, image_path: &str) -> bool {
        let Some(position) = self
            .sessions
            .iter()
            .position(|session| session.image_path == image_path)
        else {
            return false;
        };
        self.sessions.remove(position);
        true
    }

    /// 按图片路径去重（保留第一条），空标题改为「新会话」。
    pub fn normalize(&mut self) {
        let mut seen = HashSet::new();
        self.sessions
            .retain(|session| seen.insert(session.image_path.clone()));
        for session in &mut self.sessions {
            if session.title.trim().is_empty() {
                session.title = "新会话".to_string();
            }
        }
    }

    /// 由首条消息生成会话标题：trim 后取前 20 个字符，超出加「…」；空文本为「新会话」。
    pub fn auto_title(text: &str) -> String {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return "新会话".to_string();
        }
        let mut chars = trimmed.chars();
        let prefix: String = chars.by_ref().take(20).collect();
        if chars.next().is_some() {
            format!("{prefix}…")
        } else {
            prefix
        }
    }
}

/// 把对话面板消息转换为可持久化的会话消息。
pub fn session_messages_from_chat(messages: &[UiChatMessage]) -> Vec<SessionMessage> {
    messages
        .iter()
        .map(|message| SessionMessage {
            role: match message.role {
                ChatRole::User => SessionRole::User,
                ChatRole::Assistant => SessionRole::Assistant,
                ChatRole::System => SessionRole::System,
            },
            content: message.content.clone(),
            steps: message.steps.iter().map(SessionStep::from).collect(),
        })
        .collect()
}

/// 把会话消息还原为对话面板消息（推理文本不持久化，还原时为空）。
pub fn chat_messages_from_session(messages: &[SessionMessage]) -> Vec<UiChatMessage> {
    messages
        .iter()
        .map(|message| UiChatMessage {
            role: match message.role {
                SessionRole::User => ChatRole::User,
                SessionRole::Assistant => ChatRole::Assistant,
                SessionRole::System => ChatRole::System,
            },
            content: message.content.clone(),
            steps: message.steps.iter().map(ExecutedStep::from).collect(),
            reasoning: None,
        })
        .collect()
}

/// 由会话消息重建控制器历史：跳过系统消息，只重放用户与助手文本，不重放工具步骤。
pub fn llm_history_from_session(messages: &[SessionMessage]) -> Vec<LlmChatMessage> {
    messages
        .iter()
        .filter_map(|message| match message.role {
            SessionRole::System => None,
            SessionRole::User => Some(LlmChatMessage::user(message.content.clone())),
            SessionRole::Assistant => Some(LlmChatMessage::assistant_text(message.content.clone())),
        })
        .collect()
}

/// 计算 `sessions.json` 路径：与 `settings.json` 同目录。
pub fn sessions_path_for(
    platform: SettingsPlatform,
    env: impl Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    match platform {
        SettingsPlatform::Windows => env("APPDATA")
            .filter(|value| !value.is_empty())
            .map(|value| PathBuf::from(value).join("RustPS").join("sessions.json")),
        SettingsPlatform::Other => {
            let xdg_config_home = env("XDG_CONFIG_HOME")
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .map(|path| path.join("rustps"));
            if let Some(dir) = xdg_config_home {
                return Some(dir.join("sessions.json"));
            }
            env("HOME").filter(|value| !value.is_empty()).map(|value| {
                PathBuf::from(value)
                    .join(".config")
                    .join("rustps")
                    .join("sessions.json")
            })
        }
    }
}

fn current_platform() -> SettingsPlatform {
    #[cfg(target_os = "windows")]
    {
        SettingsPlatform::Windows
    }
    #[cfg(not(target_os = "windows"))]
    {
        SettingsPlatform::Other
    }
}

/// 顶层含 `active_id`，或顶层数组任一项含 `id` 而不含 `image_path`，视为旧格式。
fn is_legacy_sessions(value: &Value) -> bool {
    let Some(object) = value.as_object() else {
        return false;
    };
    if object.contains_key("active_id") {
        return true;
    }
    object
        .get("sessions")
        .and_then(Value::as_array)
        .is_some_and(|sessions| {
            sessions.iter().any(|session| {
                session
                    .as_object()
                    .is_some_and(|item| item.contains_key("id") && !item.contains_key("image_path"))
            })
        })
}

/// 旧格式迁移：只保留原当前会话（找不到 active_id 时取第一条），映射到空路径键。
fn migrate_legacy_sessions(value: &Value) -> ChatSessions {
    let Some(object) = value.as_object() else {
        return ChatSessions::default();
    };
    let sessions = object
        .get("sessions")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if sessions.is_empty() {
        return ChatSessions::default();
    }
    let active_id = object.get("active_id").and_then(Value::as_str);
    let chosen = active_id
        .and_then(|id| {
            sessions
                .iter()
                .find(|item| item.get("id").and_then(Value::as_str) == Some(id))
        })
        .or_else(|| sessions.first());
    let Some(chosen) = chosen else {
        return ChatSessions::default();
    };
    let title = chosen
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let title = if title.trim().is_empty() {
        "新会话".to_string()
    } else {
        title
    };
    let messages = chosen
        .get("messages")
        .cloned()
        .and_then(|messages| serde_json::from_value::<Vec<SessionMessage>>(messages).ok())
        .unwrap_or_default();
    let mut migrated = ChatSessions {
        sessions: vec![ChatSession {
            image_path: String::new(),
            title,
            messages,
        }],
    };
    migrated.normalize();
    migrated
}

/// 从指定路径加载会话；文件缺失、非法或空文件时返回空会话集合；旧格式自动迁移。
pub fn load_chat_sessions_from(path: &Path) -> ChatSessions {
    let Ok(text) = fs::read_to_string(path) else {
        return ChatSessions::default();
    };
    let Ok(value) = serde_json::from_str::<Value>(&text) else {
        return ChatSessions::default();
    };
    if is_legacy_sessions(&value) {
        return migrate_legacy_sessions(&value);
    }
    let mut sessions = serde_json::from_value::<ChatSessions>(value).unwrap_or_default();
    sessions.normalize();
    sessions
}

/// 从平台默认配置目录加载会话。
pub fn load_chat_sessions() -> ChatSessions {
    sessions_path_for(current_platform(), |key| std::env::var_os(key))
        .map(|path| load_chat_sessions_from(&path))
        .unwrap_or_default()
}

/// 以格式化 JSON 保存会话到指定路径，自动创建父目录。
pub fn save_chat_sessions_to(path: &Path, sessions: &ChatSessions) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(sessions).map_err(io::Error::other)?;
    fs::write(path, json)
}

/// 保存会话到平台默认配置目录。
pub fn save_chat_sessions(sessions: &ChatSessions) -> io::Result<()> {
    let path = sessions_path_for(current_platform(), |key| std::env::var_os(key))
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "sessions directory unavailable"))?;
    save_chat_sessions_to(&path, sessions)
}
