use std::collections::HashSet;

use rustps::llm::ChatMessage;
use rustps::llm::ToolCall;
use rustps::llm::context::{
    COMPACT_SYSTEM_PROMPT, SUMMARY_MAX_CHARS, SUMMARY_PREFIX, clamp_summary, compaction_cut_index,
    compaction_request, leading_system_count, serialize_messages_for_summary, summary_message,
    trim_history,
};

#[test]
fn leading_system_count_counts_leading_systems() {
    let empty: Vec<ChatMessage> = Vec::new();
    assert_eq!(leading_system_count(&empty), 0);

    let single = vec![ChatMessage::system("a")];
    assert_eq!(leading_system_count(&single), 1);

    let history = vec![
        ChatMessage::system("a"),
        ChatMessage::system("b"),
        ChatMessage::user("u"),
        ChatMessage::system("c"),
    ];
    assert_eq!(leading_system_count(&history), 2);

    let no_leading = vec![ChatMessage::user("u"), ChatMessage::system("s")];
    assert_eq!(leading_system_count(&no_leading), 0);
}

#[test]
fn serialize_messages_for_summary_formats_roles_and_tool_calls() {
    let messages = vec![
        ChatMessage::system("规则"),
        ChatMessage::user("你好"),
        ChatMessage::user_with_image("看图", "data:image/jpeg;base64,AAAA"),
        ChatMessage::Assistant {
            content: Some("我来调整".to_string()),
            tool_calls: vec![ToolCall {
                id: "c1".to_string(),
                name: "adjust_exposure".to_string(),
                arguments: "{\"ev\":1.0}".to_string(),
            }],
        },
        ChatMessage::Assistant {
            content: None,
            tool_calls: vec![ToolCall {
                id: "c2".to_string(),
                name: "rotate".to_string(),
                arguments: "{\"degrees\":90}".to_string(),
            }],
        },
        ChatMessage::Assistant {
            content: Some(String::new()),
            tool_calls: vec![ToolCall {
                id: "c3".to_string(),
                name: "crop".to_string(),
                arguments: "{}".to_string(),
            }],
        },
        ChatMessage::Assistant {
            content: None,
            tool_calls: Vec::new(),
        },
        ChatMessage::tool_result("c1", "{\"ok\":true}"),
    ];

    let expected = [
        "系统：规则",
        "用户：你好",
        "用户（含图片）：看图",
        "助手：我来调整",
        "助手调用工具：adjust_exposure({\"ev\":1.0})",
        "助手调用工具：rotate({\"degrees\":90})",
        "助手调用工具：crop({})",
        "助手：",
        "工具结果：{\"ok\":true}",
    ]
    .join("\n");

    assert_eq!(serialize_messages_for_summary(&messages), expected);
}

#[test]
fn compaction_cut_index_aligns_to_user_boundary() {
    let history = vec![
        ChatMessage::system("sys"),
        ChatMessage::user("u1"),
        ChatMessage::assistant_text("a1"),
        ChatMessage::user("u2"),
        ChatMessage::assistant_text("a2"),
        ChatMessage::user("u3"),
        ChatMessage::assistant_text("a3"),
    ];
    // 尾部累加 a3 + u3 + a2 超过 25，切点落在 a2（非用户消息），向后对齐到 u3
    assert_eq!(compaction_cut_index(&history, 25), Some(5));
    assert!(matches!(&history[5], ChatMessage::User { content } if content == "u3"));
}

#[test]
fn compaction_cut_index_returns_none_within_target() {
    let history = vec![
        ChatMessage::system("sys"),
        ChatMessage::user("u1"),
        ChatMessage::assistant_text("a1"),
    ];
    assert_eq!(compaction_cut_index(&history, 1_000), None);

    let only_system = vec![ChatMessage::system("sys")];
    assert_eq!(compaction_cut_index(&only_system, 1_000), None);

    let system_and_one = vec![ChatMessage::system("sys"), ChatMessage::user("u1")];
    assert_eq!(compaction_cut_index(&system_and_one, 1_000), None);

    let empty: Vec<ChatMessage> = Vec::new();
    assert_eq!(compaction_cut_index(&empty, 1_000), None);
}

