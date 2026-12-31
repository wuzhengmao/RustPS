use rustps::ui::adjust_bar::ADJUST_BAR_HEIGHT;
use rustps::ui::beauty_bar::{
    BEAUTY_BAR_HEIGHT, BEAUTY_TRACK_WIDTH, BEAUTY_VALUE_WIDTH, beauty_from_fraction, format_beauty,
    format_tone, fraction_from_beauty, fraction_from_tone, tone_from_fraction,
};

#[test]
fn beauty_tab_fits_minimum_window() {
    assert_eq!(BEAUTY_TRACK_WIDTH, 28.0);
    assert_eq!(BEAUTY_VALUE_WIDTH, 36.0);
    assert_eq!(BEAUTY_BAR_HEIGHT, 112.0);
    assert_eq!(ADJUST_BAR_HEIGHT, 48.0);

    let tabs = 9.0 * 34.0 + 48.0 + 9.0 * 4.0;
    assert_eq!(tabs, 390.0);
    let content = 2.0 * (28.0 + 4.0 + BEAUTY_TRACK_WIDTH + 4.0 + BEAUTY_VALUE_WIDTH) + 8.0;
    assert_eq!(content, 208.0);
    let total = 32.0 + tabs + 12.0 + content;
    assert_eq!(total, 642.0);
    assert!(
        total <= 644.0,
        "adjust bar width {total} exceeds minimum preview column 644"
    );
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
