use rustps::ui::adjust_bar::{ADJUST_BAR_HEIGHT, CURVE_BAR_HEIGHT};
use rustps::ui::curve_bar::{
    CURVE_TRACK_WIDTH, CURVE_VALUE_WIDTH, curve_value_from_fraction, fraction_from_curve_value,
};

#[test]
fn curve_tab_fits_minimum_window() {
    let tabs = 46.0 + 60.0 + 46.0 + 46.0 + 46.0 + 46.0 + 5.0 * 4.0;
    assert_eq!(tabs, 310.0);
    let content =
        28.0 + CURVE_TRACK_WIDTH + CURVE_VALUE_WIDTH + 12.0 + 28.0 + CURVE_TRACK_WIDTH + CURVE_VALUE_WIDTH;
    assert_eq!(content, 284.0);
    let total = 32.0 + tabs + 12.0 + content;
    assert_eq!(total, 638.0);
    assert!(
        total <= 644.0,
        "adjust bar width {total} exceeds minimum preview column 644"
    );

    assert!(CURVE_TRACK_WIDTH <= 64.0);
    assert!(CURVE_VALUE_WIDTH <= 44.0);
    assert_eq!(CURVE_BAR_HEIGHT, 84.0);
}

#[test]
fn curve_fraction_mapping_roundtrip() {
    assert_eq!(curve_value_from_fraction(fraction_from_curve_value(0.0)), 0.0);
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
    assert_eq!(CURVE_TRACK_WIDTH, 64.0);
    assert_eq!(CURVE_VALUE_WIDTH, 44.0);
    assert_eq!(CURVE_BAR_HEIGHT, 84.0);
    assert_eq!(ADJUST_BAR_HEIGHT, 48.0);
}
