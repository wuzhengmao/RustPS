use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use rustps::chat_sessions::{
    ChatSession, ChatSessions, SessionMessage, SessionRole, SessionStep,
    load_chat_sessions_from, save_chat_sessions_to,
};
use serde_json::json;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-per-image-sessions-{}-{tag}-{id}",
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
fn default_sessions_is_empty() {
    let sessions = ChatSessions::default();
    assert!(sessions.sessions.is_empty());
    assert!(sessions.session_for("").is_none());
    assert!(sessions.session_for("/tmp/photo.png").is_none());
}

#[test]
fn ensure_session_creates_and_reuses_by_image_path() {
    let mut sessions = ChatSessions::default();
    {
        let created = sessions.ensure_session("/tmp/a.png");
        assert_eq!(created.image_path, "/tmp/a.png");
        assert_eq!(created.title, "新会话");
        assert!(created.messages.is_empty());
        created.title = "调亮照片".to_string();
        created.messages.push(SessionMessage {
            role: SessionRole::User,
            content: "调亮一点".to_string(),
            steps: Vec::new(),
        });
    }
    assert_eq!(sessions.sessions.len(), 1);

    let reused = sessions.ensure_session("/tmp/a.png");
    assert_eq!(reused.image_path, "/tmp/a.png");
    assert_eq!(reused.title, "调亮照片");
    assert_eq!(reused.messages.len(), 1);
    assert_eq!(sessions.sessions.len(), 1, "同路径不应新建会话");

    let other = sessions.ensure_session("/tmp/b.png");
    assert_eq!(other.title, "新会话");
    assert_eq!(sessions.sessions.len(), 2);
    assert_eq!(
        sessions.session_for("/tmp/a.png").unwrap().title,
        "调亮照片"
    );
}

#[test]
fn session_for_and_remove_by_image_path() {
    let mut sessions = ChatSessions::default();
    sessions.ensure_session("/tmp/a.png");
    sessions.ensure_session("/tmp/b.png");

    assert!(sessions.session_for("/tmp/a.png").is_some());
    assert!(sessions.session_for("/tmp/missing.png").is_none());

    sessions.session_for_mut("/tmp/a.png").unwrap().title = "改过的标题".to_string();
    assert_eq!(
        sessions.session_for("/tmp/a.png").unwrap().title,
        "改过的标题"
    );
    assert!(sessions.session_for_mut("/tmp/missing.png").is_none());

    assert!(sessions.remove("/tmp/a.png"));
    assert!(!sessions.remove("/tmp/a.png"));
    assert!(sessions.session_for("/tmp/a.png").is_none());
    assert_eq!(sessions.sessions.len(), 1);
    assert!(sessions.session_for("/tmp/b.png").is_some());

    assert!(sessions.remove("/tmp/b.png"));
    assert!(sessions.sessions.is_empty());
}

#[test]
fn upsert_replaces_existing_image_session() {
    let mut sessions = ChatSessions::default();
    sessions.upsert(ChatSession {
        image_path: "/tmp/a.png".to_string(),
        title: "第一版".to_string(),
        messages: Vec::new(),
    });
    assert_eq!(sessions.sessions.len(), 1);

    let replacement = ChatSession {
        image_path: "/tmp/a.png".to_string(),
        title: "第二版".to_string(),
        messages: vec![SessionMessage {
            role: SessionRole::User,
            content: "新消息".to_string(),
            steps: Vec::new(),
        }],
    };
    sessions.upsert(replacement.clone());
    assert_eq!(sessions.sessions.len(), 1, "同 image_path 应替换而不是追加");
    assert_eq!(sessions.sessions[0], replacement);

    sessions.upsert(ChatSession {
        image_path: "/tmp/b.png".to_string(),
        title: "不同路径".to_string(),
        messages: Vec::new(),
    });
    assert_eq!(sessions.sessions.len(), 2);
    assert_eq!(sessions.session_for("/tmp/b.png").unwrap().title, "不同路径");
}

