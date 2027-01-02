//! 类别面板美体页签：瘦身/瘦腰/瘦腿/长腿与颈部/肩宽/斜方肌/手臂八行滑块，重置独占一行。

use gpui::prelude::*;
use gpui::{IntoElement, div, px};

use crate::app::App;
use crate::engine::BodyShape;
use crate::ui::control_row::{
    ROW_GAP, RowContext, ValueField, button_row, panel_button, slider_row,
};
use crate::ui::face_shape_bar::{format_signed, fraction_from_signed};
use crate::ui::theme::Theme;

/// 把 0..=1 的单位值映射到滑块位置比例。
pub fn fraction_from_unit(value: f32) -> f32 {
    value.clamp(0.0, 1.0)
}

/// 把滑块位置比例映射回 0..=1 的单位值（步进 0.05）。
pub fn unit_from_fraction(fraction: f32) -> f32 {
    (fraction.clamp(0.0, 1.0) * 20.0).round() / 20.0
}

/// 格式化美体数值文本：无符号两位小数（`0.00`）。
pub fn format_unit(value: f32) -> String {
    format!("{value:.2}")
}

/// 渲染美体页签：八行参数 + 一行按钮。
pub fn render(
    shape: BodyShape,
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
            ValueField::BodySlim,
            fraction_from_unit(shape.slim_body),
            format_unit(shape.slim_body),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::BodyWaist,
            fraction_from_unit(shape.slim_waist),
            format_unit(shape.slim_waist),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::BodyLegs,
            fraction_from_unit(shape.slim_legs),
            format_unit(shape.slim_legs),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::BodyLongLegs,
            fraction_from_unit(shape.long_legs),
            format_unit(shape.long_legs),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::BodyNeck,
            fraction_from_signed(shape.neck),
            format_signed(shape.neck),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::BodyShoulders,
            fraction_from_signed(shape.shoulders),
            format_signed(shape.shoulders),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::BodyTrapezius,
            fraction_from_signed(shape.trapezius),
            format_signed(shape.trapezius),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::BodyArms,
            fraction_from_signed(shape.arms),
            format_signed(shape.arms),
            row,
            palette,
            cx,
        ))
        .child(button_row().child(panel_button(
            "body-reset",
            "重置",
            palette,
            cx,
            App::reset_body,
        )))
}
