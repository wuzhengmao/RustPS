//! v0.2.21 妆容增强界面（妆容页签 10 行）的界面契约测试。

use rustps::ui::control_row::{
    PANEL_INNER_WIDTH, ROW_GAP, ROW_HEIGHT, ValueField, panel_height, row_total_width, value_range,
};
use rustps::ui::makeup_bar::{format_unit, fraction_from_unit, unit_from_fraction};

const ENHANCE_FIELDS: [(ValueField, &str, &str); 5] = [
    (ValueField::MakeupDoubleEyelid, "makeup-double-eyelid", "双眼皮"),
    (ValueField::MakeupBrows, "makeup-brows", "眉毛"),
    (ValueField::MakeupNoseShadow, "makeup-nose-shadow", "鼻影"),
    (ValueField::MakeupHairlineShadow, "makeup-hairline-shadow", "发际线阴影"),
    (ValueField::MakeupContacts, "makeup-contacts", "美瞳"),
];

#[test]
fn makeup_enhance_value_fields_follow_highlight_and_keep_all() {
    let highlight = ValueField::MakeupHighlight.index();
    for (offset, (field, id, label)) in ENHANCE_FIELDS.iter().enumerate() {
        assert_eq!(field.index(), highlight + 1 + offset, "{field:?} 顺序不符");
        assert_eq!(field.id(), *id);
        assert_eq!(field.label(), *label);
        assert_eq!(value_range(*field), (0.0, 1.0, 0.05), "{field:?} 范围不符");
        assert!(ValueField::ALL.contains(field), "{field:?} 应包含在 ALL 中");
    }
    assert_eq!(
        ValueField::BackgroundBlur.index(),
        highlight + 1 + ENHANCE_FIELDS.len(),
        "5 个妆容增强字段应插在高光之后、背景虚化之前"
    );
}

#[test]
fn makeup_enhance_slider_conversion_roundtrips() {
    for value in [0.0_f32, 0.05, 0.2, 0.25, 0.3, 0.5, 0.75, 1.0] {
        assert_eq!(
            unit_from_fraction(fraction_from_unit(value)),
            value,
            "{value} 滑块换算往返不一致"
        );
    }
    assert_eq!(format_unit(0.35), "0.35");
    assert_eq!(format_unit(0.3), "0.30");
    assert_eq!(format_unit(1.0), "1.00");
}

#[test]
fn makeup_enhance_panel_height_covers_ten_rows() {
    assert_eq!(panel_height(10), 10.0 * ROW_HEIGHT + 9.0 * ROW_GAP);
    assert_eq!(panel_height(10), 392.0);
    assert!(panel_height(10) < 644.0, "10 行面板应能放进窗口");
    assert_eq!(row_total_width(), PANEL_INNER_WIDTH);
}
