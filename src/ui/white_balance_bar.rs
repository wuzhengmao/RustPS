//! 类别面板白平衡页签：色温/色调各一行滑块与数值，自动与重置按钮独占一行。

use gpui::prelude::*;
use gpui::{IntoElement, div, px};

use crate::app::App;
use crate::ui::control_row::{
    ROW_GAP, RowContext, ValueField, button_row, panel_button, slider_row,
};
use crate::ui::theme::Theme;

/// 色温允许的最小值（K）。
pub const TEMPERATURE_MIN_K: f32 = 2000.0;
/// 色温允许的最大值（K）。
pub const TEMPERATURE_MAX_K: f32 = 50000.0;
/// 中性色温（K）。
pub const TEMPERATURE_NEUTRAL_K: f32 = 6500.0;
/// 色温滑块步进（K）。
pub const TEMPERATURE_STEP_K: f32 = 50.0;
/// 色调允许的最小值（偏绿）。
pub const TINT_MIN: f32 = -1.0;
/// 色调允许的最大值（偏洋红）。
pub const TINT_MAX: f32 = 1.0;
/// 色调滑块步进。
pub const TINT_STEP: f32 = 0.01;

/// 把色温映射到滑块位置比例（2000K 为 0.0，6500K 为 0.5，50000K 为 1.0）。
pub fn fraction_from_temperature(kelvin: f32) -> f32 {
    let kelvin = kelvin.clamp(TEMPERATURE_MIN_K, TEMPERATURE_MAX_K);
    if kelvin <= TEMPERATURE_NEUTRAL_K {
        0.5 * (kelvin - TEMPERATURE_MIN_K) / (TEMPERATURE_NEUTRAL_K - TEMPERATURE_MIN_K)
    } else {
        0.5 + 0.5 * (kelvin - TEMPERATURE_NEUTRAL_K) / (TEMPERATURE_MAX_K - TEMPERATURE_NEUTRAL_K)
    }
}

/// 把滑块位置比例映射回色温（量化到 50K 步进并钳制到 [2000, 50000]）。
pub fn temperature_from_fraction(fraction: f32) -> f32 {
    let fraction = fraction.clamp(0.0, 1.0);
    let raw = if fraction <= 0.5 {
        TEMPERATURE_MIN_K + (fraction / 0.5) * (TEMPERATURE_NEUTRAL_K - TEMPERATURE_MIN_K)
    } else {
        TEMPERATURE_NEUTRAL_K
            + ((fraction - 0.5) / 0.5) * (TEMPERATURE_MAX_K - TEMPERATURE_NEUTRAL_K)
    };
    ((raw / TEMPERATURE_STEP_K).round() * TEMPERATURE_STEP_K)
        .clamp(TEMPERATURE_MIN_K, TEMPERATURE_MAX_K)
}

/// 格式化色温文本：如 `6500 K`。
pub fn format_temperature(kelvin: f32) -> String {
    format!("{} K", kelvin.round() as i64)
}

/// 把色调映射到滑块位置比例（-1.0 为 0.0，0.0 为 0.5，1.0 为 1.0）。
pub fn fraction_from_tint(tint: f32) -> f32 {
    ((tint - TINT_MIN) / (TINT_MAX - TINT_MIN)).clamp(0.0, 1.0)
}

/// 把滑块位置比例映射回色调（量化到 0.01 步进并钳制到 [-1, 1]）。
pub fn tint_from_fraction(fraction: f32) -> f32 {
    let fraction = fraction.clamp(0.0, 1.0);
    let raw = -1.0 + fraction * 2.0;
    ((raw / TINT_STEP).round() * TINT_STEP).clamp(TINT_MIN, TINT_MAX)
}

/// 格式化色调文本：`0.00` / `+0.25` / `-0.30`。
pub fn format_tint(tint: f32) -> String {
    if tint.abs() < 0.005 {
        "0.00".to_string()
    } else {
        format!("{tint:+.2}")
    }
}

/// 渲染白平衡页签：色温一行、色调一行、按钮一行。
pub fn render(
    temperature_k: f32,
    tint: f32,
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
            ValueField::Temperature,
            fraction_from_temperature(temperature_k),
            format_temperature(temperature_k),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::Tint,
            fraction_from_tint(tint),
            format_tint(tint),
            row,
            palette,
            cx,
        ))
        .child(
            button_row()
                .child(panel_button(
                    "wb-auto",
                    "自动",
                    palette,
                    cx,
                    App::auto_white_balance,
                ))
                .child(panel_button(
                    "wb-reset",
                    "重置",
                    palette,
                    cx,
                    App::reset_white_balance,
                )),
        )
}
