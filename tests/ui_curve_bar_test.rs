use rustps::ui::curve_bar::{curve_value_from_fraction, fraction_from_curve_value};

use rustps::ui::control_row::{
    BUTTON_ROW_HEIGHT, PANEL_INNER_WIDTH, PANEL_PADDING, ROW_GAP, ROW_HEIGHT, ROW_LABEL_WIDTH,
    ROW_TRACK_WIDTH, ROW_VALUE_WIDTH, panel_height, row_total_width,
};
use rustps::ui::sidebar::SIDEBAR_PANEL_WIDTH;

#[test]
fn curve_tab_fits_minimum_window() {
    // 单列面板：标签 + 滑块 + 数值恰好铺满内容宽度
    assert_eq!(row_total_width(), PANEL_INNER_WIDTH);
    assert_eq!(
        ROW_LABEL_WIDTH + ROW_GAP * 2.0 + ROW_TRACK_WIDTH + ROW_VALUE_WIDTH,
        PANEL_INNER_WIDTH
    );
    // 3 行参数各占一行，高度由行数推导
    assert_eq!(panel_height(3), 3.0 * ROW_HEIGHT + 2.0 * ROW_GAP);
    assert!(panel_height(3) < 644.0, "panel height must fit window");
}

#[test]
fn curve_fraction_mapping_roundtrip() {
    assert_eq!(
        curve_value_from_fraction(fraction_from_curve_value(0.0)),
        0.0
    );
    assert_eq!(
        curve_value_from_fraction(fraction_from_curve_value(128.0)),
        128.0
    );
    assert_eq!(
        curve_value_from_fraction(fraction_from_curve_value(255.0)),
        255.0
    );

    for fraction in [-1.0, 2.0] {
        let value = curve_value_from_fraction(fraction);
        assert!(value.is_finite(), "value {value} should be finite");
        assert!(
            (0.0..=255.0).contains(&value),
            "value {value} should stay in [0, 255]"
        );
    }
}

#[test]
fn curve_bar_constants_match_design() {
    assert_eq!(ROW_HEIGHT, 32.0);
    assert_eq!(BUTTON_ROW_HEIGHT, 30.0);
    assert_eq!(PANEL_PADDING, 12.0);
    assert_eq!(SIDEBAR_PANEL_WIDTH - 2.0 * PANEL_PADDING, PANEL_INNER_WIDTH);
}
