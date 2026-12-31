use rustps::llm::ExecutedStep;
use rustps::ui::chat::{ChatRole, ChatState};
use serde_json::json;

#[test]
fn chat_state_starts_empty_and_not_busy() {
    let state = ChatState::default();
    assert!(state.messages.is_empty());
    assert!(!state.is_busy);

    let state = ChatState::default();
    assert!(state.messages.is_empty());
    assert!(!state.is_busy);
}

#[test]
fn chat_state_push_user_assistant_system_roles() {
    let mut state = ChatState::default();
    state.push_user("把照片调亮一点");
    state.push_assistant("已调亮", Vec::new());
    state.push_system("未配置 API Key");

    assert_eq!(state.messages.len(), 3);
    assert_eq!(state.messages[0].role, ChatRole::User);
    assert_eq!(state.messages[0].content, "把照片调亮一点");
    assert!(state.messages[0].steps.is_empty());
    assert_eq!(state.messages[1].role, ChatRole::Assistant);
    assert_eq!(state.messages[1].content, "已调亮");
    assert_eq!(state.messages[2].role, ChatRole::System);
    assert_eq!(state.messages[2].content, "未配置 API Key");
    assert!(state.messages[2].steps.is_empty());
}

#[test]
fn chat_state_push_assistant_keeps_steps() {
    let steps = vec![ExecutedStep {
        tool: "adjust_exposure".to_string(),
        arguments: json!({ "ev": 1.0 }),
        ok: true,
        error: None,
    }];
    let mut state = ChatState::default();
    state.push_assistant("已把曝光提升到 1 EV", steps.clone());

    assert_eq!(state.messages.len(), 1);
    assert_eq!(state.messages[0].role, ChatRole::Assistant);
    assert_eq!(state.messages[0].steps, steps);
    assert_eq!(
        state.messages[0].steps[0].summary(),
        "adjust_exposure(ev=1.0) · 成功"
    );
}
