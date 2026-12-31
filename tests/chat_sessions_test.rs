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
fn chat_sessions_default_is_empty() {
    let sessions = ChatSessions::default();
    assert!(sessions.sessions.is_empty());
    assert!(sessions.session_for("").is_none());
    assert!(sessions.session_for("/tmp/a.png").is_none());
}

#[test]
fn chat_sessions_ensure_and_lookup_by_image_path() {
    let mut sessions = ChatSessions::default();
    {
        let created = sessions.ensure_session("/tmp/a.png");
        assert_eq!(created.image_path, "/tmp/a.png");
        assert_eq!(created.title, "新会话");
        assert!(created.messages.is_empty());
        created.title = "修图一".to_string();
        created.messages.push(SessionMessage {
            role: SessionRole::User,
            content: "调亮".to_string(),
            steps: Vec::new(),
        });
    }
    assert_eq!(sessions.sessions.len(), 1);

    let reused = sessions.ensure_session("/tmp/a.png");
    assert_eq!(reused.title, "修图一");
    assert_eq!(reused.messages.len(), 1);
    assert_eq!(sessions.sessions.len(), 1);

    sessions.ensure_session("/tmp/b.png");
    assert_eq!(sessions.sessions.len(), 2);

    assert_eq!(sessions.session_for("/tmp/a.png").unwrap().title, "修图一");
    assert_eq!(
        sessions.session_for_mut("/tmp/b.png").unwrap().title,
        "新会话"
    );
    sessions.session_for_mut("/tmp/b.png").unwrap().title = "修图二".to_string();
    assert_eq!(sessions.session_for("/tmp/b.png").unwrap().title, "修图二");
    assert!(sessions.session_for("/tmp/c.png").is_none());
}

#[test]
fn chat_sessions_upsert_replaces_or_appends() {
    let mut sessions = ChatSessions::default();
    sessions.upsert(ChatSession {
        image_path: "/tmp/a.png".to_string(),
        title: "第一版".to_string(),
        messages: Vec::new(),
    });
    assert_eq!(sessions.sessions.len(), 1);

    sessions.upsert(ChatSession {
        image_path: "/tmp/a.png".to_string(),
        title: "第二版".to_string(),
        messages: vec![SessionMessage {
            role: SessionRole::User,
            content: "你好".to_string(),
            steps: Vec::new(),
        }],
    });
    assert_eq!(sessions.sessions.len(), 1);
    assert_eq!(sessions.sessions[0].title, "第二版");
    assert_eq!(sessions.sessions[0].messages.len(), 1);

    sessions.upsert(ChatSession {
        image_path: "/tmp/b.png".to_string(),
        title: "另一个".to_string(),
        messages: Vec::new(),
    });
    assert_eq!(sessions.sessions.len(), 2);
    assert_eq!(sessions.session_for("/tmp/b.png").unwrap().title, "另一个");
}

#[test]
fn chat_sessions_remove_by_image_path() {
    let mut sessions = ChatSessions::default();
    sessions.ensure_session("/tmp/a.png");
    sessions.ensure_session("/tmp/b.png");

    assert!(sessions.remove("/tmp/a.png"));
    assert!(!sessions.remove("/tmp/a.png"));
    assert_eq!(sessions.sessions.len(), 1);
    assert!(sessions.session_for("/tmp/a.png").is_none());
    assert!(sessions.session_for("/tmp/b.png").is_some());

    assert!(sessions.remove("/tmp/b.png"));
    assert!(sessions.sessions.is_empty());
}

