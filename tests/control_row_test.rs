use gpui::{Bounds, point, px, size};

use rustps::ui::control_row::{
    BUTTON_ROW_HEIGHT, PANEL_INNER_WIDTH, PANEL_PADDING, ROW_GAP, ROW_HEIGHT, ROW_LABEL_WIDTH,
    ROW_TRACK_WIDTH, ROW_VALUE_WIDTH, ValueField, fraction_in_bounds, number_input_text,
    panel_height, parse_number, row_total_width, value_range,
};
use rustps::ui::sidebar::SIDEBAR_PANEL_WIDTH;

#[test]
fn control_row_constants_match_panel_width() {
    assert_eq!(PANEL_INNER_WIDTH, 316.0);
    assert_eq!(PANEL_PADDING, 12.0);
    assert_eq!(ROW_LABEL_WIDTH, 56.0);
    assert_eq!(ROW_VALUE_WIDTH, 56.0);
    assert_eq!(ROW_GAP, 8.0);
    assert_eq!(ROW_TRACK_WIDTH, 188.0);
    assert_eq!(ROW_HEIGHT, 32.0);
    assert_eq!(BUTTON_ROW_HEIGHT, 30.0);
    // 面板宽 340 减去左右内边距 12 × 2 即内容宽度。
    assert_eq!(SIDEBAR_PANEL_WIDTH - 2.0 * PANEL_PADDING, PANEL_INNER_WIDTH);
    assert_eq!(
        ROW_TRACK_WIDTH,
        PANEL_INNER_WIDTH - ROW_LABEL_WIDTH - ROW_VALUE_WIDTH - 2.0 * ROW_GAP
    );
}

#[test]
fn row_total_width_equals_inner_width() {
    assert_eq!(row_total_width(), PANEL_INNER_WIDTH);
    assert_eq!(
        ROW_LABEL_WIDTH + ROW_GAP + ROW_TRACK_WIDTH + ROW_GAP + ROW_VALUE_WIDTH,
        PANEL_INNER_WIDTH
    );
}

#[test]
fn panel_height_counts_rows_and_gaps() {
    assert_eq!(panel_height(0), 0.0);
    assert_eq!(panel_height(1), ROW_HEIGHT);
    assert_eq!(panel_height(2), 2.0 * ROW_HEIGHT + ROW_GAP);
    assert_eq!(panel_height(3), 3.0 * ROW_HEIGHT + 2.0 * ROW_GAP);
    assert_eq!(panel_height(4), 4.0 * ROW_HEIGHT + 3.0 * ROW_GAP);
    assert!(panel_height(4) < 644.0);
}

#[test]
fn fraction_in_bounds_clamps_to_unit_range() {
    let bounds = Bounds::new(point(px(100.0), px(0.0)), size(px(200.0), px(12.0)));
    assert_eq!(fraction_in_bounds(bounds, px(100.0)), 0.0);
    assert_eq!(fraction_in_bounds(bounds, px(200.0)), 0.5);
    assert_eq!(fraction_in_bounds(bounds, px(300.0)), 1.0);
    // 超出轨道左右边界时钳制到 0..=1。
    assert_eq!(fraction_in_bounds(bounds, px(0.0)), 0.0);
    assert_eq!(fraction_in_bounds(bounds, px(500.0)), 1.0);
}

#[test]
fn fraction_in_bounds_handles_zero_width() {
    let zero = Bounds::new(point(px(40.0), px(0.0)), size(px(0.0), px(12.0)));
    assert_eq!(fraction_in_bounds(zero, px(40.0)), 0.0);
    assert_eq!(fraction_in_bounds(zero, px(999.0)), 0.0);
    assert_eq!(fraction_in_bounds(Bounds::default(), px(10.0)), 0.0);
}

#[test]
fn parse_number_clamps_and_quantizes_by_step() {
    assert_eq!(parse_number("1.5", -5.0, 5.0, 0.05), Some(1.5));
    assert_eq!(parse_number(" 90 ", -5.0, 5.0, 0.05), Some(5.0));
    assert_eq!(parse_number("-99", 0.0, 100.0, 1.0), Some(0.0));
    assert_eq!(parse_number("+0.5", -5.0, 5.0, 0.05), Some(0.5));
    // 按步进四舍五入量化。
    assert_eq!(parse_number("6523", 2000.0, 50000.0, 50.0), Some(6500.0));
    assert_eq!(parse_number("0.33", 0.0, 1.0, 0.05), Some(0.35));
    assert_eq!(parse_number("0.30", 0.0, 1.0, 0.05), Some(0.3));
    // 量化后再次钳制，不会越过上下界。
    let quantized = parse_number("4.99", -5.0, 5.0, 0.05).unwrap();
    assert!((-5.0..=5.0).contains(&quantized));
}

#[test]
fn parse_number_rejects_invalid_input() {
    assert_eq!(parse_number("", -5.0, 5.0, 0.05), None);
    assert_eq!(parse_number("   ", -5.0, 5.0, 0.05), None);
    assert_eq!(parse_number("abc", -5.0, 5.0, 0.05), None);
    assert_eq!(parse_number("1.5.5", -5.0, 5.0, 0.05), None);
    assert_eq!(parse_number("NaN", -5.0, 5.0, 0.05), None);
    assert_eq!(parse_number("inf", -5.0, 5.0, 0.05), None);
    assert_eq!(parse_number("-inf", -5.0, 5.0, 0.05), None);
    // 界值非法（min > max 或非有限）同样拒绝。
    assert_eq!(parse_number("1.0", 5.0, 0.0, 0.05), None);
    assert_eq!(parse_number("1.0", f32::NAN, 5.0, 0.05), None);
    assert_eq!(parse_number("1.0", 0.0, f32::INFINITY, 0.05), None);
}

#[test]
fn number_input_text_matches_step_precision() {
    // 步进 0.05（< 0.1）保留两位小数。
    assert_eq!(number_input_text(ValueField::Exposure, 0.5), "0.50");
    assert_eq!(number_input_text(ValueField::Exposure, -1.25), "-1.25");
    // 步进 1.0 保留整数。
    assert_eq!(number_input_text(ValueField::Temperature, 6500.0), "6500");
    assert_eq!(number_input_text(ValueField::LevelsBlack, 128.0), "128");
    // 步进 0.01 保留两位小数。
    assert_eq!(number_input_text(ValueField::Tint, 0.25), "0.25");
    assert_eq!(number_input_text(ValueField::DetailDenoise, 0.1), "0.10");
    // 非有限值返回空串。
    assert_eq!(number_input_text(ValueField::Exposure, f32::NAN), "");
    // 每个字段都有合法的取值范围与正步进。
    for field in ValueField::ALL {
        let (min, max, step) = value_range(*field);
        assert!(min.is_finite() && max.is_finite() && min < max, "{field:?}");
        assert!(step > 0.0, "{field:?}");
    }
}
