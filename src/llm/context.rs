//! 对话上下文预算估算、工具结果截断与历史裁剪。

use crate::llm::client::ChatMessage;

/// 历史上下文字符预算上限。
pub const MAX_HISTORY_CHARS: usize = 24_000;
/// 单条工具结果允许写入上下文的最大字符数。
pub const MAX_TOOL_RESULT_CHARS: usize = 12_000;
/// 截断工具结果时保留的头部字符数。
pub const TOOL_RESULT_HEAD_CHARS: usize = 4_000;
/// 截断工具结果时保留的尾部字符数。
pub const TOOL_RESULT_TAIL_CHARS: usize = 4_000;
/// 摘要压缩后保留最近消息的目标字符预算。
pub const COMPACT_TARGET_CHARS: usize = 14_000;
/// 摘要文本允许的最大字符数。
pub const SUMMARY_MAX_CHARS: usize = 4_000;
/// 摘要系统消息的固定前缀。
pub const SUMMARY_PREFIX: &str = "[较早对话的自动摘要]";
/// 摘要压缩请求使用的系统提示词。
pub const COMPACT_SYSTEM_PROMPT: &str = "你负责把较早的对话历史压缩成简洁的中文摘要。请保留：用户的要求与偏好、已执行的修图操作及其参数、尚未完成的请求。不要编造，不要调用工具，只输出摘要正文。";

/// 按字符数估算单条消息占用（不含分词，纯字符计数 + 固定开销）。
pub fn estimate_message_chars(message: &ChatMessage) -> usize {
    match message {
        ChatMessage::System { content } | ChatMessage::User { content } => {
            content.chars().count() + 8
        }
        ChatMessage::UserWithImage { content, .. } => content.chars().count() + 64 + 8,
        ChatMessage::Assistant {
            content,
            tool_calls,
        } => {
            let content_chars = content
                .as_deref()
                .map(|text| text.chars().count())
                .unwrap_or(0);
            let calls_chars: usize = tool_calls
                .iter()
                .map(|call| {
                    call.id.chars().count()
                        + call.name.chars().count()
                        + call.arguments.chars().count()
                        + 8
                })
                .sum();
            content_chars + calls_chars + 8
        }
        ChatMessage::Tool {
            tool_call_id,
            content,
        } => content.chars().count() + tool_call_id.chars().count() + 8,
    }
}

/// 估算整段历史的字符总数。
pub fn estimate_history_chars(history: &[ChatMessage]) -> usize {
    history.iter().map(estimate_message_chars).sum()
}

/// 截断过长的工具结果：保留头尾各 4000 字符，中间插入截断标记。
pub fn compact_tool_result(tool: &str, content: &str) -> String {
    let total = content.chars().count();
    if total <= MAX_TOOL_RESULT_CHARS {
        return content.to_string();
    }
    let omitted = total - TOOL_RESULT_HEAD_CHARS - TOOL_RESULT_TAIL_CHARS;
    let head: String = content.chars().take(TOOL_RESULT_HEAD_CHARS).collect();
    let tail: String = content
        .chars()
        .skip(total - TOOL_RESULT_TAIL_CHARS)
        .collect();
    format!(
        "{head}\n[TOOL RESULT COMPACTED FOR CONTEXT] 原始 {total} 字符，已省略 {omitted} 字符（工具 {tool}）\n{tail}"
    )
}

/// 统计历史开头连续系统消息的条数。
pub fn leading_system_count(history: &[ChatMessage]) -> usize {
    history
        .iter()
        .take_while(|message| matches!(message, ChatMessage::System { .. }))
        .count()
}

