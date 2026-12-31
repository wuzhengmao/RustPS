use rustps::ui::text_input::{TextInputState, sanitize_pasted_text};

#[test]
fn text_input_select_all_and_selected_text() {
    let mut state = TextInputState::new();
    state.set_value("你好ab");
    state.select_all();
    assert_eq!(state.selection(), Some(0..8));
    assert_eq!(state.selected_text(), Some("你好ab"));
    assert_eq!(state.cursor, 8);
    assert_eq!(state.anchor, 0);
    assert_eq!(state.text_range(), 0..8);
}

#[test]
fn text_input_insert_replaces_selection_and_undo_restores() {
    let mut state = TextInputState::new();
    state.set_value("hello");
    state.select_all();
    state.insert("你好");
    assert_eq!(state.value(), "你好");
    assert_eq!(state.cursor, 6);
    assert!(state.selection().is_none());
    assert!(state.undo());
    assert_eq!(state.value(), "hello");
    assert!(state.selection().is_none());
}

#[test]
fn text_input_backspace_and_delete_remove_selection() {
    let mut state = TextInputState::new();
    state.set_value("abcdef");
    state.home();
    state.extend_selection_to(3);
    state.backspace();
    assert_eq!(state.value(), "def");
    assert_eq!(state.cursor, 0);
    assert_eq!(state.anchor, 0);
    assert!(state.selection().is_none());

    state.extend_selection_to(2);
    state.delete();
    assert_eq!(state.value(), "f");
    assert!(state.selection().is_none());
}

#[test]
fn text_input_cut_selection_removes_text_and_can_be_undone() {
    let mut state = TextInputState::new();
    state.set_value("hello world");
    state.select_all();
    assert_eq!(
        state.cut_selection(),
        Some("hello world".to_string())
    );
    assert_eq!(state.value(), "");
    assert!(state.selection().is_none());
    assert!(state.undo());
    assert_eq!(state.value(), "hello world");

    assert_eq!(state.cut_selection(), None);
    assert_eq!(state.value(), "hello world");
}

#[test]
fn text_input_move_and_home_end_collapse_selection() {
    let mut state = TextInputState::new();
    state.set_value("hello");

    state.select_all();
    state.move_left();
    assert_eq!(state.cursor, 0);
    assert!(state.selection().is_none());
    assert_eq!(state.anchor, state.cursor);

    state.select_all();
    state.move_right();
    assert_eq!(state.cursor, 5);
    assert!(state.selection().is_none());
    assert_eq!(state.anchor, state.cursor);

    state.select_all();
    state.home();
    assert_eq!(state.cursor, 0);
    assert!(state.selection().is_none());
    assert_eq!(state.anchor, state.cursor);

    state.select_all();
    state.end();
    assert_eq!(state.cursor, 5);
    assert!(state.selection().is_none());
    assert_eq!(state.anchor, state.cursor);
}

#[test]
fn text_input_extend_selection_keeps_anchor() {
    let mut state = TextInputState::new();
    state.set_value("abcd");
    state.home();
    state.extend_right();
    state.extend_right();
    assert_eq!(state.selection(), Some(0..2));
    assert_eq!(state.selected_text(), Some("ab"));
    assert_eq!(state.cursor, 2);
    assert_eq!(state.anchor, 0);

    state.extend_left();
    assert_eq!(state.selection(), Some(0..1));

    state.move_right();
    assert_eq!(state.cursor, 1);
    assert!(state.selection().is_none());

    state.home();
    state.extend_selection_to(100);
    assert_eq!(state.selection(), Some(0..4));
}

#[test]
fn text_input_sanitize_pasted_text_is_single_line() {
    assert_eq!(sanitize_pasted_text("line1\nline2"), "line1 line2");
    assert_eq!(sanitize_pasted_text("a\r\nb\rc"), "a b c");
    assert_eq!(sanitize_pasted_text("a\tb\x07c"), "abc");
    assert_eq!(sanitize_pasted_text("\n"), " ");
    assert_eq!(sanitize_pasted_text("   "), "   ");
}

#[test]
fn text_input_set_cursor_clamps_to_char_boundary() {
    let mut state = TextInputState::new();
    state.set_value("a你b");
    assert_eq!(state.value().len(), 5);

    state.set_cursor(2);
    assert_eq!(state.cursor, 1);
    assert!(state.selection().is_none());
    assert_eq!(state.anchor, 1);

    state.set_cursor(100);
    assert_eq!(state.cursor, 5);
    assert!(state.selection().is_none());

    state.set_cursor(0);
    state.extend_selection_to(2);
    assert_eq!(state.selection(), Some(0..1));
}
