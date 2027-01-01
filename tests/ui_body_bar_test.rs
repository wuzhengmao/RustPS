use rustps::ui::body_bar::{fraction_from_unit, format_unit, unit_from_fraction};
use rustps::ui::control_row::{
    PANEL_INNER_WIDTH, ROW_GAP, ROW_HEIGHT, ROW_LABEL_WIDTH, ROW_TRACK_WIDTH, ROW_VALUE_WIDTH,
    ValueField, panel_height, row_total_width, value_range,
};

#[test]
fn body_bar_fraction_and_value_roundtrip() {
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
}

#[test]
fn body_bar_formats_unit_values() {
    assert_eq!(format_unit(0.0), "0.00");
    assert_eq!(format_unit(0.5), "0.50");
    assert_eq!(format_unit(1.0), "1.00");
    assert_eq!(format_unit(0.25), "0.25");
}

#[test]
fn body_value_fields_defined() {
    let cases = [
        (ValueField::BodySlim, "body-slim", "瘦身"),
        (ValueField::BodyWaist, "body-waist", "瘦腰"),
        (ValueField::BodyLegs, "body-legs", "瘦腿"),
        (ValueField::BodyLongLegs, "body-long-legs", "长腿"),
    ];
    for (field, id, label) in cases {
        assert_eq!(field.id(), id, "{field:?}");
        assert_eq!(field.label(), label, "{field:?}");
        assert_eq!(value_range(field), (0.0, 1.0, 0.05), "{field:?}");
        assert!(ValueField::ALL.contains(&field), "{field:?} 应包含在 ALL 中");
    }
    let start = ValueField::ALL
        .iter()
        .position(|field| *field == ValueField::BodySlim)
        .expect("BodySlim 应在 ALL 中");
    let slice = &ValueField::ALL[start..start + 4];
    let expected = [
        ValueField::BodySlim,
        ValueField::BodyWaist,
        ValueField::BodyLegs,
        ValueField::BodyLongLegs,
    ];
    assert_eq!(slice, expected);
}

#[test]
fn body_panel_height_matches_rows() {
    assert_eq!(row_total_width(), PANEL_INNER_WIDTH);
    assert_eq!(
        ROW_LABEL_WIDTH + ROW_GAP * 2.0 + ROW_TRACK_WIDTH + ROW_VALUE_WIDTH,
        PANEL_INNER_WIDTH
    );
    assert_eq!(panel_height(4), 4.0 * ROW_HEIGHT + 3.0 * ROW_GAP);
    assert_eq!(panel_height(4), 152.0);
    assert!(panel_height(4) < 644.0, "panel height must fit window");
}
