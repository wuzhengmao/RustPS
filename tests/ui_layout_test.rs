use rustps::ui::layout::{
    CHAT_PANEL_MIN_WIDTH, CHAT_PANEL_REEXPAND_WIDTH, CHAT_PANEL_WIDTH, MIN_WINDOW_WIDTH,
    chat_panel_width, clamp_chat_width, left_column_width, min_preview_width, sidebar_panel_width,
    sidebar_rail_width, toggle_hint, total_width,
};
use rustps::ui::sidebar::{SIDEBAR_PANEL_WIDTH, SIDEBAR_RAIL_WIDTH};

#[test]
fn layout_expanded_columns_match_design_widths() {
    assert_eq!(SIDEBAR_RAIL_WIDTH, 68.0);
    assert_eq!(SIDEBAR_PANEL_WIDTH, 340.0);
    assert_eq!(CHAT_PANEL_WIDTH, 380.0);
    assert_eq!(MIN_WINDOW_WIDTH, 1024.0);
    assert_eq!(CHAT_PANEL_REEXPAND_WIDTH, 300.0);
    assert_eq!(CHAT_PANEL_MIN_WIDTH, 260.0);

    assert_eq!(sidebar_rail_width(false), 68.0);
    assert_eq!(sidebar_panel_width(false), 340.0);
    assert_eq!(left_column_width(false), 408.0);
    assert_eq!(chat_panel_width(false), 380.0);
}

#[test]
fn collapsed_columns_take_zero_width() {
    assert_eq!(sidebar_rail_width(true), 0.0);
    assert_eq!(sidebar_panel_width(true), 0.0);
    assert_eq!(left_column_width(true), 0.0);
    assert_eq!(chat_panel_width(true), 0.0);
}

#[test]
fn total_width_fits_minimum_window() {
    assert_eq!(total_width(false, false), 788.0);
    assert_eq!(total_width(true, false), 380.0);
    assert_eq!(total_width(false, true), 408.0);
    assert_eq!(total_width(true, true), 0.0);
    for (sidebar_collapsed, chat_collapsed) in
        [(false, false), (true, false), (false, true), (true, true)]
    {
        assert!(
            total_width(sidebar_collapsed, chat_collapsed) <= MIN_WINDOW_WIDTH,
            "非预览列宽度不得超过最小窗口宽度"
        );
    }
}

#[test]
fn min_preview_width_matches_total_width() {
    for (sidebar_collapsed, chat_collapsed) in
        [(false, false), (true, false), (false, true), (true, true)]
    {
        let expected = (MIN_WINDOW_WIDTH - total_width(sidebar_collapsed, chat_collapsed)).max(0.0);
        assert_eq!(
            min_preview_width(sidebar_collapsed, chat_collapsed),
            expected
        );
    }
    // 两侧都展开时画布 236；收起任一侧后扩大；都收折时占满最小窗口。
    assert_eq!(min_preview_width(false, false), 236.0);
    assert_eq!(min_preview_width(false, true), 616.0);
    assert_eq!(min_preview_width(true, false), 644.0);
    assert_eq!(min_preview_width(true, true), 1024.0);
}

#[test]
fn chat_width_is_clamped_to_minimum() {
    assert_eq!(clamp_chat_width(0.0), CHAT_PANEL_MIN_WIDTH);
    assert_eq!(clamp_chat_width(100.0), CHAT_PANEL_MIN_WIDTH);
    assert_eq!(clamp_chat_width(CHAT_PANEL_MIN_WIDTH), CHAT_PANEL_MIN_WIDTH);
    assert_eq!(clamp_chat_width(CHAT_PANEL_WIDTH), CHAT_PANEL_WIDTH);
    // 非有限值回落到最小宽度。
    assert_eq!(clamp_chat_width(f32::NAN), CHAT_PANEL_MIN_WIDTH);
    assert_eq!(clamp_chat_width(f32::INFINITY), CHAT_PANEL_MIN_WIDTH);

    // 收折切换按钮的 tooltip 文案随状态变化。
    assert_eq!(toggle_hint(false, "工具栏"), "收起工具栏");
    assert_eq!(toggle_hint(true, "工具栏"), "展开工具栏");
    assert_eq!(toggle_hint(false, "AI 助手"), "收起 AI 助手");
    assert_eq!(toggle_hint(true, "AI 助手"), "展开 AI 助手");
}
