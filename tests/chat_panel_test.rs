use rustps::llm::ExecutedStep;
use rustps::ui::chat::{
    ChatRole, ChatState, brief_preview, copy_button_id, reasoning_button_id, retract_button_id,
    should_follow_scroll, steps_button_id, steps_summary_line,
};
use serde_json::json;

fn step(tool: &str, ok: bool) -> ExecutedStep {
    ExecutedStep {
        tool: tool.to_string(),
        arguments: json!({}),
        ok,
        error: if ok { None } else { Some("失败".to_string()) },
    }
}

#[test]
fn chat_state_push_assistant_with_reasoning() {
    let mut chat = ChatState::default();
    chat.push_user("把图片调亮");
    chat.push_assistant_with_reasoning(
        "好的",
        vec![step("adjust_exposure", true)],
        Some("先看参数".to_string()),
    );

    assert_eq!(chat.messages.len(), 2);
    let assistant = &chat.messages[1];
    assert_eq!(assistant.role, ChatRole::Assistant);
    assert_eq!(assistant.content, "好的");
    assert_eq!(assistant.steps.len(), 1);
    assert_eq!(assistant.reasoning.as_deref(), Some("先看参数"));

    // 旧的 push_assistant 等价于 reasoning: None。
    chat.push_assistant("完成", vec![]);
    assert_eq!(chat.messages[2].reasoning, None);
    assert!(chat.messages[2].steps.is_empty());

    // 流式推理累积与取走。
    chat.append_reasoning("想");
    chat.append_reasoning("一想");
    assert_eq!(chat.streaming_reasoning, "想一想");
    assert_eq!(chat.take_reasoning(), "想一想");
    assert_eq!(chat.take_reasoning(), "");
    chat.append_reasoning("残留");
    chat.begin_streaming();
    assert!(chat.streaming_reasoning.is_empty());
    assert!(chat.streaming.is_empty());
}

#[test]
fn chat_state_retract_at_removes_turn() {
    let mut chat = ChatState::default();
    chat.push_user("第一轮");
    chat.push_assistant("回答一", vec![]);
    chat.push_user("第二轮");
    chat.push_assistant("回答二", vec![step("adjust_exposure", true)]);

    let removed = chat.retract_at(2);
    assert_eq!(removed.as_deref(), Some("第二轮"));
    assert_eq!(chat.messages.len(), 2);
    assert_eq!(chat.messages[0].content, "第一轮");
    assert_eq!(chat.messages[1].content, "回答一");

    // 撤回第一条用户消息会清空其后的全部消息。
    let removed = chat.retract_at(0);
    assert_eq!(removed.as_deref(), Some("第一轮"));
    assert!(chat.messages.is_empty());
}

#[test]
fn chat_message_ids_are_indexed() {
    // 复制、步骤、思考、撤回按钮的元素 id 都按消息在 `chat.messages` 中的下标生成。
    assert_eq!(copy_button_id(0), "chat-copy-0");
    assert_eq!(copy_button_id(12), "chat-copy-12");
    assert_eq!(steps_button_id(3), "chat-steps-3");
    assert_eq!(reasoning_button_id(4), "chat-reasoning-4");
    assert_eq!(retract_button_id(5), "chat-retract-5");

    // 新消息到达时只有本就靠近底部（距底 80px 内）才自动跟随滚动。
    assert!(should_follow_scroll(920.0, 1000.0, 100.0));
    assert!(should_follow_scroll(900.0, 1000.0, 100.0));
    assert!(!should_follow_scroll(0.0, 1000.0, 100.0));
    assert!(!should_follow_scroll(100.0, 1000.0, 100.0));
}

#[test]
fn chat_state_retract_at_requires_user_message() {
    let mut chat = ChatState::default();
    chat.push_user("问题");
    chat.push_assistant("回答", vec![]);
    chat.push_system("出错了");

    assert_eq!(chat.retract_at(1), None, "助手消息不可撤回");
    assert_eq!(chat.retract_at(2), None, "系统消息不可撤回");
    assert_eq!(chat.retract_at(99), None, "越界下标不可撤回");
    assert_eq!(chat.messages.len(), 3, "失败的撤回不得修改消息列表");
    assert_eq!(chat.messages[0].content, "问题");

    // remove_through 删除指定位置及其之前的消息并返回最后一条被删消息。
    let removed = chat.remove_through(1);
    assert_eq!(
        removed.map(|message| message.content),
        Some("回答".to_string())
    );
    assert_eq!(chat.messages.len(), 1);
    assert_eq!(chat.messages[0].content, "出错了");
    assert!(chat.remove_through(9).is_none());
}

#[test]
fn chat_steps_summary_line_counts_steps() {
    assert_eq!(steps_summary_line(&[]), "");
    assert_eq!(
        steps_summary_line(&[step("adjust_exposure", true)]),
        "1 步 · adjust_exposure"
    );
    assert_eq!(
        steps_summary_line(&[
            step("adjust_exposure", true),
            step("get_image_state", true),
            step("adjust_beauty", false),
        ]),
        "3 步 · adjust_exposure 等"
    );
    // 失败步骤同样计入步数。
    assert_eq!(
        steps_summary_line(&[step("adjust_exposure", false), step("adjust_detail", true)]),
        "2 步 · adjust_exposure 等"
    );
}

#[test]
fn chat_brief_preview_collapses_whitespace_and_truncates() {
    assert_eq!(brief_preview("  hello   \n\t world  ", 40), "hello world");
    assert_eq!(brief_preview("abc", 3), "abc");
    assert_eq!(brief_preview("abcdef", 3), "abc…");
    assert_eq!(brief_preview("abcdef", 0), "");
    assert_eq!(brief_preview("   ", 10), "");
    // 按字符（而非字节）截断中文。
    assert_eq!(brief_preview("先想一想再回答", 4), "先想一想…");
    assert_eq!(
        brief_preview("第一行\n第二行\r\n第三行", 40),
        "第一行 第二行 第三行"
    );
}
