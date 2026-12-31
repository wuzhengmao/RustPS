use rustps::ui::adjust_bar::{ADJUST_BAR_HEIGHT, REGION_BAR_HEIGHT};
use rustps::ui::region_bar::{
    REGION_TRACK_WIDTH, REGION_VALUE_WIDTH, format_region_exposure, format_region_feather,
    fraction_from_region_exposure, fraction_from_region_feather, region_exposure_from_fraction,
    region_feather_from_fraction,
};

#[test]
fn region_tab_fits_minimum_window() {
    assert_eq!(REGION_TRACK_WIDTH, 30.0);
    assert_eq!(REGION_VALUE_WIDTH, 36.0);
    assert_eq!(REGION_BAR_HEIGHT, 112.0);
    assert_eq!(ADJUST_BAR_HEIGHT, 48.0);

    let tabs = 38.0 * 8.0 + 52.0 + 8.0 * 4.0;
    assert_eq!(tabs, 388.0);
    let content = 28.0 + 4.0 + 30.0 + 4.0 + 36.0 + 8.0 + 28.0 + 4.0 + 30.0 + 4.0 + 36.0;
    assert_eq!(content, 212.0);
    let total = 32.0 + tabs + 12.0 + content;
    assert_eq!(total, 644.0);
    assert!(
        total <= 644.0,
        "adjust bar width {total} exceeds minimum preview column 644"
    );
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
