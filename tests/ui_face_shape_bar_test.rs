use rustps::ui::adjust_bar::ADJUST_BAR_HEIGHT;
use rustps::ui::face_shape_bar::{
    FACE_BAR_HEIGHT, FACE_TRACK_WIDTH, FACE_VALUE_WIDTH, chin_from_fraction, format_chin,
    format_unit, fraction_from_chin, fraction_from_unit, unit_from_fraction,
};

#[test]
fn face_shape_tab_fits_minimum_window() {
    assert_eq!(FACE_TRACK_WIDTH, 28.0);
    assert_eq!(FACE_VALUE_WIDTH, 36.0);
    assert_eq!(FACE_BAR_HEIGHT, 112.0);
    assert_eq!(ADJUST_BAR_HEIGHT, 48.0);

    let tabs = 10.0 * 30.0 + 44.0 + 10.0 * 4.0;
    assert_eq!(tabs, 384.0);
    let content = 2.0 * (28.0 + 4.0 + FACE_TRACK_WIDTH + 4.0 + FACE_VALUE_WIDTH) + 8.0;
    assert_eq!(content, 208.0);
    let total = 32.0 + tabs + 12.0 + content;
    assert_eq!(total, 636.0);
    assert!(
        total <= 644.0,
        "adjust bar width {total} exceeds minimum preview column 644"
    );
}

#[test]
fn face_shape_fraction_mapping_roundtrip() {
    assert_eq!(fraction_from_unit(-1.0), 0.0);
    assert_eq!(fraction_from_unit(0.5), 0.5);
    assert_eq!(fraction_from_unit(2.0), 1.0);
    assert_eq!(unit_from_fraction(-1.0), 0.0);
    assert_eq!(unit_from_fraction(2.0), 1.0);
    assert_eq!(unit_from_fraction(0.31), 0.3);
    assert_eq!(unit_from_fraction(0.33), 0.35);
    for value in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
        assert_eq!(unit_from_fraction(fraction_from_unit(value)), value);
    }

    assert_eq!(fraction_from_chin(-1.0), 0.0);
    assert_eq!(fraction_from_chin(0.0), 0.5);
    assert_eq!(fraction_from_chin(1.0), 1.0);
    assert_eq!(chin_from_fraction(0.0), -1.0);
    assert_eq!(chin_from_fraction(0.5), 0.0);
    assert_eq!(chin_from_fraction(1.0), 1.0);
    assert_eq!(chin_from_fraction(0.33), -0.35);
    for value in [-1.0_f32, -0.5, 0.0, 0.25, 0.5, 1.0] {
        assert_eq!(chin_from_fraction(fraction_from_chin(value)), value);
    }
}

#[test]
fn face_shape_format_matches_sign() {
    assert_eq!(format_unit(0.0), "0.00");
    assert_eq!(format_unit(0.5), "0.50");
    assert_eq!(format_unit(1.0), "1.00");

    assert_eq!(format_chin(0.0), "0.00");
    assert_eq!(format_chin(0.5), "+0.50");
    assert_eq!(format_chin(-0.25), "-0.25");
    assert_eq!(format_chin(0.004), "0.00");
    assert_eq!(format_chin(-1.0), "-1.00");
}
