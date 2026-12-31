use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use rustps::chat_sessions::{
    ChatSession, ChatSessions, SessionMessage, SessionRole, SessionStep,
    chat_messages_from_session, llm_history_from_session, load_chat_sessions_from,
    save_chat_sessions_to, session_messages_from_chat, sessions_path_for,
};
use rustps::llm::{ChatMessage as LlmChatMessage, ExecutedStep};
use rustps::settings::SettingsPlatform;
use rustps::ui::chat::{ChatMessage as UiChatMessage, ChatRole, ChatState};
use serde_json::json;

fn env_from<const N: usize>(pairs: [(&str, &str); N]) -> impl Fn(&str) -> Option<OsString> {
    let map: HashMap<String, String> = pairs
        .into_iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect();
    move |key| map.get(key).map(OsString::from)
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-chat-sessions-{}-{tag}-{id}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn chat_sessions_default_has_single_active_session() {
    let sessions = ChatSessions::default();
    assert_eq!(sessions.sessions.len(), 1);
    let session = &sessions.sessions[0];
    assert_eq!(session.id, "session-1");
    assert_eq!(session.title, "新会话");
    assert!(session.messages.is_empty());
    assert_eq!(sessions.active_id, Some("session-1".to_string()));
    assert_eq!(sessions.active_id(), Some("session-1"));
    assert_eq!(sessions.active().expect("应有当前会话").id, "session-1");
}

#[test]
fn chat_sessions_new_session_uses_unique_ids() {
    let mut sessions = ChatSessions::default();
    let second = sessions.new_session();
    assert_eq!(second, "session-2");
    assert_eq!(sessions.active_id(), Some(second.as_str()));
    let third = sessions.new_session();
    assert_eq!(third, "session-3");
    assert_eq!(sessions.sessions.len(), 3);
    assert_eq!(sessions.active().unwrap().title, "新会话");
    assert_eq!(sessions.active().unwrap().messages.len(), 0);

    assert!(sessions.remove(&second));
    let reused = sessions.new_session();
    assert_eq!(reused, "session-2", "应复用最小未占用的 session-<n>");
    assert_eq!(sessions.sessions.len(), 3);
    assert_eq!(sessions.active_id(), Some("session-2"));
}

#[test]
fn chat_sessions_set_active_ignores_unknown_id() {
    let mut sessions = ChatSessions::default();
    let second = sessions.new_session();
    assert_eq!(sessions.active_id(), Some(second.as_str()));

    assert!(sessions.set_active("session-1"));
    assert_eq!(sessions.active_id(), Some("session-1"));
    assert_eq!(sessions.active().unwrap().id, "session-1");

    assert!(!sessions.set_active("session-999"));
    assert_eq!(sessions.active_id(), Some("session-1"));
    assert_eq!(sessions.active().unwrap().id, "session-1");

    let mut single = ChatSessions::default();
    assert!(!single.set_active("missing"));
    assert_eq!(single.active_id(), Some("session-1"));
    assert_eq!(single.sessions.len(), 1);
}

#[test]
fn chat_sessions_remove_active_switches_to_remaining() {
    let mut sessions = ChatSessions::default();
    let second = sessions.new_session();
    let third = sessions.new_session();
    assert_eq!(sessions.active_id(), Some(third.as_str()));

    assert!(sessions.remove(&second));
    assert_eq!(
        sessions.active_id(),
        Some(third.as_str()),
        "删除非当前会话不应改变当前会话"
    );
    assert_eq!(sessions.sessions.len(), 2);

    assert!(sessions.remove(&third));
    assert_eq!(sessions.sessions.len(), 1);
    assert_eq!(sessions.active_id(), Some("session-1"));
    assert_eq!(sessions.active().unwrap().id, "session-1");

    assert!(!sessions.remove("does-not-exist"));
    assert_eq!(sessions.sessions.len(), 1);
}

#[test]
fn chat_sessions_remove_last_session_creates_default() {
    let mut sessions = ChatSessions::default();
    assert!(sessions.remove("session-1"));
    assert_eq!(sessions.sessions.len(), 1);
    assert_eq!(sessions.sessions[0].id, "session-1");
    assert_eq!(sessions.sessions[0].title, "新会话");
    assert!(sessions.sessions[0].messages.is_empty());
    assert_eq!(sessions.active_id(), Some("session-1"));
    assert_eq!(sessions.active().unwrap().id, "session-1");
}

#[test]
fn chat_sessions_rename_trims_and_rejects_empty() {
    let mut sessions = ChatSessions::default();
    assert!(sessions.rename("session-1", "  修图对话  "));
    assert_eq!(sessions.active().unwrap().title, "修图对话");

    assert!(!sessions.rename("session-1", ""));
    assert!(!sessions.rename("session-1", "   "));
    assert_eq!(sessions.active().unwrap().title, "修图对话");

    assert!(!sessions.rename("missing", "新名字"));
    assert_eq!(sessions.sessions.len(), 1);
    assert_eq!(sessions.active().unwrap().title, "修图对话");
}

#[test]
fn chat_sessions_auto_title_truncates_to_limit() {
    assert_eq!(ChatSessions::auto_title("  把照片调亮一点  "), "把照片调亮一点");
    assert_eq!(ChatSessions::auto_title(""), "新会话");
    assert_eq!(ChatSessions::auto_title("   \t\n "), "新会话");

    let exact = "一二三四五六七八九十一二三四五六七八九十";
    assert_eq!(exact.chars().count(), 20);
    assert_eq!(ChatSessions::auto_title(exact), exact);

    let long = format!("{exact}多出来");
    let title = ChatSessions::auto_title(&long);
    assert_eq!(title.chars().count(), 21);
    assert_eq!(title, format!("{exact}…"));
}

#[test]
fn chat_sessions_save_roundtrip_preserves_messages_and_steps() {
    let dir = TempDir::new("roundtrip");
    let path = dir.path().join("nested").join("sessions.json");

    let mut sessions = ChatSessions::default();
    assert!(sessions.rename("session-1", "修图一"));
    let ok_step = SessionStep {
        tool: "adjust_exposure".to_string(),
        arguments: json!({ "ev": 0.5 }),
        ok: true,
        error: None,
    };
    let failed_step = SessionStep {
        tool: "crop".to_string(),
        arguments: json!({ "x": 0, "y": 0, "width": 10, "height": 10 }),
        ok: false,
        error: Some("裁剪区域超出图像范围".to_string()),
    };
    sessions.sessions[0].messages = vec![
        SessionMessage {
            role: SessionRole::User,
            content: "把照片调亮".to_string(),
            steps: Vec::new(),
        },
        SessionMessage {
            role: SessionRole::Assistant,
            content: "已调亮".to_string(),
            steps: vec![ok_step.clone(), failed_step.clone()],
        },
        SessionMessage {
            role: SessionRole::System,
            content: "系统提示".to_string(),
            steps: Vec::new(),
        },
    ];
    let second = sessions.new_session();
    sessions.upsert(ChatSession {
        id: second.clone(),
        title: "第二个会话".to_string(),
        messages: vec![SessionMessage {
            role: SessionRole::User,
            content: "另一段对话".to_string(),
            steps: Vec::new(),
        }],
    });

    save_chat_sessions_to(&path, &sessions).expect("保存会话");
    let raw = std::fs::read_to_string(&path).expect("读取会话文件");
    assert!(raw.contains("\"role\": \"user\""), "小写角色：{raw}");
    assert!(raw.contains('\n'), "应为格式化 JSON");

    let loaded = load_chat_sessions_from(&path);
    assert_eq!(loaded, sessions);
    assert_eq!(loaded.active_id(), Some(second.as_str()));

    let first = &loaded.sessions[0];
    assert_eq!(first.title, "修图一");
    assert_eq!(first.messages.len(), 3);
    assert_eq!(first.messages[1].steps.len(), 2);
    assert_eq!(first.messages[1].steps[0], ok_step);
    assert_eq!(first.messages[1].steps[1], failed_step);
    assert_eq!(loaded.sessions[1].messages[0].content, "另一段对话");
}

#[test]
fn chat_sessions_load_invalid_file_returns_default() {
    let dir = TempDir::new("invalid");
    let missing = dir.path().join("missing.json");
    let loaded = load_chat_sessions_from(&missing);
    assert_eq!(loaded, ChatSessions::default());

    let invalid = dir.path().join("invalid.json");
    std::fs::write(&invalid, "{not valid json").unwrap();
    assert_eq!(load_chat_sessions_from(&invalid), ChatSessions::default());

    let empty_list = dir.path().join("empty.json");
    std::fs::write(&empty_list, r#"{"sessions":[],"active_id":null}"#).unwrap();
    let loaded = load_chat_sessions_from(&empty_list);
    assert_eq!(loaded.sessions.len(), 1);
    assert_eq!(loaded.sessions[0].id, "session-1");
    assert_eq!(loaded.active_id(), Some("session-1"));

    let partial = dir.path().join("partial.json");
    std::fs::write(&partial, r#"{"sessions":[{"id":"custom"}]}"#).unwrap();
    let loaded = load_chat_sessions_from(&partial);
    assert_eq!(loaded.sessions.len(), 1);
    assert_eq!(loaded.sessions[0].id, "custom");
    assert_eq!(loaded.active_id(), Some("custom"));
    assert!(loaded.sessions[0].messages.is_empty());

    let windows = sessions_path_for(
        SettingsPlatform::Windows,
        env_from([("APPDATA", "/tmp/appdata")]),
    );
    assert_eq!(
        windows,
        Some(
            PathBuf::from("/tmp/appdata")
                .join("RustPS")
                .join("sessions.json")
        )
    );
    assert_eq!(
        sessions_path_for(SettingsPlatform::Windows, env_from([])),
        None
    );

    let xdg = sessions_path_for(
        SettingsPlatform::Other,
        env_from([("XDG_CONFIG_HOME", "/tmp/cfg"), ("HOME", "/home/u")]),
    );
    assert_eq!(
        xdg,
        Some(PathBuf::from("/tmp/cfg").join("rustps").join("sessions.json"))
    );
    let home = sessions_path_for(
        SettingsPlatform::Other,
        env_from([("HOME", "/home/u")]),
    );
    assert_eq!(
        home,
        Some(
            PathBuf::from("/home/u")
                .join(".config")
                .join("rustps")
                .join("sessions.json")
        )
    );
    let relative_xdg = sessions_path_for(
        SettingsPlatform::Other,
        env_from([("XDG_CONFIG_HOME", "relative"), ("HOME", "/home/u")]),
    );
    assert_eq!(
        relative_xdg,
        Some(
            PathBuf::from("/home/u")
                .join(".config")
                .join("rustps")
                .join("sessions.json")
        )
    );
    assert_eq!(sessions_path_for(SettingsPlatform::Other, env_from([])), None);
}

#[test]
fn session_messages_convert_between_ui_and_llm() {
    let mut chat = ChatState::default();
    let steps = vec![
        ExecutedStep {
            tool: "rotate".to_string(),
            arguments: json!({ "degrees": 90 }),
            ok: true,
            error: None,
        },
        ExecutedStep {
            tool: "crop".to_string(),
            arguments: json!({ "x": 1, "y": 2, "width": 3, "height": 4 }),
            ok: false,
            error: Some("超出范围".to_string()),
        },
    ];
    chat.push_user("转一下");
    chat.push_assistant("已旋转", steps.clone());
    chat.push_system("系统提示");

    let messages = session_messages_from_chat(&chat.messages);
    assert_eq!(messages.len(), 3);
    assert_eq!(messages[0].role, SessionRole::User);
    assert_eq!(messages[0].content, "转一下");
    assert!(messages[0].steps.is_empty());
    assert_eq!(messages[1].role, SessionRole::Assistant);
    assert_eq!(messages[1].content, "已旋转");
    assert_eq!(messages[1].steps.len(), 2);
    assert_eq!(messages[1].steps[0].tool, "rotate");
    assert_eq!(messages[1].steps[0].arguments, json!({ "degrees": 90 }));
    assert!(messages[1].steps[0].ok);
    assert_eq!(messages[1].steps[0].error, None);
    assert_eq!(messages[1].steps[1].tool, "crop");
    assert!(!messages[1].steps[1].ok);
    assert_eq!(messages[1].steps[1].error.as_deref(), Some("超出范围"));
    assert_eq!(messages[2].role, SessionRole::System);
    assert_eq!(messages[2].content, "系统提示");

    let restored: Vec<UiChatMessage> = chat_messages_from_session(&messages);
    assert_eq!(restored.len(), 3);
    assert_eq!(restored[0].role, ChatRole::User);
    assert_eq!(restored[0].content, "转一下");
    assert_eq!(restored[1].role, ChatRole::Assistant);
    assert_eq!(restored[1].content, "已旋转");
    assert_eq!(restored[1].steps, steps);
    assert_eq!(restored[2].role, ChatRole::System);
    assert_eq!(restored[2].content, "系统提示");

    let llm = llm_history_from_session(&messages);
    assert_eq!(llm.len(), 2, "应跳过系统消息");
    assert_eq!(llm[0], LlmChatMessage::user("转一下"));
    assert_eq!(llm[1], LlmChatMessage::assistant_text("已旋转"));
    assert!(
        llm.iter()
            .all(|message| !matches!(message, LlmChatMessage::System { .. }))
    );
}