#[test]
fn chat_sessions_normalize_deduplicates_and_fixes_titles() {
    let mut sessions = ChatSessions {
        sessions: vec![
            ChatSession {
                image_path: "/tmp/a.png".to_string(),
                title: "保留我".to_string(),
                messages: vec![SessionMessage {
                    role: SessionRole::User,
                    content: "第一条".to_string(),
                    steps: Vec::new(),
                }],
            },
            ChatSession {
                image_path: "/tmp/a.png".to_string(),
                title: "重复丢弃".to_string(),
                messages: Vec::new(),
            },
            ChatSession {
                image_path: "/tmp/b.png".to_string(),
                title: "   ".to_string(),
                messages: Vec::new(),
            },
            ChatSession {
                image_path: String::new(),
                title: String::new(),
                messages: Vec::new(),
            },
        ],
    };
    sessions.normalize();
    assert_eq!(sessions.sessions.len(), 3);
    assert_eq!(sessions.sessions[0].title, "保留我");
    assert_eq!(sessions.sessions[0].messages.len(), 1);
    assert_eq!(sessions.sessions[1].title, "新会话");
    assert_eq!(sessions.sessions[2].image_path, "");
    assert_eq!(sessions.sessions[2].title, "新会话");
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
    let mut sessions = ChatSessions::default();
    sessions.upsert(ChatSession {
        image_path: "/tmp/a.png".to_string(),
        title: "修图一".to_string(),
        messages: vec![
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
        ],
    });
    sessions.upsert(ChatSession {
        image_path: "/tmp/b.png".to_string(),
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
    assert!(raw.contains("\"image_path\""), "应保存图片路径键：{raw}");
    assert!(raw.contains('\n'), "应为格式化 JSON");

    let loaded = load_chat_sessions_from(&path);
    assert_eq!(loaded, sessions);
    let first = loaded.session_for("/tmp/a.png").expect("第一张图的会话");
    assert_eq!(first.title, "修图一");
    assert_eq!(first.messages.len(), 3);
    assert_eq!(first.messages[1].steps.len(), 2);
    assert_eq!(first.messages[1].steps[0], ok_step);
    assert_eq!(first.messages[1].steps[1], failed_step);
    let second = loaded.session_for("/tmp/b.png").expect("第二张图的会话");
    assert_eq!(second.messages[0].content, "另一段对话");
}

#[test]
fn chat_sessions_load_invalid_file_returns_empty() {
    let dir = TempDir::new("invalid");
    let missing = dir.path().join("missing.json");
    assert_eq!(load_chat_sessions_from(&missing), ChatSessions::default());

    let invalid = dir.path().join("invalid.json");
    std::fs::write(&invalid, "{not valid json").unwrap();
    assert_eq!(load_chat_sessions_from(&invalid), ChatSessions::default());

    let empty_file = dir.path().join("empty.json");
    std::fs::write(&empty_file, "").unwrap();
    assert_eq!(load_chat_sessions_from(&empty_file), ChatSessions::default());

    let new_format = dir.path().join("new.json");
    std::fs::write(
        &new_format,
        r#"{"sessions":[{"image_path":"/tmp/x.png","title":"","messages":[{"role":"user","content":"hi"}]}]}"#,
    )
    .unwrap();
    let loaded = load_chat_sessions_from(&new_format);
    assert_eq!(loaded.sessions.len(), 1);
    assert_eq!(loaded.sessions[0].image_path, "/tmp/x.png");
    assert_eq!(loaded.sessions[0].title, "新会话", "空标题应修正");
    assert_eq!(loaded.sessions[0].messages.len(), 1);

    let empty_sessions = dir.path().join("empty-sessions.json");
    std::fs::write(&empty_sessions, r#"{"sessions":[]}"#).unwrap();
    assert!(load_chat_sessions_from(&empty_sessions).sessions.is_empty());
}

#[test]
fn chat_sessions_legacy_file_migrates_active_session() {
    let dir = TempDir::new("legacy");
    let path = dir.path().join("sessions.json");
    std::fs::write(
        &path,
        r#"{
            "active_id": "session-2",
            "sessions": [
                {"id": "session-1", "title": "旧会话一", "messages": [{"role": "user", "content": "旧消息一", "steps": []}]},
                {"id": "session-2", "title": "旧会话二", "messages": [{"role": "user", "content": "旧消息二", "steps": []}, {"role": "assistant", "content": "旧回答", "steps": [{"tool": "rotate", "arguments": {"degrees": 90}, "ok": true}]}]},
                {"id": "session-3", "title": "旧会话三", "messages": []}
            ]
        }"#,
    )
    .unwrap();
    let loaded = load_chat_sessions_from(&path);
    assert_eq!(loaded.sessions.len(), 1, "旧格式只保留当前会话");
    let migrated = loaded.session_for("").expect("迁移为空路径会话");
    assert_eq!(migrated.title, "旧会话二");
    assert_eq!(migrated.messages.len(), 2);
    assert_eq!(migrated.messages[0].content, "旧消息二");
    assert_eq!(migrated.messages[1].steps[0].tool, "rotate");

    // active_id 不存在时取第一条
    std::fs::write(
        &path,
        r#"{"active_id":"missing","sessions":[{"id":"s1","title":"第一条","messages":[]},{"id":"s2","title":"第二条","messages":[]}]}"#,
    )
    .unwrap();
    let loaded = load_chat_sessions_from(&path);
    assert_eq!(loaded.sessions.len(), 1);
    assert_eq!(loaded.session_for("").unwrap().title, "第一条");

    // 没有 active_id 但会话项仍是旧格式（含 id、无 image_path）
    std::fs::write(
        &path,
        r#"{"sessions":[{"id":"s1","title":"","messages":[]}]}"#,
    )
    .unwrap();
    let loaded = load_chat_sessions_from(&path);
    assert_eq!(loaded.sessions.len(), 1);
    assert_eq!(loaded.session_for("").unwrap().title, "新会话");

    // 旧格式但 sessions 为空 → 空列表
    std::fs::write(&path, r#"{"sessions":[],"active_id":null}"#).unwrap();
    assert!(load_chat_sessions_from(&path).sessions.is_empty());
}

#[test]
fn chat_sessions_path_resolution_rules() {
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
