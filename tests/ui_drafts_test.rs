use rustps::chat_sessions::{SessionMessage, SessionRole};
use rustps::drafts::{Draft, draft_title};
use rustps::ui::drafts_ui::{
    DRAFTS_PANEL_MAX_HEIGHT, DRAFTS_PANEL_WIDTH, draft_delete_id, draft_item_id, draft_summary,
};
use rustps::ui::layout::body_columns;

#[test]
fn draft_item_ids_format() {
    assert_eq!(draft_item_id("draft-1"), "drafts-item-draft-1");
    assert_eq!(draft_delete_id("draft-1"), "drafts-item-delete-draft-1");
    assert_eq!(draft_item_id("abc"), "drafts-item-abc");
    assert_eq!(draft_delete_id("abc"), "drafts-item-delete-abc");
}

#[test]
fn draft_summary_formats_message_count() {
    let draft = Draft {
        id: "draft-1".to_string(),
        title: draft_title("/tmp/photos/portrait.jpg"),
        messages: vec![
            SessionMessage {
                role: SessionRole::User,
                content: "把照片调亮一点".to_string(),
                steps: Vec::new(),
            },
            SessionMessage {
                role: SessionRole::Assistant,
                content: "已调整曝光".to_string(),
                steps: Vec::new(),
            },
        ],
        ..Draft::default()
    };
    assert_eq!(draft_summary(&draft), "portrait · 2 条消息");

    let empty = Draft {
        title: "草稿".to_string(),
        ..Draft::default()
    };
    assert_eq!(draft_summary(&empty), "草稿 · 0 条消息");
}

#[test]
fn drafts_panel_constants_match_design() {
    assert_eq!(DRAFTS_PANEL_WIDTH, 420.0);
    assert_eq!(DRAFTS_PANEL_MAX_HEIGHT, 480.0);
}

#[test]
fn layout_body_columns_place_chat_after_preview() {
    assert_eq!(body_columns(false, false), vec!["sidebar", "preview", "chat"]);
    assert_eq!(body_columns(true, false), vec!["preview", "chat"]);
    assert_eq!(body_columns(false, true), vec!["sidebar", "preview"]);
    assert_eq!(body_columns(true, true), vec!["preview"]);
}
