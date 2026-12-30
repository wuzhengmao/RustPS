//! 调整栏白平衡页签：色温/色调滑块、数值显示、自动与重置按钮。

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    Bounds, ClickEvent, Context, FontFeatures, Hsla, IntoElement, MouseButton, MouseDownEvent,
    Pixels, canvas, div, px,
};

use crate::app::App;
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

/// 色温滑块轨道宽度（px）。
pub const TEMPERATURE_TRACK_WIDTH: f32 = 100.0;
/// 色调滑块轨道宽度（px）。
pub const TINT_TRACK_WIDTH: f32 = 72.0;
const TRACK_HEIGHT: f32 = 4.0;
const HANDLE_SIZE: f32 = 12.0;
const HANDLE_HOVER_SIZE: f32 = 14.0;
const SLIDER_HEIGHT: f32 = 24.0;
/// 色温数值显示宽度（px）。
pub const TEMPERATURE_VALUE_WIDTH: f32 = 56.0;
/// 色调数值显示宽度（px）。
pub const TINT_VALUE_WIDTH: f32 = 48.0;

/// 把色温映射到滑块位置比例（2000K 为 0.0，6500K 为 0.5，50000K 为 1.0）。
pub fn fraction_from_temperature(kelvin: f32) -> f32 {
    let kelvin = kelvin.clamp(TEMPERATURE_MIN_K, TEMPERATURE_MAX_K);
    if kelvin <= TEMPERATURE_NEUTRAL_K {
        0.5 * (kelvin - TEMPERATURE_MIN_K) / (TEMPERATURE_NEUTRAL_K - TEMPERATURE_MIN_K)
    } else {
        0.5
            + 0.5 * (kelvin - TEMPERATURE_NEUTRAL_K) / (TEMPERATURE_MAX_K - TEMPERATURE_NEUTRAL_K)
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

/// 把窗口坐标中的鼠标 x 换算为色温滑块对应的色温。
pub(crate) fn temperature_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    let track_left =
        bounds.origin.x.as_f32() + (bounds.size.width.as_f32() - TEMPERATURE_TRACK_WIDTH) / 2.0;
    let fraction = (mouse_x.as_f32() - track_left) / TEMPERATURE_TRACK_WIDTH;
    temperature_from_fraction(fraction)
}

/// 把窗口坐标中的鼠标 x 换算为色调滑块对应的色调。
pub(crate) fn tint_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    let track_left =
        bounds.origin.x.as_f32() + (bounds.size.width.as_f32() - TINT_TRACK_WIDTH) / 2.0;
    let fraction = (mouse_x.as_f32() - track_left) / TINT_TRACK_WIDTH;
    tint_from_fraction(fraction)
}

fn bounds_probe(slot: Rc<Cell<Bounds<Pixels>>>) -> impl IntoElement {
    canvas(
        move |bounds, _window, _app| slot.set(bounds),
        |_bounds, _state, _window, _app| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

fn slider(
    id: &'static str,
    track_width: f32,
    fraction: f32,
    palette: &'static Theme,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    cx: &mut Context<App>,
    on_mouse_down: fn(&mut App, &MouseDownEvent, &mut Context<App>),
) -> impl IntoElement + use<> {
    let fraction = fraction.clamp(0.0, 1.0);
    let filled_width = track_width * fraction;
    let handle_left = track_width * fraction - HANDLE_SIZE / 2.0;
    let handle_hover_left = track_width * fraction - HANDLE_HOVER_SIZE / 2.0;
    let handle_top = (TRACK_HEIGHT - HANDLE_SIZE) / 2.0;
    let handle_hover_top = (TRACK_HEIGHT - HANDLE_HOVER_SIZE) / 2.0;
    let handle_hover_color = Hsla {
        l: (palette.accent.l + 0.12).min(1.0),
        ..palette.accent
    };

    let track = div()
        .relative()
        .w(px(track_width))
        .h(px(TRACK_HEIGHT))
        .rounded_full()
        .bg(palette.surface)
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .h_full()
                .w(px(filled_width))
                .rounded_full()
                .bg(palette.accent),
        )
        .child(
            div()
                .absolute()
                .top(px(handle_top))
                .left(px(handle_left))
                .w(px(HANDLE_SIZE))
                .h(px(HANDLE_SIZE))
                .rounded_full()
                .bg(palette.text)
                .group_hover(id, move |style| {
                    style
                        .bg(handle_hover_color)
                        .w(px(HANDLE_HOVER_SIZE))
                        .h(px(HANDLE_HOVER_SIZE))
                        .left(px(handle_hover_left))
                        .top(px(handle_hover_top))
                }),
        );

    div()
        .id(id)
        .group(id)
        .relative()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .w(px(track_width))
        .h(px(SLIDER_HEIGHT))
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                on_mouse_down(this, event, cx);
            }),
        )
        .child(bounds_probe(bounds))
        .child(track)
}

