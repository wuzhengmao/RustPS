//! v0.2.20 颈肩体态界面（美体页签 8 行）的界面契约测试。

use rustps::ui::control_row::{
    PANEL_INNER_WIDTH, ROW_GAP, ROW_HEIGHT, ValueField, panel_height, row_total_width, value_range,
};
use rustps::ui::face_shape_bar::{format_signed, fraction_from_signed, signed_from_fraction};

const NECK_FIELDS: [(ValueField, &str, &str); 4] = [
    (ValueField::BodyNeck, "body-neck", "颈部"),
    (ValueField::BodyShoulders, "body-shoulders", "肩宽"),
    (ValueField::BodyTrapezius, "body-trapezius", "斜方肌"),
    (ValueField::BodyArms, "body-arms", "手臂"),
];

#[test]
fn neck_value_fields_follow_long_legs_and_keep_all() {
    let long_legs = ValueField::BodyLongLegs.index();
    for (offset, (field, id, label)) in NECK_FIELDS.iter().enumerate() {
        assert_eq!(field.index(), long_legs + 1 + offset, "{field:?} 顺序不符");
        assert_eq!(field.id(), *id);
        assert_eq!(field.label(), *label);
        let (min, max, step) = value_range(*field);
        assert_eq!((min, max, step), (-1.0, 1.0, 0.05), "{field:?} 范围不符");
        assert!(ValueField::ALL.contains(field), "{field:?} 应包含在 ALL 中");
    }
    assert_eq!(
        ValueField::MakeupLipstick.index(),
        long_legs + 1 + NECK_FIELDS.len(),
        "4 个颈肩字段应插在长腿之后、妆容之前"
    );
}

#[test]
fn neck_slider_conversion_is_signed_and_roundtrips() {
    for value in [
        -1.0_f32, -0.75, -0.5, -0.3, -0.25, -0.05, 0.0, 0.05, 0.25, 0.3, 0.5, 0.75, 1.0,
    ] {
        assert_eq!(
            signed_from_fraction(fraction_from_signed(value)),
            value,
            "{value} 往返后应一致"
        );
    }
    assert_eq!(fraction_from_signed(-1.0), 0.0);
    assert_eq!(fraction_from_signed(1.0), 1.0);
    assert_eq!(format_signed(0.0), "0.00");
    assert_eq!(format_signed(0.45), "+0.45");
    assert_eq!(format_signed(-0.6), "-0.60");
    assert_eq!(format_signed(0.004), "0.00");
}

#[test]
fn body_panel_height_matches_eight_rows() {
    assert_eq!(row_total_width(), PANEL_INNER_WIDTH);
    assert_eq!(
        panel_height(8),
        8.0 * ROW_HEIGHT + 7.0 * ROW_GAP,
        "8 行面板高度公式不符"
    );
    assert_eq!(panel_height(8), 312.0);
    assert!(
        panel_height(8) < 644.0,
        "8 行美体面板应能放入窗口高度内滚动"
    );
}
