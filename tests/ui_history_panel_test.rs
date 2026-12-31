use rustps::ui::history_panel::{
    HISTORY_PANEL_MAX_HEIGHT, HISTORY_PANEL_TITLE, HISTORY_PANEL_WIDTH, entry_id,
};

#[test]
fn history_panel_constants_match_design() {
    assert_eq!(HISTORY_PANEL_WIDTH, 380.0);
    assert_eq!(HISTORY_PANEL_MAX_HEIGHT, 460.0);
    assert_eq!(HISTORY_PANEL_TITLE, "编辑历史");
}

#[test]
fn history_entry_id_formats_index() {
    assert_eq!(entry_id(0), "history-entry-0");
    assert_eq!(entry_id(7), "history-entry-7");
}