#[test]
fn normalize_deduplicates_and_fixes_empty_titles() {
    let mut sessions = ChatSessions {
        sessions: vec![
            ChatSession {
                image_path: "/tmp/a.png".to_string(),
                title: "第一条保留".to_string(),
                messages: vec![SessionMessage {
                    role: SessionRole::User,
                    content: "保留内容".to_string(),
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
    assert_eq!(sessions.sessions[0].title, "第一条保留");
    assert_eq!(sessions.sessions[0].messages[0].content, "保留内容");
    assert_eq!(sessions.sessions[1].title, "新会话");
    assert_eq!(sessions.sessions[2].image_path, "");
    assert_eq!(sessions.sessions[2].title, "新会话");
}

#[test]
fn legacy_sessions_file_migrates_active_session() {
    let dir = TempDir::new("legacy");
    let path = dir.path().join("sessions.json");
    std::fs::write(
        &path,
        r#"{
            "active_id": "session-2",
            "sessions": [
                {"id": "session-1", "title": "旧会话一", "messages": [{"role": "user", "content": "旧消息一", "steps": []}]},
                {"id": "session-2", "title": "旧会话二", "messages": [
                    {"role": "user", "content": "旧消息二", "steps": []},
                    {"role": "assistant", "content": "旧回答", "steps": [{"tool": "rotate", "arguments": {"degrees": 90}, "ok": true, "error": null}]}
                ]},
                {"id": "session-3", "title": "旧会话三", "messages": []}
            ]
        }"#,
    )
    .unwrap();
    let loaded = load_chat_sessions_from(&path);
    assert_eq!(loaded.sessions.len(), 1, "只保留原当前会话");
    let migrated = loaded.session_for("").expect("应迁移为空路径会话");
    assert_eq!(migrated.title, "旧会话二");
    assert_eq!(migrated.messages.len(), 2);
    assert_eq!(migrated.messages[0].role, SessionRole::User);
    assert_eq!(migrated.messages[0].content, "旧消息二");
    assert_eq!(migrated.messages[1].role, SessionRole::Assistant);
    assert_eq!(migrated.messages[1].content, "旧回答");
    assert_eq!(migrated.messages[1].steps.len(), 1);
    assert_eq!(migrated.messages[1].steps[0].tool, "rotate");
    assert!(migrated.messages[1].steps[0].ok);
    assert!(loaded.session_for("session-2").is_none());

    // active_id 对应会话不存在时取第一条
    std::fs::write(
        &path,
        r#"{"active_id":"missing","sessions":[{"id":"s1","title":"第一条","messages":[]},{"id":"s2","title":"第二条","messages":[]}]}"#,
    )
    .unwrap();
    let loaded = load_chat_sessions_from(&path);
    assert_eq!(loaded.sessions.len(), 1);
    assert_eq!(loaded.session_for("").unwrap().title, "第一条");

    // 没有 active_id 但会话项含 id 而不含 image_path 也按旧格式迁移
    std::fs::write(
        &path,
        r#"{"sessions":[{"id":"s1","title":"","messages":[]}]}"#,
    )
    .unwrap();
    let loaded = load_chat_sessions_from(&path);
    assert_eq!(loaded.sessions.len(), 1);
    assert_eq!(loaded.session_for("").unwrap().title, "新会话");

    // 旧格式 sessions 为空 → 空集合
    std::fs::write(&path, r#"{"sessions":[],"active_id":null}"#).unwrap();
    assert!(load_chat_sessions_from(&path).sessions.is_empty());
}

#[test]
fn per_image_sessions_roundtrip_preserves_image_path() {
    let dir = TempDir::new("roundtrip");
    let path = dir.path().join("nested").join("sessions.json");
    let step = SessionStep {
        tool: "adjust_exposure".to_string(),
        arguments: json!({ "ev": 0.5 }),
        ok: true,
        error: None,
    };
    let mut sessions = ChatSessions::default();
    sessions.upsert(ChatSession {
        image_path: "/photos/a.png".to_string(),
        title: "第一张图".to_string(),
        messages: vec![
            SessionMessage {
                role: SessionRole::User,
                content: "调亮".to_string(),
                steps: Vec::new(),
            },
            SessionMessage {
                role: SessionRole::Assistant,
                content: "已调亮".to_string(),
                steps: vec![step.clone()],
            },
        ],
    });
    sessions.upsert(ChatSession {
        image_path: "/photos/b.jpg".to_string(),
        title: "第二张图".to_string(),
        messages: vec![SessionMessage {
            role: SessionRole::User,
            content: "转一下".to_string(),
            steps: Vec::new(),
        }],
    });

    save_chat_sessions_to(&path, &sessions).expect("保存会话");
    let raw = std::fs::read_to_string(&path).expect("读取会话文件");
    assert!(raw.contains("\"image_path\": \"/photos/a.png\""), "{raw}");
    assert!(raw.contains('\n'), "应为格式化 JSON");

    let loaded = load_chat_sessions_from(&path);
    assert_eq!(loaded, sessions);
    let first = loaded.session_for("/photos/a.png").expect("第一张图会话");
    assert_eq!(first.image_path, "/photos/a.png");
    assert_eq!(first.title, "第一张图");
    assert_eq!(first.messages.len(), 2);
    assert_eq!(first.messages[1].steps, vec![step]);
    let second = loaded.session_for("/photos/b.jpg").expect("第二张图会话");
    assert_eq!(second.image_path, "/photos/b.jpg");
    assert_eq!(second.title, "第二张图");
    assert_eq!(second.messages[0].content, "转一下");
}

#[test]
fn auto_title_truncates_to_twenty_chars() {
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
