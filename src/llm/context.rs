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

/// 按字符预算裁剪历史：保留系统提示与最新后缀，切点对齐到用户消息边界。
pub fn trim_history(history: &mut Vec<ChatMessage>, budget_chars: usize) -> usize {
    if estimate_history_chars(history) <= budget_chars {
        return 0;
    }
    let sys_len = if matches!(history.first(), Some(ChatMessage::System { .. })) {
        1
    } else {
        0
    };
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
