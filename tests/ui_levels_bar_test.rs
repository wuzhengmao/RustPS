use rustps::ui::adjust_bar::LEVELS_BAR_HEIGHT;
use rustps::ui::levels_bar::{
    LEVEL_TRACK_WIDTH, LEVEL_VALUE_WIDTH, black_from_fraction, fraction_from_black,
    fraction_from_gamma, fraction_from_white, gamma_from_fraction, white_from_fraction,
};

fn assert_close(actual: f32, expected: f32, tolerance: f32, message: &str) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{message}: actual {actual}, expected {expected}"
    );
}

#[test]
fn levels_tab_fits_minimum_window() {
    assert!(LEVEL_TRACK_WIDTH <= 64.0);
    assert!(LEVEL_VALUE_WIDTH <= 44.0);
    assert_eq!(LEVELS_BAR_HEIGHT, 84.0);

    let tabs = (28.0 + 16.0 + 2.0)
        + (42.0 + 16.0 + 2.0)
        + (28.0 + 16.0 + 2.0)
        + (28.0 + 16.0 + 2.0)
        + 3.0 * 4.0;
    assert_eq!(tabs, 210.0);
    let content = 28.0
        + LEVEL_TRACK_WIDTH
        + LEVEL_VALUE_WIDTH
        + 12.0
        + 28.0
        + LEVEL_TRACK_WIDTH
        + LEVEL_VALUE_WIDTH;
    assert_eq!(content, 284.0);
    let total = 32.0 + tabs + 12.0 + content;
    assert!(
        total <= 644.0,
        "adjust bar width {total} exceeds minimum preview column 644"
    );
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
