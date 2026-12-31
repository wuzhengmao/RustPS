use rustps::ui::text_input::{
    MenuAction, TextInputState, apply_menu_action, menu_items, word_range_at,
};

fn state_with(text: &str) -> TextInputState {
    let mut state = TextInputState::new();
    state.set_value(text);
    state
}

#[test]
fn text_input_word_range_selects_word() {
    assert_eq!(word_range_at("hello world", 2), 0..5);
    assert_eq!(word_range_at("hello world", 6), 6..11);
    assert_eq!(word_range_at("hello world", 10), 6..11);
    // 下划线算词字符。
    assert_eq!(word_range_at("foo_bar baz", 1), 0..7);
    // 光标落在分隔符上：向左收拢前一个词，右侧无词字符。
    assert_eq!(word_range_at("hello world", 5), 0..5);
    // 纯符号不构成词，返回空区间。
    assert_eq!(word_range_at("a -- b", 3), 3..3);
}

#[test]
fn text_input_word_range_handles_cjk_text() {
    // 汉字属于 Unicode 字母数字，连续中文视为一个词。
    let text = "把照片调亮一点";
    let len = text.len();
    assert_eq!(len, 21);
    assert_eq!(word_range_at(text, 0), 0..len);
    assert_eq!(word_range_at(text, 6), 0..len);
    // 中英混排：只选中当前词。
    let mixed = "abc 你好 world";
    assert_eq!(word_range_at(mixed, 4), 4..10);
    assert_eq!(word_range_at(mixed, 7), 4..10);
    assert_eq!(word_range_at(mixed, 11), 11..16);
}

#[test]
fn text_input_word_range_at_edges() {
    assert_eq!(word_range_at("", 0), 0..0);
    assert_eq!(word_range_at("", 99), 0..0);
    // 偏移落在文本首尾或越界时钳制到有效范围。
    assert_eq!(word_range_at("hello", 0), 0..5);
    assert_eq!(word_range_at("hello", 5), 0..5);
    assert_eq!(word_range_at("hello", 999), 0..5);
    // 非字符边界偏移先回退到字符边界。
    assert_eq!(word_range_at("你好", 1), 0..6);
    assert_eq!(word_range_at("你好", 4), 0..6);
    // 纯非词字符：区间为空且不越界。
    assert_eq!(word_range_at("!!!", 0), 0..0);
    assert_eq!(word_range_at("!!!", 1), 1..1);
    assert_eq!(word_range_at("!!!", 3), 3..3);
}

#[test]
fn text_input_context_menu_items_reflect_state() {
    let ids: Vec<&str> = menu_items(false, true).iter().map(|item| item.id).collect();
    assert_eq!(
        ids,
        vec![
            "text-input-menu-cut",
            "text-input-menu-copy",
            "text-input-menu-paste",
            "text-input-menu-select-all",
        ]
    );
    let labels: Vec<&str> = menu_items(false, true)
        .iter()
        .map(|item| item.label)
        .collect();
    assert_eq!(labels, vec!["剪切", "复制", "粘贴", "全选"]);
    let shortcuts: Vec<&str> = menu_items(false, true)
        .iter()
        .map(|item| item.shortcut)
        .collect();
    assert_eq!(shortcuts, vec!["Ctrl+X", "Ctrl+C", "Ctrl+V", "Ctrl+A"]);

    // 普通输入框有选区：四项全部可用。
    assert!(menu_items(false, true).iter().all(|item| item.enabled));

    // 普通输入框无选区：剪切/复制禁用，粘贴与全选可用。
    let no_selection = menu_items(false, false);
    assert!(!no_selection[0].enabled);
    assert!(!no_selection[1].enabled);
    assert!(no_selection[2].enabled);
    assert!(no_selection[3].enabled);

    // 掩码输入框（API Key）：即便有选区也禁用剪切/复制。
    let masked = menu_items(true, true);
    assert!(!masked[0].enabled);
    assert!(!masked[1].enabled);
    assert!(masked[2].enabled);
    assert!(masked[3].enabled);

    // 菜单项 id 可解析回对应动作。
    assert_eq!(
        MenuAction::from_id("text-input-menu-cut"),
        Some(MenuAction::Cut)
    );
    assert_eq!(
        MenuAction::from_id("text-input-menu-copy"),
        Some(MenuAction::Copy)
    );
    assert_eq!(
        MenuAction::from_id("text-input-menu-paste"),
        Some(MenuAction::Paste)
    );
    assert_eq!(
        MenuAction::from_id("text-input-menu-select-all"),
        Some(MenuAction::SelectAll)
    );
    assert_eq!(MenuAction::from_id("unknown"), None);
}

#[test]
fn text_input_context_menu_actions_mutate_state() {
    // 先选中 "hello"。
    let mut state = state_with("hello world");
    state.set_cursor(0);
    state.extend_selection_to(5);
    assert_eq!(state.selected_text(), Some("hello"));

    // 复制：写剪贴板但不改文本。
    let outcome = apply_menu_action(&mut state, MenuAction::Copy, "", false);
    assert_eq!(outcome.clipboard_write.as_deref(), Some("hello"));
    assert!(!outcome.changed);
    assert_eq!(state.value(), "hello world");

    // 剪切：删除选区并返回被剪文本。
    let outcome = apply_menu_action(&mut state, MenuAction::Cut, "", false);
    assert_eq!(outcome.clipboard_write.as_deref(), Some("hello"));
    assert!(outcome.changed);
    assert_eq!(state.value(), " world");
    assert_eq!(state.cursor, 0);
    assert_eq!(state.selection(), None);

    // 粘贴：清洗为单行后插入光标处。
    let outcome = apply_menu_action(&mut state, MenuAction::Paste, "ab\ncd", false);
    assert!(outcome.changed);
    assert_eq!(outcome.clipboard_write, None);
    assert_eq!(state.value(), "ab cd world");

    // 空剪贴板粘贴不改变文本。
    let outcome = apply_menu_action(&mut state, MenuAction::Paste, "", false);
    assert!(!outcome.changed);
    assert_eq!(state.value(), "ab cd world");

    // 全选。
    let outcome = apply_menu_action(&mut state, MenuAction::SelectAll, "", false);
    assert!(outcome.changed);
    assert_eq!(state.selection(), Some(0..state.value().len()));

    // 掩码框禁用剪切/复制，状态保持不变。
    let mut masked = state_with("secret");
    masked.select_all();
    assert_eq!(
        apply_menu_action(&mut masked, MenuAction::Copy, "", true),
        Default::default()
    );
    assert_eq!(
        apply_menu_action(&mut masked, MenuAction::Cut, "", true),
        Default::default()
    );
    assert_eq!(masked.value(), "secret");

    // 无选区时剪切无效果。
    let mut plain = state_with("abc");
    plain.set_cursor(1);
    let outcome = apply_menu_action(&mut plain, MenuAction::Cut, "", false);
    assert_eq!(outcome, Default::default());
    assert_eq!(plain.value(), "abc");
}
