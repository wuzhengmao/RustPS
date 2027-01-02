//! v0.2.17 眼部精修界面（脸型页签 14 行）的界面契约测试。

use rustps::ui::control_row::{
    PANEL_INNER_WIDTH, ROW_GAP, ROW_HEIGHT, ValueField, panel_height, row_total_width, value_range,
};
use rustps::ui::face_shape_bar::{format_signed, fraction_from_signed, signed_from_fraction};

const EYE_FIELDS: [(ValueField, &str, &str); 6] = [
    (ValueField::FaceEyeSpacing, "face-eye-spacing", "眼距"),
    (ValueField::FaceInnerCorner, "face-inner-corner", "开眼角"),
    (ValueField::FaceOuterCorner, "face-outer-corner", "眼尾"),
    (ValueField::FaceLowerLid, "face-lower-lid", "眼睑下至"),
    (ValueField::FaceAegyoSal, "face-aegyo-sal", "卧蚕"),
    (ValueField::FaceEyeBags, "face-eye-bags", "眼袋"),
];

#[test]
fn eye_value_fields_follow_brows_and_keep_all() {
    let brows = ValueField::FaceBrows.index();
    for (offset, (field, id, label)) in EYE_FIELDS.iter().enumerate() {
        assert_eq!(field.index(), brows + 1 + offset, "{field:?} 顺序不符");
        assert_eq!(field.id(), *id);
        assert_eq!(field.label(), *label);
        let (min, max, step) = value_range(*field);
        assert_eq!((min, max, step), (-1.0, 1.0, 0.05), "{field:?} 范围不符");
        assert!(ValueField::ALL.contains(field), "{field:?} 应包含在 ALL 中");
    }
    // 眉形之后依次是 6 个眼部字段、4 个鼻唇字段（v0.2.18）与 4 个发际线与额头字段（v0.2.19），其后才是瘦身。
    let nose_lip = [
        ValueField::FaceNoseWidth,
        ValueField::FaceNoseLength,
        ValueField::FaceMouthCorner,
        ValueField::FaceLips,
    ];
    for (offset, field) in nose_lip.iter().enumerate() {
        assert_eq!(
            field.index(),
            brows + 1 + EYE_FIELDS.len() + offset,
            "{field:?} 顺序不符"
        );
    }
    let head = [
        ValueField::FaceForeheadHeight,
        ValueField::FaceHairline,
        ValueField::FaceTemples,
        ValueField::FaceCrown,
    ];
    for (offset, field) in head.iter().enumerate() {
        assert_eq!(
            field.index(),
            brows + 1 + EYE_FIELDS.len() + nose_lip.len() + offset,
            "{field:?} 顺序不符"
        );
    }
    assert_eq!(
        ValueField::BodySlim.index(),
        brows + 1 + EYE_FIELDS.len() + nose_lip.len() + head.len(),
        "眼部、鼻唇与发际线额头字段应插在眉形之后、瘦身之前"
    );
}

#[test]
fn eye_slider_conversion_is_signed_and_roundtrips() {
    assert_eq!(fraction_from_signed(-1.0), 0.0);
    assert_eq!(fraction_from_signed(0.0), 0.5);
    assert_eq!(fraction_from_signed(1.0), 1.0);
    assert_eq!(signed_from_fraction(0.5), 0.0);
    assert_eq!(signed_from_fraction(1.0), 1.0);
    assert_eq!(signed_from_fraction(0.0), -1.0);

    for value in [-1.0_f32, -0.75, -0.5, -0.25, -0.05, 0.0, 0.05, 0.25, 0.5, 0.75, 1.0] {
        assert_eq!(
            signed_from_fraction(fraction_from_signed(value)),
            value,
            "{value} 往返不一致"
        );
    }
    // 任意滑块位置（0.05 步进共 21 档）都应落到 0.05 网格上并保持位置。
    for step in 0..=20 {
        let fraction = step as f32 / 20.0;
        let value = signed_from_fraction(fraction);
        assert!(
            (value * 20.0 - (value * 20.0).round()).abs() < 1e-3,
            "{fraction} -> {value} 不在 0.05 网格上"
        );
        assert!(
            (fraction_from_signed(value) - fraction).abs() < 1e-5,
            "滑块位置 {fraction} 往返偏移为 {}",
            fraction_from_signed(value)
        );
    }

    assert_eq!(format_signed(0.0), "0.00");
    assert_eq!(format_signed(0.05), "+0.05");
    assert_eq!(format_signed(-0.05), "-0.05");
    assert_eq!(format_signed(1.0), "+1.00");
    assert_eq!(format_signed(-1.0), "-1.00");
}

#[test]
fn eye_panel_fits_window_and_keeps_width() {
    assert_eq!(panel_height(14), 14.0 * ROW_HEIGHT + 13.0 * ROW_GAP);
    assert!(panel_height(14) > panel_height(8), "页面应比 8 行更高");
    assert!(panel_height(14) < 644.0, "14 行面板必须能放进最小窗口");
    // 18 行面板（v0.2.18 追加 4 个鼻唇控件）超出最小窗口高度，由 adjust-panel-scroll 滚动。
    assert_eq!(panel_height(18), 18.0 * ROW_HEIGHT + 17.0 * ROW_GAP);
    assert!(panel_height(18) > panel_height(14));
    assert!(panel_height(18) < 768.0, "18 行内容高度应小于最小窗口高度");
    // 22 行面板（v0.2.19 追加 4 个发际线与额头控件）同样超出窗口，由 adjust-panel-scroll 滚动。
    assert_eq!(panel_height(22), 22.0 * ROW_HEIGHT + 21.0 * ROW_GAP);
    assert!(panel_height(22) > panel_height(18));
    assert_eq!(row_total_width(), PANEL_INNER_WIDTH);
}
