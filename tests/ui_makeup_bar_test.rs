use rustps::ui::control_row::{
    PANEL_INNER_WIDTH, ROW_GAP, ROW_HEIGHT, ROW_LABEL_WIDTH, ROW_TRACK_WIDTH, ROW_VALUE_WIDTH,
    ValueField, panel_height, row_total_width, value_range,
};
use rustps::ui::makeup_bar::{format_unit, fraction_from_unit, unit_from_fraction};

#[test]
fn makeup_bar_fraction_and_value_roundtrip() {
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
fn makeup_bar_formats_unit_values() {
    assert_eq!(format_unit(0.0), "0.00");
    assert_eq!(format_unit(0.5), "0.50");
    assert_eq!(format_unit(1.0), "1.00");
    assert_eq!(format_unit(0.25), "0.25");
}

#[test]
fn makeup_value_fields_defined() {
    let cases = [
        (ValueField::MakeupLipstick, "makeup-lipstick", "口红"),
        (ValueField::MakeupBlush, "makeup-blush", "腮红"),
        (ValueField::MakeupEyeshadow, "makeup-eyeshadow", "眼影"),
        (ValueField::MakeupContour, "makeup-contour", "修容"),
        (ValueField::MakeupHighlight, "makeup-highlight", "高光"),
    ];
    for (field, id, label) in cases {
        assert_eq!(field.id(), id, "{field:?}");
        assert_eq!(field.label(), label, "{field:?}");
        assert_eq!(value_range(field), (0.0, 1.0, 0.05), "{field:?}");
        assert!(ValueField::ALL.contains(&field), "{field:?} 应包含在 ALL 中");
    }
    let start = ValueField::ALL
        .iter()
        .position(|field| *field == ValueField::MakeupLipstick)
        .expect("MakeupLipstick 应在 ALL 中");
    let slice = &ValueField::ALL[start..start + 5];
    let expected = [
        ValueField::MakeupLipstick,
        ValueField::MakeupBlush,
        ValueField::MakeupEyeshadow,
        ValueField::MakeupContour,
        ValueField::MakeupHighlight,
    ];
    assert_eq!(slice, expected);
}

#[test]
fn makeup_panel_height_matches_rows() {
    assert_eq!(row_total_width(), PANEL_INNER_WIDTH);
    assert_eq!(
        ROW_LABEL_WIDTH + ROW_GAP * 2.0 + ROW_TRACK_WIDTH + ROW_VALUE_WIDTH,
        PANEL_INNER_WIDTH
    );
    assert_eq!(panel_height(5), 5.0 * ROW_HEIGHT + 4.0 * ROW_GAP);
    assert_eq!(panel_height(5), 192.0);
    assert!(panel_height(5) < 644.0, "panel height must fit window");
}
