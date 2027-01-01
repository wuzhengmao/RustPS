//! 类别面板虚化页签：虚化强度一行滑块，重置独占一行。

use gpui::prelude::*;
use gpui::{IntoElement, div, px};

use crate::app::App;
use crate::engine::BackgroundBlur;
use crate::ui::control_row::{
    ROW_GAP, RowContext, ValueField, button_row, panel_button, slider_row,
};
use crate::ui::theme::Theme;

/// 把 0..=1 的虚化强度映射到滑块位置比例。
pub fn fraction_from_strength(strength: f32) -> f32 {
    strength.clamp(0.0, 1.0)
}

/// 把滑块位置比例映射回 0..=1 的虚化强度（步进 0.05）。
pub fn strength_from_fraction(fraction: f32) -> f32 {
    (fraction.clamp(0.0, 1.0) * 20.0).round() / 20.0
}

/// 格式化虚化强度文本：无符号两位小数（`0.00`）。
pub fn format_strength(strength: f32) -> String {
    format!("{strength:.2}")
}

/// 渲染虚化页签：一行参数 + 一行按钮。
pub fn render(
    blur: BackgroundBlur,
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
            ValueField::BackgroundBlur,
            fraction_from_strength(blur.strength),
            format_strength(blur.strength),
            row,
            palette,
            cx,
        ))
        .child(button_row().child(panel_button(
            "blur-reset",
            "重置",
            palette,
            cx,
            App::reset_background_blur,
        )))
}
