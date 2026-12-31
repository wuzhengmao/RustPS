//! 类别面板色阶页签：黑场/白场/伽马各一行滑块与数值，自动与重置按钮独占一行。

use gpui::prelude::*;
use gpui::{IntoElement, div, px};

use crate::app::App;
use crate::engine::levels::{
    Levels, MAX_BLACK_POINT, MAX_GAMMA, MAX_WHITE_POINT, MIN_GAMMA, MIN_WHITE_POINT,
};
use crate::ui::control_row::{
    ROW_GAP, RowContext, ValueField, button_row, panel_button, slider_row,
};
use crate::ui::theme::Theme;

/// 把黑场映射到滑块位置比例（0..=254 → 0..=1）。
pub fn fraction_from_black(black_point: f32) -> f32 {
    (black_point / MAX_BLACK_POINT).clamp(0.0, 1.0)
}

/// 把滑块位置比例映射回黑场（取整并钳制到 0..=254）。
pub fn black_from_fraction(fraction: f32) -> f32 {
    (fraction.clamp(0.0, 1.0) * MAX_BLACK_POINT).round()
}

/// 把白场映射到滑块位置比例（1..=255 → 0..=1）。
pub fn fraction_from_white(white_point: f32) -> f32 {
    ((white_point - MIN_WHITE_POINT) / (MAX_WHITE_POINT - MIN_WHITE_POINT)).clamp(0.0, 1.0)
}

/// 把滑块位置比例映射回白场（取整并钳制到 1..=255）。
pub fn white_from_fraction(fraction: f32) -> f32 {
    MIN_WHITE_POINT + (fraction.clamp(0.0, 1.0) * (MAX_WHITE_POINT - MIN_WHITE_POINT)).round()
}

/// 把伽马按对数映射到滑块位置比例（0.1..=10 → 0..=1）。
pub fn fraction_from_gamma(gamma: f32) -> f32 {
    if gamma <= 0.0 {
        return 0.0;
    }
    ((gamma / MIN_GAMMA).ln() / (MAX_GAMMA / MIN_GAMMA).ln()).clamp(0.0, 1.0)
}

/// 把滑块位置比例映射回伽马（量化到 0.05 并钳制到 0.1..=10）。
pub fn gamma_from_fraction(fraction: f32) -> f32 {
    let exponent = fraction.clamp(0.0, 1.0);
    let raw = MIN_GAMMA * (MAX_GAMMA / MIN_GAMMA).powf(exponent);
    ((raw / GAMMA_STEP).round() * GAMMA_STEP).clamp(MIN_GAMMA, MAX_GAMMA)
}

/// 伽马滑块步进。
const GAMMA_STEP: f32 = 0.05;

/// 渲染色阶页签：三行参数 + 一行按钮。
pub fn render(
    levels: Levels,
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
            ValueField::LevelsBlack,
            fraction_from_black(levels.black_point),
            format!("{:.0}", levels.black_point),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::LevelsWhite,
            fraction_from_white(levels.white_point),
            format!("{:.0}", levels.white_point),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::LevelsGamma,
            fraction_from_gamma(levels.gamma),
            format!("{:.2}", levels.gamma),
            row,
            palette,
            cx,
        ))
        .child(
            button_row()
                .child(panel_button(
                    "levels-auto",
                    "自动",
                    palette,
                    cx,
                    App::auto_levels,
                ))
                .child(panel_button(
                    "levels-reset",
                    "重置",
                    palette,
                    cx,
                    App::reset_levels,
                )),
        )
}
