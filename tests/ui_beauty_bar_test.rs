use rustps::ui::beauty_bar::{
    beauty_from_fraction, format_beauty, format_tone, fraction_from_beauty, fraction_from_tone,
    tone_from_fraction,
};

use rustps::ui::control_row::{
    PANEL_INNER_WIDTH, ROW_GAP, ROW_HEIGHT, ROW_LABEL_WIDTH, ROW_TRACK_WIDTH, ROW_VALUE_WIDTH,
    panel_height, row_total_width,
};

#[test]
fn beauty_tab_fits_minimum_window() {
    // 单列面板：标签 + 滑块 + 数值恰好铺满内容宽度
    assert_eq!(row_total_width(), PANEL_INNER_WIDTH);
    assert_eq!(
        ROW_LABEL_WIDTH + ROW_GAP * 2.0 + ROW_TRACK_WIDTH + ROW_VALUE_WIDTH,
        PANEL_INNER_WIDTH
    );
    // 9 行参数各占一行，高度由行数推导
    assert_eq!(panel_height(9), 9.0 * ROW_HEIGHT + 8.0 * ROW_GAP);
    assert!(panel_height(9) < 644.0, "panel height must fit window");
}

#[test]
fn beauty_fraction_mapping_roundtrip() {
    assert_eq!(fraction_from_beauty(-1.0), 0.0);
    assert_eq!(fraction_from_beauty(0.0), 0.0);
    assert_eq!(fraction_from_beauty(0.5), 0.5);
    assert_eq!(fraction_from_beauty(1.0), 1.0);
    assert_eq!(fraction_from_beauty(2.0), 1.0);
    assert_eq!(beauty_from_fraction(-1.0), 0.0);
    assert_eq!(beauty_from_fraction(2.0), 1.0);
    assert_eq!(beauty_from_fraction(0.31), 0.3);
    assert_eq!(beauty_from_fraction(0.33), 0.35);
    for value in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
        assert_eq!(beauty_from_fraction(fraction_from_beauty(value)), value);
    }

    assert_eq!(fraction_from_tone(-1.0), 0.0);
    assert_eq!(fraction_from_tone(0.0), 0.5);
    assert_eq!(fraction_from_tone(1.0), 1.0);
    assert_eq!(fraction_from_tone(-2.0), 0.0);
    assert_eq!(fraction_from_tone(2.0), 1.0);
    assert_eq!(tone_from_fraction(0.0), -1.0);
    assert_eq!(tone_from_fraction(0.5), 0.0);
    assert_eq!(tone_from_fraction(1.0), 1.0);
    assert_eq!(tone_from_fraction(-1.0), -1.0);
    assert_eq!(tone_from_fraction(2.0), 1.0);
    assert_eq!(tone_from_fraction(0.33), -0.35);
    for value in [-1.0_f32, -0.5, 0.0, 0.25, 0.5, 1.0] {
        assert_eq!(tone_from_fraction(fraction_from_tone(value)), value);
    }
}

#[test]
fn beauty_format_matches_sign() {
    assert_eq!(format_beauty(0.0), "0.00");
    assert_eq!(format_beauty(0.25), "0.25");
    assert_eq!(format_beauty(0.5), "0.50");
    assert_eq!(format_beauty(1.0), "1.00");

    assert_eq!(format_tone(0.0), "0.00");
    assert_eq!(format_tone(0.5), "+0.50");
    assert_eq!(format_tone(-0.25), "-0.25");
    assert_eq!(format_tone(0.1), "+0.10");
    assert_eq!(format_tone(-1.0), "-1.00");
    assert_eq!(format_tone(0.004), "0.00");
}