/// 把待压缩的消息序列化为逐行文本，用于摘要请求。
pub fn serialize_messages_for_summary(messages: &[ChatMessage]) -> String {
    let mut lines = Vec::new();
    for message in messages {
        match message {
            ChatMessage::System { content } => lines.push(format!("系统：{content}")),
            ChatMessage::User { content } => lines.push(format!("用户：{content}")),
            ChatMessage::UserWithImage { content, .. } => {
                lines.push(format!("用户（含图片）：{content}"))
            }
            ChatMessage::Assistant {
                content,
                tool_calls,
            } => {
                let has_text = content
                    .as_deref()
                    .is_some_and(|text| !text.is_empty());
                if let Some(text) = content.as_deref().filter(|_| has_text) {
                    lines.push(format!("助手：{text}"));
                }
                for call in tool_calls {
                    lines.push(format!(
                        "助手调用工具：{}({})",
                        call.name, call.arguments
                    ));
                }
                if !has_text && tool_calls.is_empty() {
                    lines.push("助手：".to_string());
                }
            }
            ChatMessage::Tool { content, .. } => lines.push(format!("工具结果：{content}")),
        }
    }
    lines.join("\n")
}

/// 构造摘要压缩请求：系统提示 + 序列化后的历史文本。
pub fn compaction_request(dropped: &[ChatMessage]) -> Vec<ChatMessage> {
    vec![
        ChatMessage::system(COMPACT_SYSTEM_PROMPT),
        ChatMessage::user(format!(
            "请把以下对话历史压缩成摘要：\n\n{}",
            serialize_messages_for_summary(dropped)
        )),
    ]
}

/// 去除摘要首尾空白并按最大字符数截断，截断时以省略号结尾。
pub fn clamp_summary(summary: &str) -> String {
    let trimmed = summary.trim();
    if trimmed.chars().count() <= SUMMARY_MAX_CHARS {
        return trimmed.to_string();
    }
    let mut text: String = trimmed.chars().take(SUMMARY_MAX_CHARS - 1).collect();
    text.push('…');
    text
}

/// 把摘要文本包装为带固定前缀的系统消息。
pub fn summary_message(summary: &str) -> ChatMessage {
    ChatMessage::system(format!("{SUMMARY_PREFIX}\n{}", clamp_summary(summary)))
}

/// 计算摘要压缩的切点：保留最近 `target_chars` 以内的后缀，并对齐到用户消息边界。
pub fn compaction_cut_index(history: &[ChatMessage], target_chars: usize) -> Option<usize> {
    let head = leading_system_count(history);
    if history.len() <= head + 1 {
        return None;
    }
    let mut accumulated = 0_usize;
    let mut start = history.len();
    while start > head {
        let estimate = estimate_message_chars(&history[start - 1]);
        if accumulated + estimate > target_chars {
            break;
        }
        accumulated += estimate;
        start -= 1;
    }
    if start <= head {
        return None;
    }
    (start..history.len())
        .find(|&index| {
            matches!(
                history[index],
                ChatMessage::User { .. } | ChatMessage::UserWithImage { .. }
            )
        })
        .filter(|&index| index > head)
}

/// 按字符预算裁剪历史：保留系统提示与最新后缀，切点对齐到用户消息边界。
pub fn trim_history(history: &mut Vec<ChatMessage>, budget_chars: usize) -> usize {
    if estimate_history_chars(history) <= budget_chars {
        return 0;
    }
    let sys_len = leading_system_count(history);
    let mut accumulated = 0_usize;
    let mut start = history.len();
    while start > sys_len {
        let estimate = estimate_message_chars(&history[start - 1]);
        if accumulated + estimate > budget_chars {
            break;
        }
        accumulated += estimate;
        start -= 1;
    }
    if history.len() > sys_len {
        if start >= history.len() {
            start = history.len() - 1;
        } else if !matches!(
            history[start],
            ChatMessage::User { .. } | ChatMessage::UserWithImage { .. }
        ) {
            match (start..history.len()).find(|&index| {
                matches!(
                    history[index],
                    ChatMessage::User { .. } | ChatMessage::UserWithImage { .. }
                )
            }) {
                Some(user_index) => start = user_index,
                None => start = history.len() - 1,
            }
        }
    }
    let removed = start.saturating_sub(sys_len);
    if removed > 0 {
        history.drain(sys_len..start);
    }
    removed
}
