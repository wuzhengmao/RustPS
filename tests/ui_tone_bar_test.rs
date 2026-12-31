use rustps::ui::adjust_bar::{ADJUST_BAR_HEIGHT, TONE_BAR_HEIGHT};
use rustps::ui::tone_bar::{
    TONE_TRACK_WIDTH, TONE_VALUE_WIDTH, format_tone, fraction_from_tone, tone_from_fraction,
};

#[test]
fn tone_tab_fits_minimum_window() {
    assert_eq!(TONE_TRACK_WIDTH, 48.0);
    assert_eq!(TONE_VALUE_WIDTH, 36.0);
    assert_eq!(TONE_BAR_HEIGHT, 84.0);
    assert_eq!(ADJUST_BAR_HEIGHT, 48.0);

    let tabs = 46.0 * 7.0 + 60.0 + 7.0 * 4.0;
    assert_eq!(tabs, 410.0);
    let content = 28.0 + TONE_TRACK_WIDTH + TONE_VALUE_WIDTH + 4.0 + 44.0;
    assert_eq!(content, 160.0);
    let total = 32.0 + tabs + 12.0 + content;
    assert_eq!(total, 614.0);
    assert!(
        total <= 644.0,
        "adjust bar width {total} exceeds minimum preview column 644"
    );
}

#[test]
fn tone_fraction_mapping_roundtrip() {
    for value in [-1.0_f32, 0.0, 0.5, 1.0] {
        assert_eq!(tone_from_fraction(fraction_from_tone(value)), value);
    }
    assert_eq!(tone_from_fraction(0.5), 0.0);
    assert_eq!(tone_from_fraction(0.0), -1.0);
    assert_eq!(tone_from_fraction(1.0), 1.0);
    assert_eq!(tone_from_fraction(-1.0), -1.0);
    assert_eq!(tone_from_fraction(2.0), 1.0);
    assert_eq!(fraction_from_tone(-10.0), 0.0);
    assert_eq!(fraction_from_tone(10.0), 1.0);
}

#[test]
fn tone_format_matches_sign() {
    assert_eq!(format_tone(0.0), "0.00");
    assert_eq!(format_tone(0.5), "+0.50");
    assert_eq!(format_tone(-0.25), "-0.25");
}
