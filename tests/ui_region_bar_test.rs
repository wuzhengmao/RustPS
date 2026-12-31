use rustps::ui::region_bar::{
    format_region_exposure, format_region_feather, fraction_from_region_exposure,
    fraction_from_region_feather, region_exposure_from_fraction, region_feather_from_fraction,
};

use rustps::ui::control_row::{
    PANEL_INNER_WIDTH, ROW_GAP, ROW_HEIGHT, ROW_LABEL_WIDTH, ROW_TRACK_WIDTH, ROW_VALUE_WIDTH,
    panel_height, row_total_width,
};

#[test]
fn region_tab_fits_minimum_window() {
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
fn region_fraction_mapping_roundtrip() {
    assert_eq!(fraction_from_region_exposure(-5.0), 0.0);
    assert_eq!(fraction_from_region_exposure(5.0), 1.0);
    assert_eq!(fraction_from_region_exposure(0.0), 0.5);
    assert_eq!(region_exposure_from_fraction(0.0), -5.0);
    assert_eq!(region_exposure_from_fraction(0.5), 0.0);
    assert_eq!(region_exposure_from_fraction(1.0), 5.0);
    assert_eq!(region_exposure_from_fraction(0.73), 2.3);
    assert_eq!(region_exposure_from_fraction(-1.0), -5.0);
    assert_eq!(region_exposure_from_fraction(2.0), 5.0);
    assert_eq!(fraction_from_region_exposure(-10.0), 0.0);
    assert_eq!(fraction_from_region_exposure(10.0), 1.0);
    for ev in [-5.0_f32, 0.0, 1.5, 5.0] {
        assert_eq!(
            region_exposure_from_fraction(fraction_from_region_exposure(ev)),
            ev
        );
    }

    assert_eq!(fraction_from_region_feather(0.0), 0.0);
    assert_eq!(fraction_from_region_feather(25.0), 0.5);
    assert_eq!(fraction_from_region_feather(50.0), 1.0);
    assert_eq!(region_feather_from_fraction(0.0), 0.0);
    assert_eq!(region_feather_from_fraction(0.5), 25.0);
    assert_eq!(region_feather_from_fraction(1.0), 50.0);
    assert_eq!(region_feather_from_fraction(0.013), 1.0);
    for feather in [0.0_f32, 10.0, 25.0, 50.0] {
        assert_eq!(
            region_feather_from_fraction(fraction_from_region_feather(feather)),
            feather
        );
    }
}

#[test]
fn region_format_matches_sign() {
    assert_eq!(format_region_exposure(0.0), "0.00");
    assert_eq!(format_region_exposure(0.5), "+0.50");
    assert_eq!(format_region_exposure(-0.25), "-0.25");
    assert_eq!(format_region_feather(0.0), "0");
    assert_eq!(format_region_feather(12.0), "12");
    assert_eq!(format_region_feather(50.0), "50");
}
