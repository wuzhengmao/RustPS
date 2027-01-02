//! v0.2.19 发际线与额头界面（脸型页签 22 行）的界面契约测试。

use rustps::ui::control_row::{
    PANEL_INNER_WIDTH, ROW_GAP, ROW_HEIGHT, ValueField, panel_height, row_total_width, value_range,
};
use rustps::ui::face_shape_bar::{format_signed, fraction_from_signed, signed_from_fraction};

const FOREHEAD_FIELDS: [(ValueField, &str, &str); 4] = [
    (ValueField::FaceForeheadHeight, "face-forehead-height", "额头高度"),
    (ValueField::FaceHairline, "face-hairline", "发际线"),
    (ValueField::FaceTemples, "face-temples", "太阳穴"),
    (ValueField::FaceCrown, "face-crown", "颅顶高度"),
];

#[test]
fn forehead_value_fields_follow_lips_and_keep_all() {
    let lips = ValueField::FaceLips.index();
    for (offset, (field, id, label)) in FOREHEAD_FIELDS.iter().enumerate() {
        assert_eq!(field.index(), lips + 1 + offset, "{field:?} 顺序不符");
        assert_eq!(field.id(), *id);
        assert_eq!(field.label(), *label);
        let (min, max, step) = value_range(*field);
        assert_eq!((min, max, step), (-1.0, 1.0, 0.05), "{field:?} 范围不符");
        assert!(ValueField::ALL.contains(field), "{field:?} 应包含在 ALL 中");
    }
    assert_eq!(
        ValueField::BodySlim.index(),
        lips + 1 + FOREHEAD_FIELDS.len(),
        "4 个发际线与额头字段应插在唇厚之后、瘦身之前"
    );
}

#[test]
fn forehead_slider_conversion_is_signed_and_roundtrips() {
    for value in [-1.0_f32, -0.75, -0.5, -0.3, -0.25, -0.05, 0.0, 0.05, 0.25, 0.3, 0.5, 0.75, 1.0] {
        assert_eq!(
            signed_from_fraction(fraction_from_signed(value)),
            value,
            "{value} 往返不一致"
        );
    }
    // 0.05 步进共 21 档：任意滑块位置都落在 0.05 网格上。
    for step in 0..=20 {
        let fraction = step as f32 / 20.0;
        let value = signed_from_fraction(fraction);
        assert!(
            (value * 20.0 - (value * 20.0).round()).abs() < 1e-3,
            "{fraction} -> {value} 不在 0.05 网格上"
        );
    }
    assert_eq!(format_signed(0.0), "0.00");
    assert_eq!(format_signed(0.45), "+0.45");
    assert_eq!(format_signed(-0.35), "-0.35");
    assert_eq!(format_signed(1.0), "+1.00");
    assert_eq!(format_signed(-1.0), "-1.00");
}

#[test]
fn forehead_panel_height_and_width() {
    assert_eq!(panel_height(22), 22.0 * ROW_HEIGHT + 21.0 * ROW_GAP);
    assert_eq!(panel_height(22), 872.0);
    assert!(panel_height(22) > panel_height(18));
    // 22 行面板超出最小窗口高度，由 adjust-panel-scroll 滚动承载。
    assert!(
        panel_height(22) > 644.0,
        "22 行面板应超出最小窗口高度，依赖滚动"
    );
    assert_eq!(row_total_width(), PANEL_INNER_WIDTH);
}
