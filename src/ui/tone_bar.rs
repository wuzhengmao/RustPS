//! 类别面板影调页签：阴影/高光各一行滑块与数值，重置按钮独占一行。

use gpui::prelude::*;
use gpui::{IntoElement, div, px};

use crate::app::App;
use crate::engine::ToneMapping;
use crate::ui::control_row::{
    ROW_GAP, RowContext, ValueField, button_row, panel_button, slider_row,
};
use crate::ui::theme::Theme;

/// 把影调值映射到滑块位置比例（-1..=1 → 0..=1）。
pub fn fraction_from_tone(value: f32) -> f32 {
    ((value + 1.0) / 2.0).clamp(0.0, 1.0)
}

/// 把滑块位置比例映射回影调值（步进 0.05）。
pub fn tone_from_fraction(fraction: f32) -> f32 {
    let raw = fraction.clamp(0.0, 1.0) * 2.0 - 1.0;
    (raw * 20.0).round() / 20.0
}

/// 格式化影调数值文本：`0.00` / `+0.50` / `-0.25`。
pub fn format_tone(value: f32) -> String {
    if value.abs() < 0.005 {
        "0.00".to_string()
    } else {
        format!("{value:+.2}")
    }
}

/// 渲染影调页签：两行参数 + 一行按钮。
pub fn render(
    tone: ToneMapping,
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
            ValueField::ToneShadows,
            fraction_from_tone(tone.shadows),
            format_tone(tone.shadows),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::ToneHighlights,
            fraction_from_tone(tone.highlights),
            format_tone(tone.highlights),
            row,
            palette,
            cx,
        ))
        .child(button_row().child(panel_button(
            "tone-reset",
            "重置",
            palette,
            cx,
            App::reset_tone_mapping,
        )))
}