fn button(
    id: &'static str,
    label: &'static str,
    palette: &'static Theme,
    cx: &mut Context<App>,
    on_click: fn(&mut App, &mut Context<App>),
) -> impl IntoElement + use<> {
    div()
        .id(id)
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .h(px(28.0))
        .px_2()
        .rounded_md()
        .border_1()
        .border_color(palette.border)
        .bg(palette.surface)
        .text_sm()
        .text_color(palette.text)
        .cursor_pointer()
        .hover(move |style| style.border_color(palette.accent).bg(palette.panel))
        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
            on_click(this, cx);
        }))
        .child(label)
}

fn tabular_numbers() -> FontFeatures {
    FontFeatures(Arc::new(vec![("tnum".to_string(), 1)]))
}

/// 渲染白平衡页签内容：色温/色调滑块与数值、自动、重置。
pub fn render(
    temperature_k: f32,
    tint: f32,
    palette: &'static Theme,
    temperature_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    tint_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    cx: &mut Context<App>,
) -> impl IntoElement {
    let temperature_label = div()
        .flex_shrink_0()
        .text_sm()
        .text_color(palette.text_muted)
        .child("色温");

    let temperature_slider = slider(
        "wb-temperature-slider",
        TEMPERATURE_TRACK_WIDTH,
        fraction_from_temperature(temperature_k),
        palette,
        temperature_slider_bounds,
        cx,
        App::on_temperature_slider_mouse_down,
    );

    let temperature_value = div()
        .flex_shrink_0()
        .w(px(TEMPERATURE_VALUE_WIDTH))
        .text_sm()
        .font_features(tabular_numbers())
        .whitespace_nowrap()
        .text_color(palette.text)
        .child(format_temperature(temperature_k));

    let tint_label = div()
        .flex_shrink_0()
        .text_sm()
        .text_color(palette.text_muted)
        .child("色调");

    let tint_slider = slider(
        "wb-tint-slider",
        TINT_TRACK_WIDTH,
        fraction_from_tint(tint),
        palette,
        tint_slider_bounds,
        cx,
        App::on_tint_slider_mouse_down,
    );

    let tint_value = div()
        .flex_shrink_0()
        .w(px(TINT_VALUE_WIDTH))
        .text_sm()
        .font_features(tabular_numbers())
        .whitespace_nowrap()
        .text_color(palette.text)
        .child(format_tint(tint));

    let auto_button = button(
        "wb-auto",
        "自动",
        palette,
        cx,
        App::auto_white_balance,
    );

    let reset_button = button(
        "wb-reset",
        "重置",
        palette,
        cx,
        App::reset_white_balance,
    );

    div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .child(temperature_label)
        .child(temperature_slider)
        .child(temperature_value)
        .child(tint_label)
        .child(tint_slider)
        .child(tint_value)
        .child(auto_button)
        .child(reset_button)
}
