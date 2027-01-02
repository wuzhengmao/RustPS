//! v0.2.22 皮肤细节界面（美颜页签 9 行）的界面契约测试。

use rustps::ui::beauty_bar::{beauty_from_fraction, format_beauty, fraction_from_beauty};
use rustps::ui::control_row::{
    PANEL_INNER_WIDTH, ROW_GAP, ROW_HEIGHT, ValueField, panel_height, row_total_width, value_range,
};

const SKIN_FIELDS: [(ValueField, &str, &str); 5] = [
    (ValueField::BeautyDarkCircles, "beauty-dark-circles", "黑眼圈"),
    (ValueField::BeautyNasolabial, "beauty-nasolabial", "法令纹"),
    (ValueField::BeautyNeckLines, "beauty-neck-lines", "颈纹"),
    (ValueField::BeautyEvenTone, "beauty-even-tone", "肤色均匀"),
    (ValueField::BeautyOilControl, "beauty-oil-control", "油光控制"),
];

#[test]
fn skin_detail_value_fields_follow_blemish_and_keep_all() {
    let blemish = ValueField::BeautyBlemish.index();
    for (offset, (field, id, label)) in SKIN_FIELDS.iter().enumerate() {
        assert_eq!(field.index(), blemish + 1 + offset, "{field:?} 顺序不符");
        assert_eq!(field.id(), *id);
        assert_eq!(field.label(), *label);
        assert_eq!(value_range(*field), (0.0, 1.0, 0.05), "{field:?} 范围不符");
        assert!(ValueField::ALL.contains(field), "{field:?} 应包含在 ALL 中");
    }
    assert_eq!(
        ValueField::FaceSlim.index(),
        blemish + 1 + SKIN_FIELDS.len(),
        "5 个皮肤细节字段应插在祛斑之后、瘦脸之前"
    );
}

#[test]
fn skin_detail_slider_conversion_roundtrips() {
    for value in [0.0_f32, 0.05, 0.2, 0.25, 0.3, 0.5, 0.75, 1.0] {
        assert_eq!(
            beauty_from_fraction(fraction_from_beauty(value)),
            value,
            "{value} 滑块换算往返不一致"
        );
    }
    assert_eq!(format_beauty(0.35), "0.35");
    assert_eq!(format_beauty(0.3), "0.30");
    assert_eq!(format_beauty(1.0), "1.00");
}

#[test]
fn skin_detail_panel_height_covers_nine_rows() {
    assert_eq!(panel_height(9), 9.0 * ROW_HEIGHT + 8.0 * ROW_GAP);
    assert_eq!(panel_height(9), 352.0);
    assert!(panel_height(9) < 644.0, "9 行面板应能放进窗口");
    assert_eq!(row_total_width(), PANEL_INNER_WIDTH);
}
