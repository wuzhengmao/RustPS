use rustps::ui::detail_bar::{
    denoise_from_fraction, fraction_from_denoise, fraction_from_sharpen, sharpen_from_fraction,
};

use rustps::ui::control_row::{
    BUTTON_ROW_HEIGHT, PANEL_INNER_WIDTH, PANEL_PADDING, ROW_GAP, ROW_HEIGHT, ROW_LABEL_WIDTH,
    ROW_TRACK_WIDTH, ROW_VALUE_WIDTH, panel_height, row_total_width,
};
use rustps::ui::sidebar::SIDEBAR_PANEL_WIDTH;

#[test]
fn detail_tab_fits_minimum_window() {
    // 单列面板：标签 + 滑块 + 数值恰好铺满内容宽度
    assert_eq!(row_total_width(), PANEL_INNER_WIDTH);
    assert_eq!(
        ROW_LABEL_WIDTH + ROW_GAP * 2.0 + ROW_TRACK_WIDTH + ROW_VALUE_WIDTH,
        PANEL_INNER_WIDTH
    );
    // 2 行参数各占一行，高度由行数推导
    assert_eq!(panel_height(2), 2.0 * ROW_HEIGHT + 1.0 * ROW_GAP);
    assert!(panel_height(2) < 644.0, "panel height must fit window");
}

#[test]
fn detail_fraction_mapping_roundtrip() {
    assert_eq!(sharpen_from_fraction(fraction_from_sharpen(0.0)), 0.0);
    assert_eq!(sharpen_from_fraction(fraction_from_sharpen(1.5)), 1.5);
    assert_eq!(sharpen_from_fraction(fraction_from_sharpen(3.0)), 3.0);

    assert_eq!(denoise_from_fraction(fraction_from_denoise(0.0)), 0.0);
    assert_eq!(denoise_from_fraction(fraction_from_denoise(0.5)), 0.5);
    assert_eq!(denoise_from_fraction(fraction_from_denoise(1.0)), 1.0);

    for fraction in [-1.0, 2.0] {
        let sharpen = sharpen_from_fraction(fraction);
        assert!(sharpen.is_finite(), "sharpen {sharpen} should be finite");
        assert!(
            (0.0..=3.0).contains(&sharpen),
            "sharpen {sharpen} out of range"
        );
        let denoise = denoise_from_fraction(fraction);
        assert!(denoise.is_finite(), "denoise {denoise} should be finite");
        assert!(
            (0.0..=1.0).contains(&denoise),
            "denoise {denoise} out of range"
        );
    }
}

#[test]
fn detail_bar_constants_match_design() {
    assert_eq!(ROW_HEIGHT, 32.0);
    assert_eq!(BUTTON_ROW_HEIGHT, 30.0);
    assert_eq!(PANEL_PADDING, 12.0);
    assert_eq!(SIDEBAR_PANEL_WIDTH - 2.0 * PANEL_PADDING, PANEL_INNER_WIDTH);
}
