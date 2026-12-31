use rustps::ui::adjust_bar::{ADJUST_BAR_HEIGHT, CUTOUT_BAR_HEIGHT};
use rustps::ui::cutout_bar::{
    CUTOUT_TRACK_WIDTH, CUTOUT_VALUE_WIDTH, cutout_toggle_label, feather_from_fraction,
    fraction_from_feather, fraction_from_tolerance, tolerance_from_fraction,
};

#[test]
fn cutout_tab_fits_minimum_window() {
    assert_eq!(CUTOUT_TRACK_WIDTH, 48.0);
    assert_eq!(CUTOUT_VALUE_WIDTH, 36.0);
    assert_eq!(CUTOUT_BAR_HEIGHT, 84.0);
    assert_eq!(ADJUST_BAR_HEIGHT, 48.0);

    let tabs = 46.0 + 60.0 + 46.0 + 46.0 + 46.0 + 46.0 + 46.0 + 6.0 * 4.0;
    assert_eq!(tabs, 360.0);
    let content = 28.0
        + CUTOUT_TRACK_WIDTH
        + CUTOUT_VALUE_WIDTH
        + 8.0
        + 28.0
        + CUTOUT_TRACK_WIDTH
        + CUTOUT_VALUE_WIDTH;
    assert_eq!(content, 232.0);
    let total = 32.0 + tabs + 12.0 + content;
    assert_eq!(total, 636.0);
    assert!(
        total <= 644.0,
        "adjust bar width {total} exceeds minimum preview column 644"
    );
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
        assert!(tolerance.is_finite(), "tolerance {tolerance} should be finite");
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
