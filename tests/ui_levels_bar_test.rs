use rustps::ui::levels_bar::{
    black_from_fraction, fraction_from_black, fraction_from_gamma, fraction_from_white,
    gamma_from_fraction, white_from_fraction,
};

use rustps::ui::control_row::{
    PANEL_INNER_WIDTH, ROW_GAP, ROW_HEIGHT, ROW_LABEL_WIDTH, ROW_TRACK_WIDTH, ROW_VALUE_WIDTH,
    panel_height, row_total_width,
};

fn assert_close(actual: f32, expected: f32, tolerance: f32, message: &str) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{message}: actual {actual}, expected {expected}"
    );
}

#[test]
fn levels_tab_fits_minimum_window() {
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
fn levels_fraction_mapping_roundtrip() {
    assert_eq!(black_from_fraction(fraction_from_black(0.0)), 0.0);
    assert_eq!(black_from_fraction(fraction_from_black(126.0)), 126.0);
    assert_eq!(black_from_fraction(fraction_from_black(254.0)), 254.0);

    assert_eq!(white_from_fraction(fraction_from_white(1.0)), 1.0);
    assert_eq!(white_from_fraction(fraction_from_white(128.0)), 128.0);
    assert_eq!(white_from_fraction(fraction_from_white(255.0)), 255.0);

    assert_close(gamma_from_fraction(0.0), 0.1, 0.06, "gamma at 0");
    assert_close(gamma_from_fraction(1.0), 10.0, 0.06, "gamma at 1");
    assert_close(gamma_from_fraction(0.5), 1.0, 0.06, "gamma at 0.5");

    assert_eq!(fraction_from_gamma(0.0), 0.0);
    for fraction in [-1.0, 2.0] {
        let gamma = gamma_from_fraction(fraction);
        assert!(gamma.is_finite(), "gamma {gamma} should be finite");
        assert!(
            (0.1..=10.0).contains(&gamma),
            "gamma {gamma} should stay in [0.1, 10]"
        );
    }
}
