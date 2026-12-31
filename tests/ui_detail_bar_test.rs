use rustps::ui::adjust_bar::ADJUST_BAR_HEIGHT;
use rustps::ui::detail_bar::{
    DETAIL_TRACK_WIDTH, DETAIL_VALUE_WIDTH, denoise_from_fraction, fraction_from_denoise,
    fraction_from_sharpen, sharpen_from_fraction,
};

#[test]
fn detail_tab_fits_minimum_window() {
    assert!(DETAIL_TRACK_WIDTH <= 56.0);
    assert!(DETAIL_VALUE_WIDTH <= 44.0);

    let tabs = (28.0 + 16.0 + 2.0)
        + (42.0 + 16.0 + 2.0)
        + (28.0 + 16.0 + 2.0)
        + (28.0 + 16.0 + 2.0)
        + (28.0 + 16.0 + 2.0)
        + 4.0 * 4.0;
    assert_eq!(tabs, 260.0);
    let content = 28.0
        + DETAIL_TRACK_WIDTH
        + DETAIL_VALUE_WIDTH
        + 12.0
        + 28.0
        + DETAIL_TRACK_WIDTH
        + DETAIL_VALUE_WIDTH
        + 12.0
        + (28.0 + 16.0 + 2.0);
    assert_eq!(content, 326.0);
    let total = 32.0 + tabs + 12.0 + content;
    assert_eq!(total, 630.0);
    assert!(
        total <= 644.0,
        "adjust bar width {total} exceeds minimum preview column 644"
    );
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
        assert!((0.0..=3.0).contains(&sharpen), "sharpen {sharpen} out of range");
        let denoise = denoise_from_fraction(fraction);
        assert!(denoise.is_finite(), "denoise {denoise} should be finite");
        assert!((0.0..=1.0).contains(&denoise), "denoise {denoise} out of range");
    }
}

#[test]
fn detail_bar_constants_match_design() {
    assert_eq!(DETAIL_TRACK_WIDTH, 56.0);
    assert_eq!(DETAIL_VALUE_WIDTH, 44.0);
    assert_eq!(ADJUST_BAR_HEIGHT, 48.0);
}
