use rustps::ui::cutout_bar::{
    cutout_toggle_label, feather_from_fraction, fraction_from_feather, fraction_from_tolerance,
    tolerance_from_fraction,
};

use rustps::ui::control_row::{
    PANEL_INNER_WIDTH, ROW_GAP, ROW_HEIGHT, ROW_LABEL_WIDTH, ROW_TRACK_WIDTH, ROW_VALUE_WIDTH,
    panel_height, row_total_width,
};

#[test]
fn cutout_tab_fits_minimum_window() {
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
fn cutout_fraction_mapping_roundtrip() {
    for tolerance in [0.0_f32, 30.0, 100.0] {
        assert_eq!(
            tolerance_from_fraction(fraction_from_tolerance(tolerance)),
            tolerance
        );
    }
    for feather in [0.0_f32, 5.0, 10.0] {
        assert_eq!(
            feather_from_fraction(fraction_from_feather(feather)),
            feather
        );
    }
    for tolerance in 0..=100 {
        let value = tolerance as f32;
        assert_eq!(
            tolerance_from_fraction(fraction_from_tolerance(value)),
            value
        );
    }
    for feather in 0..=10 {
        let value = feather as f32;
        assert_eq!(feather_from_fraction(fraction_from_feather(value)), value);
    }
    assert_eq!(fraction_from_tolerance(0.0), 0.0);
    assert_eq!(fraction_from_tolerance(100.0), 1.0);
    assert_eq!(fraction_from_feather(0.0), 0.0);
    assert_eq!(fraction_from_feather(10.0), 1.0);

    for fraction in [-1.0_f32, 2.0] {
        let tolerance = tolerance_from_fraction(fraction);
        assert!(
            tolerance.is_finite(),
            "tolerance {tolerance} should be finite"
        );
        assert!(
            (0.0..=100.0).contains(&tolerance),
            "tolerance {tolerance} out of range"
        );
        assert_eq!(
            tolerance.fract(),
            0.0,
            "tolerance {tolerance} should be integer"
        );
        let feather = feather_from_fraction(fraction);
        assert!(feather.is_finite(), "feather {feather} should be finite");
        assert!(
            (0.0..=10.0).contains(&feather),
            "feather {feather} out of range"
        );
        assert_eq!(feather.fract(), 0.0, "feather {feather} should be integer");
    }
    assert_eq!(fraction_from_tolerance(-10.0), 0.0);
    assert_eq!(fraction_from_tolerance(200.0), 1.0);
    assert_eq!(fraction_from_feather(-1.0), 0.0);
    assert_eq!(fraction_from_feather(20.0), 1.0);
}

#[test]
fn cutout_toggle_label_matches_enabled() {
    assert_eq!(cutout_toggle_label(false), "启用抠图");
    assert_eq!(cutout_toggle_label(true), "关闭抠图");
}
