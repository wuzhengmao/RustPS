//! 对话会话模型、UI / LLM 消息转换与 `sessions.json` 持久化。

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

/// 单个对话会话。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ChatSession {
    pub id: String,
    pub title: String,
    pub messages: Vec<SessionMessage>,
}

/// 持久化到 `sessions.json` 的会话集合与当前会话 id。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatSessions {
    pub sessions: Vec<ChatSession>,
    pub active_id: Option<String>,
}

impl Default for ChatSessions {
    fn default() -> Self {
        Self {
            sessions: vec![ChatSession {
                id: "session-1".to_string(),
                title: "新会话".to_string(),
                messages: Vec::new(),
            }],
            active_id: Some("session-1".to_string()),
        }
    }
}

impl ChatSessions {
    pub fn active(&self) -> Option<&ChatSession> {
        if let Some(id) = self.active_id.as_deref() {
            if let Some(session) = self.sessions.iter().find(|session| session.id == id) {
                return Some(session);
            }
        }
        self.sessions.first()
    }

    pub fn active_id(&self) -> Option<&str> {
        self.active_id.as_deref()
    }

    /// 切换当前会话；未知 id 返回 false 且不改变状态。
    pub fn set_active(&mut self, id: &str) -> bool {
        if self.sessions.iter().any(|session| session.id == id) {
            self.active_id = Some(id.to_string());
            true
        } else {
            false
        }
    }

    /// 追加一个使用最小未占用 `session-<n>` id 的新会话并设为当前会话。
    pub fn new_session(&mut self) -> String {
        let mut index = 1_u32;
        let id = loop {
            let candidate = format!("session-{index}");
            if !self.sessions.iter().any(|session| session.id == candidate) {
                break candidate;
            }
            index += 1;
        };
        self.sessions.push(ChatSession {
            id: id.clone(),
            title: "新会话".to_string(),
            messages: Vec::new(),
        });
        self.active_id = Some(id.clone());
        id
    }

    /// 按 id 替换已有会话，否则追加。
    pub fn upsert(&mut self, session: ChatSession) {
        if let Some(existing) = self
            .sessions
            .iter_mut()
            .find(|existing| existing.id == session.id)
        {
            *existing = session;
        } else {
            self.sessions.push(session);
        }
    }

    /// 删除指定会话；删空后补默认会话，删除当前会话时回退到第一个会话。
    pub fn remove(&mut self, id: &str) -> bool {
        let Some(position) = self.sessions.iter().position(|session| session.id == id) else {
            return false;
        };
        let removed_active = self
            .active()
            .is_some_and(|session| session.id == id);
        self.sessions.remove(position);
        if self.sessions.is_empty() {
            *self = Self::default();
            return true;
        }
        if removed_active {
            self.active_id = self.sessions.first().map(|session| session.id.clone());
        }
        true
    }

    /// 重命名指定会话；trim 后为空拒绝并返回 false。
    pub fn rename(&mut self, id: &str, title: &str) -> bool {
        let trimmed = title.trim();
        if trimmed.is_empty() {
            return false;
        }
        let Some(session) = self.sessions.iter_mut().find(|session| session.id == id) else {
            return false;
        };
        session.title = trimmed.to_string();
        true
    }

    /// 保证至少存在一个会话，且 active_id 指向存在的会话。
    pub fn normalize(&mut self) {
        if self.sessions.is_empty() {
            *self = Self::default();
            return;
        }
        let valid = self
            .active_id
            .as_deref()
            .is_some_and(|id| self.sessions.iter().any(|session| session.id == id));
        if !valid {
            self.active_id = self.sessions.first().map(|session| session.id.clone());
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

/// 把会话消息还原为对话面板消息。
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
            SessionRole::Assistant => {
                Some(LlmChatMessage::assistant_text(message.content.clone()))
            }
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

/// 从指定路径加载会话；文件缺失或 JSON 非法时返回默认单会话。
pub fn load_chat_sessions_from(path: &Path) -> ChatSessions {
    let mut sessions = fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<ChatSessions>(&text).ok())
        .unwrap_or_default();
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
