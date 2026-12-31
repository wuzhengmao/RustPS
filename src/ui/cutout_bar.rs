//! 类别面板抠图页签：启停/重置按钮一行，容差与羽化各一行滑块。

use gpui::prelude::*;
use gpui::{IntoElement, div, px};

use crate::app::App;
use crate::engine::{Cutout, MAX_FEATHER, MAX_TOLERANCE};
use crate::ui::control_row::{
    ROW_GAP, RowContext, ValueField, button_row, panel_button, slider_row,
};
use crate::ui::theme::Theme;

/// 把容差映射到滑块位置比例（0..=100 → 0..=1）。
pub fn fraction_from_tolerance(tolerance: f32) -> f32 {
    (tolerance / MAX_TOLERANCE).clamp(0.0, 1.0)
}

/// 把滑块位置比例映射回容差（取整并钳制到 0..=100）。
pub fn tolerance_from_fraction(fraction: f32) -> f32 {
    (fraction.clamp(0.0, 1.0) * MAX_TOLERANCE)
        .round()
        .clamp(0.0, MAX_TOLERANCE)
}

/// 把羽化映射到滑块位置比例（0..=10 → 0..=1）。
pub fn fraction_from_feather(feather: f32) -> f32 {
    (feather / MAX_FEATHER).clamp(0.0, 1.0)
}

/// 把滑块位置比例映射回羽化（取整并钳制到 0..=10）。
pub fn feather_from_fraction(fraction: f32) -> f32 {
    (fraction.clamp(0.0, 1.0) * MAX_FEATHER)
        .round()
        .clamp(0.0, MAX_FEATHER)
}

/// 切换按钮文案：未启用显示「启用抠图」，启用后显示「关闭抠图」。
pub fn cutout_toggle_label(enabled: bool) -> &'static str {
    if enabled {
        "关闭抠图"
    } else {
        "启用抠图"
    }
}

/// 渲染抠图页签：按钮一行 + 容差一行 + 羽化一行。
pub fn render(
    cutout: Cutout,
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
        .child(
            button_row()
                .child(panel_button(
                    "cutout-toggle",
                    cutout_toggle_label(cutout.enabled),
                    palette,
                    cx,
                    App::toggle_cutout,
                ))
                .child(panel_button(
                    "cutout-reset",
                    "重置",
                    palette,
                    cx,
                    App::reset_cutout,
                )),
        )
        .child(slider_row(
            ValueField::CutoutTolerance,
            fraction_from_tolerance(cutout.tolerance),
            format!("{:.0}", cutout.tolerance),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::CutoutFeather,
            fraction_from_feather(cutout.feather),
            format!("{:.0}", cutout.feather),
            row,
            palette,
            cx,
        ))
}