#[test]
fn compaction_cut_index_keeps_tool_pair_intact() {
    let tool_call = ToolCall {
        id: "c1".to_string(),
        name: "rotate".to_string(),
        arguments: "{}".to_string(),
    };
    let history = vec![
        ChatMessage::system("sys"),
        ChatMessage::user("u1"),
        ChatMessage::Assistant {
            content: None,
            tool_calls: vec![tool_call],
        },
        ChatMessage::tool_result("c1", "res"),
        ChatMessage::user("最近"),
        ChatMessage::assistant_text("回复"),
    ];
    // 尾部累加 回复(10) + 最近(10)，再加 Tool(13) 超预算，切点落在 Tool 上
    let cut = compaction_cut_index(&history, 25).expect("应对齐到第二条用户消息");
    assert_eq!(cut, 4);
    assert!(matches!(&history[cut], ChatMessage::User { content } if content == "最近"));

    let suffix = &history[cut..];
    let mut assistant_call_ids = HashSet::new();
    for message in suffix {
        match message {
            ChatMessage::Assistant { tool_calls, .. } => {
                for call in tool_calls {
                    assistant_call_ids.insert(call.id.clone());
                }
            }
            ChatMessage::Tool { tool_call_id, .. } => {
                assert!(
                    assistant_call_ids.contains(tool_call_id),
                    "保留后缀中不应存在无对应 Assistant 的 Tool"
                );
            }
            _ => {}
        }
    }
    assert!(!suffix.iter().any(|message| matches!(message, ChatMessage::Tool { .. })));
}

#[test]
fn clamp_summary_truncates_to_max_chars() {
    assert_eq!(clamp_summary("  简短摘要  "), "简短摘要");

    let exact = "测".repeat(SUMMARY_MAX_CHARS);
    assert_eq!(clamp_summary(&exact), exact);

    let overlong = "长".repeat(SUMMARY_MAX_CHARS + 100);
    let clamped = clamp_summary(&overlong);
    assert_eq!(clamped.chars().count(), SUMMARY_MAX_CHARS);
    assert!(clamped.ends_with('…'));
    let prefix: String = overlong.chars().take(SUMMARY_MAX_CHARS - 1).collect();
    assert_eq!(clamped, format!("{prefix}…"));
}

#[test]
fn summary_message_uses_prefix_and_clamped_text() {
    let message = summary_message("  摘要内容  ");
    match &message {
        ChatMessage::System { content } => {
            assert!(content.starts_with(SUMMARY_PREFIX));
            assert_eq!(content, &format!("{SUMMARY_PREFIX}\n摘要内容"));
        }
        other => panic!("摘要消息应为 System，实际为 {other:?}"),
    }

    let long = "字".repeat(SUMMARY_MAX_CHARS + 10);
    let expected = format!("{SUMMARY_PREFIX}\n{}", clamp_summary(&long));
    assert_eq!(summary_message(&long), ChatMessage::system(expected));
}

#[test]
fn compaction_request_contains_system_prompt_and_serialized_history() {
    let dropped = vec![
        ChatMessage::user("把曝光加一档"),
        ChatMessage::tool_result("c1", "{\"ok\":true}"),
    ];
    let request = compaction_request(&dropped);
    assert_eq!(request.len(), 2);
    assert_eq!(request[0], ChatMessage::system(COMPACT_SYSTEM_PROMPT));
    match &request[1] {
        ChatMessage::User { content } => {
            assert!(content.starts_with("请把以下对话历史压缩成摘要："));
            let serialized = serialize_messages_for_summary(&dropped);
            assert!(content.contains(&serialized));
            assert_eq!(
                content,
                &format!("请把以下对话历史压缩成摘要：\n\n{serialized}")
            );
        }
        other => panic!("摘要请求第二条应为 User，实际为 {other:?}"),
    }
}

#[test]
fn trim_history_keeps_leading_system_messages() {
    let mut history = vec![
        ChatMessage::system("系统提示"),
        ChatMessage::system(format!("{SUMMARY_PREFIX}\n旧摘要")),
        ChatMessage::user("u1"),
        ChatMessage::assistant_text("a1"),
        ChatMessage::user("u2"),
        ChatMessage::assistant_text("a2"),
    ];
    let removed = trim_history(&mut history, 35);
    assert_eq!(removed, 2);
    assert_eq!(history.len(), 4);
    assert_eq!(history[0], ChatMessage::system("系统提示"));
    assert!(matches!(
        &history[1],
        ChatMessage::System { content } if content.starts_with(SUMMARY_PREFIX)
    ));
    assert_eq!(history[2], ChatMessage::user("u2"));
    assert_eq!(history[3], ChatMessage::assistant_text("a2"));
}
