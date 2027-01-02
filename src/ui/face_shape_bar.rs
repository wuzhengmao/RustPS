//! 类别面板脸型页签：瘦脸/大眼/瘦鼻/下巴、四项轮廓、六项眼部、四项鼻唇与四项发际线额头滑块各一行，末尾为智能推荐与重置按钮行。

use gpui::prelude::*;
use gpui::{IntoElement, div, px};

use crate::app::App;
use crate::engine::FaceShape;
use crate::ui::control_row::{
    ROW_GAP, RowContext, ValueField, button_row, panel_button, slider_row,
};
use crate::ui::theme::Theme;

/// 「智能推荐」按钮的元素 id。
pub const FACE_RECOMMEND_ID: &str = "face-recommend";

/// 把 0..=1 的单位值映射到滑块位置比例。
pub fn fraction_from_unit(value: f32) -> f32 {
    value.clamp(0.0, 1.0)
}

/// 把滑块位置比例映射回 0..=1 的单位值（步进 0.05）。
pub fn unit_from_fraction(fraction: f32) -> f32 {
    (fraction.clamp(0.0, 1.0) * 20.0).round() / 20.0
}

/// 把下巴值映射到滑块位置比例（-1..=1 → 0..=1）。
pub fn fraction_from_chin(value: f32) -> f32 {
    ((value + 1.0) / 2.0).clamp(0.0, 1.0)
}

/// 把滑块位置比例映射回下巴值（步进 0.05）。
pub fn chin_from_fraction(fraction: f32) -> f32 {
    let raw = fraction.clamp(0.0, 1.0) * 2.0 - 1.0;
    (raw * 20.0).round() / 20.0
}

/// 把有符号参数值映射到滑块位置比例（-1..=1 → 0..=1）。
pub fn fraction_from_signed(value: f32) -> f32 {
    if value.is_nan() {
        return 0.5;
    }
    ((value.clamp(-1.0, 1.0) + 1.0) / 2.0).clamp(0.0, 1.0)
}

/// 把滑块位置比例映射回有符号参数值（步进 0.05）。
pub fn signed_from_fraction(fraction: f32) -> f32 {
    ((fraction.clamp(0.0, 1.0) * 2.0 - 1.0) / 0.05).round() * 0.05
}

/// 格式化瘦脸/大眼/瘦鼻数值文本：无符号两位小数（`0.00`）。
pub fn format_unit(value: f32) -> String {
    format!("{value:.2}")
}

/// 格式化下巴数值文本：`0.00` / `+0.50` / `-0.25`。
pub fn format_chin(value: f32) -> String {
    if value.abs() < 0.005 {
        "0.00".to_string()
    } else {
        format!("{value:+.2}")
    }
}

/// 格式化有符号轮廓数值文本：`0.00` / `+0.50` / `-0.25`。
pub fn format_signed(value: f32) -> String {
    if value.abs() < 0.005 {
        "0.00".to_string()
    } else {
        format!("{value:+.2}")
    }
}

/// 渲染脸型页签：二十二行参数 + 一行按钮。
pub fn render(
    shape: FaceShape,
    palette: &'static Theme,
    row: &RowContext,
    cx: &mut Context<App>,
) -> impl IntoElement + use<> {
    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .w_full()
        .gap(px(ROW_GAP))
        .child(slider_row(
            ValueField::FaceSlim,
            fraction_from_unit(shape.slim_face),
            format_unit(shape.slim_face),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::FaceEyes,
            fraction_from_unit(shape.big_eyes),
            format_unit(shape.big_eyes),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::FaceNose,
            fraction_from_unit(shape.slim_nose),
            format_unit(shape.slim_nose),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::FaceChin,
            fraction_from_chin(shape.chin),
            format_chin(shape.chin),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::FaceCheekbones,
            fraction_from_signed(shape.cheekbones),
            format_signed(shape.cheekbones),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::FacePhiltrum,
            fraction_from_signed(shape.philtrum),
            format_signed(shape.philtrum),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::FaceJawline,
            fraction_from_signed(shape.jawline),
            format_signed(shape.jawline),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::FaceBrows,
            fraction_from_signed(shape.brows),
            format_signed(shape.brows),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::FaceEyeSpacing,
            fraction_from_signed(shape.eye_spacing),
            format_signed(shape.eye_spacing),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::FaceInnerCorner,
            fraction_from_signed(shape.inner_corner),
            format_signed(shape.inner_corner),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::FaceOuterCorner,
            fraction_from_signed(shape.outer_corner),
            format_signed(shape.outer_corner),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::FaceLowerLid,
            fraction_from_signed(shape.lower_lid),
            format_signed(shape.lower_lid),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::FaceAegyoSal,
            fraction_from_signed(shape.aegyo_sal),
            format_signed(shape.aegyo_sal),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::FaceEyeBags,
            fraction_from_signed(shape.eye_bags),
            format_signed(shape.eye_bags),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::FaceNoseWidth,
            fraction_from_signed(shape.nose_width),
            format_signed(shape.nose_width),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::FaceNoseLength,
            fraction_from_signed(shape.nose_length),
            format_signed(shape.nose_length),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::FaceMouthCorner,
            fraction_from_signed(shape.mouth_corner),
            format_signed(shape.mouth_corner),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::FaceLips,
            fraction_from_signed(shape.lips),
            format_signed(shape.lips),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::FaceForeheadHeight,
            fraction_from_signed(shape.forehead_height),
            format_signed(shape.forehead_height),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::FaceHairline,
            fraction_from_signed(shape.hairline),
            format_signed(shape.hairline),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::FaceTemples,
            fraction_from_signed(shape.temples),
            format_signed(shape.temples),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::FaceCrown,
            fraction_from_signed(shape.crown),
            format_signed(shape.crown),
            row,
            palette,
            cx,
        ))
        .child(
            button_row()
                .child(panel_button(
                    FACE_RECOMMEND_ID,
                    "智能推荐",
                    palette,
                    cx,
                    App::apply_face_recommendation,
                ))
                .child(panel_button(
                    "face-reset",
                    "重置",
                    palette,
                    cx,
                    App::reset_face_shape,
                )),
        )
}
