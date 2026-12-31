//! 类别面板曲线页签：暗部/中间调/高光各一行滑块与数值，重置按钮独占一行。

use gpui::prelude::*;
use gpui::{IntoElement, div, px};

use crate::app::App;
use crate::engine::curve::Curve;
use crate::ui::control_row::{
    ROW_GAP, RowContext, ValueField, button_row, panel_button, slider_row,
};
use crate::ui::theme::Theme;

/// 把曲线输出值映射到滑块位置比例（0..=255 → 0..=1）。
pub fn fraction_from_curve_value(value: f32) -> f32 {
    (value / 255.0).clamp(0.0, 1.0)
}

/// 把滑块位置比例映射回曲线输出值（取整并钳制到 0..=255）。
pub fn curve_value_from_fraction(fraction: f32) -> f32 {
    (fraction.clamp(0.0, 1.0) * 255.0).round()
}

/// 渲染曲线页签：三行参数 + 一行按钮。
pub fn render(
    curve: Curve,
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
            ValueField::CurveShadows,
            fraction_from_curve_value(curve.shadows),
            format!("{:.0}", curve.shadows),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::CurveMidtones,
            fraction_from_curve_value(curve.midtones),
            format!("{:.0}", curve.midtones),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::CurveHighlights,
            fraction_from_curve_value(curve.highlights),
            format!("{:.0}", curve.highlights),
            row,
            palette,
            cx,
        ))
        .child(button_row().child(panel_button(
            "curve-reset",
            "重置",
            palette,
            cx,
            App::reset_curve,
        )))
}
