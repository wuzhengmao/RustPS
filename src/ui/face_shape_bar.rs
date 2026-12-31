//! 类别面板脸型页签：瘦脸/大眼/瘦鼻/下巴各一行滑块，重置独占一行。

use gpui::prelude::*;
use gpui::{IntoElement, div, px};

use crate::app::App;
use crate::engine::FaceShape;
use crate::ui::control_row::{
    ROW_GAP, RowContext, ValueField, button_row, panel_button, slider_row,
};
use crate::ui::theme::Theme;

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

/// 渲染脸型页签：四行参数 + 一行按钮。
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
        .child(button_row().child(panel_button(
            "face-reset",
            "重置",
            palette,
            cx,
            App::reset_face_shape,
        )))
}
