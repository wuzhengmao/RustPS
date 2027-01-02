use rustps::ui::background_blur_bar::{
    format_strength, fraction_from_strength, strength_from_fraction,
};
use rustps::ui::control_row::{
    PANEL_INNER_WIDTH, ROW_GAP, ROW_HEIGHT, ROW_LABEL_WIDTH, ROW_TRACK_WIDTH, ROW_VALUE_WIDTH,
    ValueField, panel_height, row_total_width, value_range,
};

#[test]
fn background_blur_bar_fraction_and_value_roundtrip() {
    assert_eq!(fraction_from_strength(-1.0), 0.0);
    assert_eq!(fraction_from_strength(0.5), 0.5);
    assert_eq!(fraction_from_strength(2.0), 1.0);

    assert_eq!(strength_from_fraction(-1.0), 0.0);
    assert_eq!(strength_from_fraction(2.0), 1.0);
    assert_eq!(strength_from_fraction(0.31), 0.3);
    assert_eq!(strength_from_fraction(0.33), 0.35);
    for value in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
        assert_eq!(strength_from_fraction(fraction_from_strength(value)), value);
    }
}

#[test]
fn background_blur_bar_formats_strength() {
    assert_eq!(format_strength(0.0), "0.00");
    assert_eq!(format_strength(0.5), "0.50");
    assert_eq!(format_strength(1.0), "1.00");
    assert_eq!(format_strength(0.25), "0.25");
}

#[test]
fn background_blur_value_field_defined() {
    let field = ValueField::BackgroundBlur;
    assert_eq!(field.id(), "background-blur");
    assert_eq!(field.label(), "虚化");
    assert_eq!(value_range(field), (0.0, 1.0, 0.05));
    assert!(ValueField::ALL.contains(&field));
    assert_eq!(ValueField::ALL.last(), Some(&ValueField::MeshWarpStrength));
}

#[test]
fn background_blur_panel_height_matches_rows() {
    assert_eq!(row_total_width(), PANEL_INNER_WIDTH);
    assert_eq!(
        ROW_LABEL_WIDTH + ROW_GAP * 2.0 + ROW_TRACK_WIDTH + ROW_VALUE_WIDTH,
        PANEL_INNER_WIDTH
    );
    assert_eq!(panel_height(1), ROW_HEIGHT);
    assert_eq!(panel_height(1), 32.0);
    assert!(panel_height(1) < 644.0, "panel height must fit window");
}
