//! 类别面板美颜页签：磨皮/美白/肤色/祛斑/黑眼圈/法令纹/颈纹/肤色均匀/油光控制各一行滑块，一键美颜与重置独占一行。

use gpui::prelude::*;
use gpui::{IntoElement, div, px};

use crate::app::App;
use crate::engine::SkinBeauty;
use crate::ui::control_row::{
    ROW_GAP, RowContext, ValueField, button_row, panel_button, slider_row,
};
use crate::ui::theme::Theme;

/// 把美颜值映射到滑块位置比例（0..=1 → 0..=1）。
pub fn fraction_from_beauty(value: f32) -> f32 {
    value.clamp(0.0, 1.0)
}

/// 把滑块位置比例映射回美颜值（步进 0.05）。
pub fn beauty_from_fraction(fraction: f32) -> f32 {
    let fraction = fraction.clamp(0.0, 1.0);
    (fraction * 20.0).round() / 20.0
}

/// 把肤色值映射到滑块位置比例（-1..=1 → 0..=1）。
pub fn fraction_from_tone(value: f32) -> f32 {
    ((value + 1.0) / 2.0).clamp(0.0, 1.0)
}

/// 把滑块位置比例映射回肤色值（步进 0.05）。
pub fn tone_from_fraction(fraction: f32) -> f32 {
    let raw = fraction.clamp(0.0, 1.0) * 2.0 - 1.0;
    (raw * 20.0).round() / 20.0
}

/// 格式化美颜数值文本：无符号两位小数（`0.00`）。
pub fn format_beauty(value: f32) -> String {
    format!("{value:.2}")
}

/// 格式化肤色数值文本：`0.00` / `+0.50` / `-0.25`。
pub fn format_tone(value: f32) -> String {
    if value.abs() < 0.005 {
        "0.00".to_string()
    } else {
        format!("{value:+.2}")
    }
}

/// 渲染美颜页签：九行参数 + 一行按钮。
pub fn render(
    beauty: SkinBeauty,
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
            ValueField::BeautySmooth,
            fraction_from_beauty(beauty.smooth),
            format_beauty(beauty.smooth),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::BeautyWhiten,
            fraction_from_beauty(beauty.whiten),
            format_beauty(beauty.whiten),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::BeautyTone,
            fraction_from_tone(beauty.tone),
            format_tone(beauty.tone),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::BeautyBlemish,
            fraction_from_beauty(beauty.blemish),
            format_beauty(beauty.blemish),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::BeautyDarkCircles,
            fraction_from_beauty(beauty.dark_circles),
            format_beauty(beauty.dark_circles),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::BeautyNasolabial,
            fraction_from_beauty(beauty.nasolabial),
            format_beauty(beauty.nasolabial),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::BeautyNeckLines,
            fraction_from_beauty(beauty.neck_lines),
            format_beauty(beauty.neck_lines),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::BeautyEvenTone,
            fraction_from_beauty(beauty.even_tone),
            format_beauty(beauty.even_tone),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::BeautyOilControl,
            fraction_from_beauty(beauty.oil_control),
            format_beauty(beauty.oil_control),
            row,
            palette,
            cx,
        ))
        .child(
            button_row()
                .child(panel_button(
                    "beauty-preset",
                    "一键美颜",
                    palette,
                    cx,
                    App::apply_beauty_preset,
                ))
                .child(panel_button(
                    "beauty-reset",
                    "重置",
                    palette,
                    cx,
                    App::reset_beauty,
                )),
        )
}
