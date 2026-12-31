//! 类别面板细节页签：锐化/降噪各一行滑块与数值，重置按钮独占一行。

use gpui::prelude::*;
use gpui::{IntoElement, div, px};

use crate::app::App;
use crate::engine::detail::{Detail, MAX_DENOISE_STRENGTH, MAX_SHARPEN_AMOUNT};
use crate::ui::control_row::{
    ROW_GAP, RowContext, ValueField, button_row, panel_button, slider_row,
};
use crate::ui::theme::Theme;

const SHARPEN_STEP: f32 = 0.05;
const DENOISE_STEP: f32 = 0.01;

/// 把锐化强度映射到滑块位置比例（0..=3 → 0..=1）。
pub fn fraction_from_sharpen(amount: f32) -> f32 {
    (amount / MAX_SHARPEN_AMOUNT).clamp(0.0, 1.0)
}

/// 把滑块位置比例映射回锐化强度（量化到 0.05 并钳制到 0..=3）。
pub fn sharpen_from_fraction(fraction: f32) -> f32 {
    ((fraction.clamp(0.0, 1.0) * MAX_SHARPEN_AMOUNT / SHARPEN_STEP).round() * SHARPEN_STEP)
        .clamp(0.0, MAX_SHARPEN_AMOUNT)
}

/// 把降噪强度映射到滑块位置比例（0..=1 → 0..=1）。
pub fn fraction_from_denoise(strength: f32) -> f32 {
    strength.clamp(0.0, MAX_DENOISE_STRENGTH)
}

/// 把滑块位置比例映射回降噪强度（量化到 0.01 并钳制到 0..=1）。
pub fn denoise_from_fraction(fraction: f32) -> f32 {
    ((fraction.clamp(0.0, 1.0) / DENOISE_STEP).round() * DENOISE_STEP)
        .clamp(0.0, MAX_DENOISE_STRENGTH)
}

/// 渲染细节页签：两行参数 + 一行按钮。
pub fn render(
    detail: Detail,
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
            ValueField::DetailSharpen,
            fraction_from_sharpen(detail.sharpen_amount),
            format!("{:.2}", detail.sharpen_amount),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::DetailDenoise,
            fraction_from_denoise(detail.denoise_strength),
            format!("{:.2}", detail.denoise_strength),
            row,
            palette,
            cx,
        ))
        .child(button_row().child(panel_button(
            "detail-reset",
            "重置",
            palette,
            cx,
            App::reset_detail,
        )))
}
