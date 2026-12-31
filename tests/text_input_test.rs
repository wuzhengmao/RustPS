use rustps::ui::text_input::TextInputState;

#[test]
fn text_input_insert_and_cursor_movement() {
    let mut state = TextInputState::new();
    assert_eq!(state.value(), "");
    assert_eq!(state.text_range(), 0..0);

    state.insert("abc");
    assert_eq!(state.value(), "abc");
    assert_eq!(state.text_range(), 3..3);

    state.move_left();
    state.insert("X");
    assert_eq!(state.value(), "abXc");
    assert_eq!(state.text_range(), 3..3);

    state.move_right();
    state.end();
    state.insert("!");
    assert_eq!(state.value(), "abXc!");
    assert_eq!(state.text_range(), 5..5);

    state.home();
    assert_eq!(state.text_range(), 0..0);
    state.move_right();
    state.move_left();
    assert_eq!(state.text_range(), 0..0);
    state.insert(">");
    assert_eq!(state.value(), ">abXc!");
}

#[test]
fn text_input_backspace_and_delete_multibyte() {
    let mut state = TextInputState::new();
    state.set_value("你好ab");
    assert_eq!(state.value().len(), 8);
    assert_eq!(state.text_range(), 8..8);

    state.backspace();
    assert_eq!(state.value(), "你好a");
    state.backspace();
    assert_eq!(state.value(), "你好");
    assert_eq!(state.text_range(), 6..6);

    state.move_left();
    assert_eq!(state.text_range(), 3..3);
    state.delete();
    assert_eq!(state.value(), "你");
    assert_eq!(state.text_range(), 3..3);

    state.backspace();
    assert_eq!(state.value(), "");
    state.backspace();
    assert_eq!(state.value(), "");

    state.set_value("中文");
    state.home();
    state.delete();
    assert_eq!(state.value(), "文");
}

#[test]
fn text_input_move_respects_char_boundaries() {
    let mut state = TextInputState::new();
    state.set_value("a你b");
    assert_eq!(state.text_range(), 5..5);

    state.home();
    assert_eq!(state.text_range(), 0..0);
    state.move_left();
    assert_eq!(state.text_range(), 0..0);
    state.move_right();
    assert_eq!(state.text_range(), 1..1);
    state.move_right();
    assert_eq!(state.text_range(), 4..4);
    state.move_right();
    assert_eq!(state.text_range(), 5..5);
    state.move_right();
    assert_eq!(state.text_range(), 5..5);

    state.move_left();
    assert_eq!(state.text_range(), 4..4);
    state.insert("好");
    assert_eq!(state.value(), "a你好b");
    assert_eq!(state.text_range(), 7..7);

    state.home();
    state.end();
    assert_eq!(state.text_range(), state.value().len()..state.value().len());
}

#[test]
fn text_input_replace_range_for_ime_composition() {
    let mut state = TextInputState::new();
    let range = state.text_range();
    state.replace_range(range, "ba");
    assert_eq!(state.value(), "ba");
    assert_eq!(state.text_range(), 2..2);

    let composition = 0..state.value().len();
    state.replace_range(composition, "把");
    assert_eq!(state.value(), "把");
    assert_eq!(state.text_range(), 3..3);

    state.set_value("ni");
    state.replace_range(0..2, "你");
    assert_eq!(state.value(), "你");
    assert_eq!(state.text_range(), 3..3);
    assert!(state.value().is_char_boundary(state.text_range().start));
}

#[test]
fn text_input_set_value_and_clear() {
    let mut state = TextInputState::new();
    state.set_value("hello");
    assert_eq!(state.value(), "hello");
    assert_eq!(state.text_range(), 5..5);
    state.insert("!");
    assert_eq!(state.value(), "hello!");

    state.set_value("重新设置");
    assert_eq!(state.value(), "重新设置");
    assert_eq!(state.text_range(), state.value().len()..state.value().len());

    state.clear();
    assert_eq!(state.value(), "");
    assert_eq!(state.text_range(), 0..0);
}

#[test]
fn text_input_editing_no_panic_on_empty() {
    let mut state = TextInputState::new();
    state.backspace();
    state.delete();
    state.move_left();
    state.move_right();
    state.home();
    state.end();
    assert_eq!(state.value(), "");
    assert_eq!(state.text_range(), 0..0);

    state.replace_range(10..20, "abc");
    assert_eq!(state.value(), "abc");
    assert_eq!(state.text_range(), 3..3);

    state.set_value("中");
    state.replace_range(1..2, "x");
    assert!(state.value().is_char_boundary(state.text_range().start));
    assert!(state.value().is_char_boundary(state.text_range().end));
    state.replace_range(0..100, "");
    assert_eq!(state.value(), "");
    assert_eq!(state.text_range(), 0..0);

    state.set_value("a你b");
    state.replace_range(2..2, "Z");
    assert!(state.value().is_char_boundary(state.text_range().start));
    assert!(state.value().is_char_boundary(state.text_range().end));
}
