//! v0.2.16 脸型页签扩展（4 个有符号轮廓控件）的界面契约测试。

use rustps::ui::control_row::{
    PANEL_INNER_WIDTH, ValueField, panel_height, row_total_width, value_range,
};
use rustps::ui::face_shape_bar::{
    format_signed, fraction_from_signed, signed_from_fraction, unit_from_fraction,
};

#[test]
fn contour_value_fields_are_signed_and_follow_face_group() {
    let chin = ValueField::FaceChin.index();
    let contour = [
        ValueField::FaceCheekbones,
        ValueField::FacePhiltrum,
        ValueField::FaceJawline,
        ValueField::FaceBrows,
    ];
    // 四个轮廓控件紧接在下巴之后；其后是 v0.2.17 的 6 个眼部控件，再之后才是瘦身。
    for (offset, field) in contour.iter().enumerate() {
        assert_eq!(field.index(), chin + 1 + offset, "{field:?} 顺序不符");
    }
    let eye = [
        ValueField::FaceEyeSpacing,
        ValueField::FaceInnerCorner,
        ValueField::FaceOuterCorner,
        ValueField::FaceLowerLid,
        ValueField::FaceAegyoSal,
        ValueField::FaceEyeBags,
    ];
    for (offset, field) in eye.iter().enumerate() {
        assert_eq!(
            field.index(),
            chin + 1 + contour.len() + offset,
            "{field:?} 顺序不符"
        );
    }
    let nose_lip = [
        ValueField::FaceNoseWidth,
        ValueField::FaceNoseLength,
        ValueField::FaceMouthCorner,
        ValueField::FaceLips,
    ];
    for (offset, field) in nose_lip.iter().enumerate() {
        assert_eq!(
            field.index(),
            chin + 1 + contour.len() + eye.len() + offset,
            "{field:?} 顺序不符"
        );
    }
    // v0.2.19 再追加 4 个发际线与额头控件，位于鼻唇之后、瘦身之前。
    let head = [
        ValueField::FaceForeheadHeight,
        ValueField::FaceHairline,
        ValueField::FaceTemples,
        ValueField::FaceCrown,
    ];
    for (offset, field) in head.iter().enumerate() {
        assert_eq!(
            field.index(),
            chin + 1 + contour.len() + eye.len() + nose_lip.len() + offset,
            "{field:?} 顺序不符"
        );
    }
    assert_eq!(
        ValueField::BodySlim.index(),
        chin + 1 + contour.len() + eye.len() + nose_lip.len() + head.len(),
        "脸型字段全部位于瘦身之前"
    );

    let ids = [
        (ValueField::FaceCheekbones, "face-cheekbones", "颧骨"),
        (ValueField::FacePhiltrum, "face-philtrum", "人中"),
        (ValueField::FaceJawline, "face-jawline", "下颌线"),
        (ValueField::FaceBrows, "face-brows", "眉形"),
    ];
    for (field, id, label) in ids {
        assert_eq!(field.id(), id);
        assert_eq!(field.label(), label);
        let (min, max, step) = value_range(field);
        assert_eq!((min, max, step), (-1.0, 1.0, 0.05), "{field:?} 范围不符");
    }
}

#[test]
fn contour_slider_conversion_is_symmetric() {
    assert_eq!(fraction_from_signed(-1.0), 0.0);
    assert_eq!(fraction_from_signed(0.0), 0.5);
    assert_eq!(fraction_from_signed(1.0), 1.0);
    assert_eq!(fraction_from_signed(-2.0), 0.0, "越界输入应夹紧");
    assert_eq!(fraction_from_signed(f32::NAN), 0.5, "非有限值应回落到中点");

    assert_eq!(signed_from_fraction(0.0), -1.0);
    assert_eq!(signed_from_fraction(0.5), 0.0);
    assert_eq!(signed_from_fraction(1.0), 1.0);
    assert_eq!(signed_from_fraction(0.33), -0.35, "应按 0.05 步进取整");
    assert_eq!(signed_from_fraction(-1.0), -1.0, "越界输入应夹紧");
    assert_eq!(signed_from_fraction(2.0), 1.0);

    for value in [-1.0_f32, -0.5, -0.05, 0.0, 0.25, 0.5, 1.0] {
        assert_eq!(
            signed_from_fraction(fraction_from_signed(value)),
            value,
            "{value} 往返不一致"
        );
    }
    // 与既有无符号换算互不影响。
    assert_eq!(unit_from_fraction(1.0), 1.0);
    assert_eq!(unit_from_fraction(0.5), 0.5);
}

#[test]
fn contour_format_shows_sign_and_panel_fits_window() {
    assert_eq!(format_signed(0.0), "0.00");
    assert_eq!(format_signed(0.5), "+0.50");
    assert_eq!(format_signed(-0.25), "-0.25");
    assert_eq!(format_signed(0.004), "0.00", "接近 0 的正值不带加号");
    assert_eq!(format_signed(-0.004), "0.00", "接近 0 的负值不带减号");
    assert_eq!(format_signed(-1.0), "-1.00");
    assert_eq!(format_signed(1.0), "+1.00");

    // 脸型页签从 8 行扩到 14 行（新增 6 个眼部控件），仍可容纳在最小窗口内；
    // v0.2.18 再扩到 18 行（新增 4 个鼻唇控件），超出窗口高度部分由 adjust-panel-scroll 滚动。
    assert!(panel_height(14) > panel_height(8));
    assert!(panel_height(14) < 644.0, "14 行面板必须能放进窗口");
    assert!(panel_height(18) > panel_height(14));
    assert_eq!(panel_height(18), 18.0 * 32.0 + 17.0 * 8.0);
    // v0.2.19 再扩到 22 行（新增 4 个发际线与额头控件），同样依赖滚动。
    assert_eq!(panel_height(22), 22.0 * 32.0 + 21.0 * 8.0);
    assert!(panel_height(22) > panel_height(18));
    assert_eq!(row_total_width(), PANEL_INNER_WIDTH);
}
