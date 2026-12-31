//! 调整栏色阶页签：两行布局（黑场/白场滑块与伽马滑块、自动、重置）。

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    Bounds, ClickEvent, Context, FontFeatures, Hsla, IntoElement, MouseButton, MouseDownEvent,
    Pixels, Window, canvas, div, px,
};

use crate::app::App;
use crate::engine::levels::{
    Levels, MAX_BLACK_POINT, MAX_GAMMA, MAX_WHITE_POINT, MIN_GAMMA, MIN_WHITE_POINT,
};
use crate::ui::theme::Theme;

/// 色阶滑块轨道宽度（px）。
pub const LEVEL_TRACK_WIDTH: f32 = 64.0;
/// 色阶数值显示宽度（px）。
pub const LEVEL_VALUE_WIDTH: f32 = 44.0;

const SLIDER_HEIGHT: f32 = 24.0;
const TRACK_HEIGHT: f32 = 4.0;
const HANDLE_SIZE: f32 = 12.0;
const HANDLE_HOVER_SIZE: f32 = 14.0;
const GAMMA_STEP: f32 = 0.05;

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
    MIN_WHITE_POINT
        + (fraction.clamp(0.0, 1.0) * (MAX_WHITE_POINT - MIN_WHITE_POINT)).round()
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

/// 把窗口坐标中的鼠标 x 换算为滑块位置比例。
fn fraction_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    let track_left =
        bounds.origin.x.as_f32() + (bounds.size.width.as_f32() - LEVEL_TRACK_WIDTH) / 2.0;
    (mouse_x.as_f32() - track_left) / LEVEL_TRACK_WIDTH
}

/// 把鼠标 x 换算为黑场值。
pub(crate) fn black_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    black_from_fraction(fraction_at_position(bounds, mouse_x))
}

/// 把鼠标 x 换算为白场值。
pub(crate) fn white_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    white_from_fraction(fraction_at_position(bounds, mouse_x))
}

/// 把鼠标 x 换算为伽马值。
pub(crate) fn gamma_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    gamma_from_fraction(fraction_at_position(bounds, mouse_x))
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
    fraction: f32,
    palette: &'static Theme,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    cx: &mut Context<App>,
    on_mouse_down: fn(&mut App, &MouseDownEvent, &mut Window, &mut Context<App>),
) -> impl IntoElement + use<> {
    let fraction = fraction.clamp(0.0, 1.0);
    let filled_width = LEVEL_TRACK_WIDTH * fraction;
    let handle_left = LEVEL_TRACK_WIDTH * fraction - HANDLE_SIZE / 2.0;
    let handle_hover_left = LEVEL_TRACK_WIDTH * fraction - HANDLE_HOVER_SIZE / 2.0;
    let handle_top = (TRACK_HEIGHT - HANDLE_SIZE) / 2.0;
    let handle_hover_top = (TRACK_HEIGHT - HANDLE_HOVER_SIZE) / 2.0;
    let handle_hover_color = Hsla {
        l: (palette.accent.l + 0.12).min(1.0),
        ..palette.accent
    };

    let track = div()
        .relative()
        .w(px(LEVEL_TRACK_WIDTH))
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
        .w(px(LEVEL_TRACK_WIDTH))
        .h(px(SLIDER_HEIGHT))
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                on_mouse_down(this, event, window, cx);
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

fn label(text: &'static str, palette: &'static Theme) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .text_sm()
        .text_color(palette.text_muted)
        .child(text)
}

fn value(id: &'static str, text: String, palette: &'static Theme) -> impl IntoElement {
    let tabular = FontFeatures(Arc::new(vec![("tnum".to_string(), 1)]));
    div()
        .id(id)
        .flex_shrink_0()
        .w(px(LEVEL_VALUE_WIDTH))
        .text_sm()
        .font_features(tabular)
        .whitespace_nowrap()
        .text_color(palette.text)
        .child(text)
}

/// 渲染色阶页签内容：第一行黑场/白场，第二行伽马 + 自动 + 重置。
pub fn render(
    levels: Levels,
    palette: &'static Theme,
    black_bounds: Rc<Cell<Bounds<Pixels>>>,
    white_bounds: Rc<Cell<Bounds<Pixels>>>,
    gamma_bounds: Rc<Cell<Bounds<Pixels>>>,
    cx: &mut Context<App>,
) -> impl IntoElement + use<> {
    let black_group = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .child(label("黑场", palette))
        .child(slider(
            "levels-black-slider",
            fraction_from_black(levels.black_point),
            palette,
            black_bounds,
            cx,
            App::on_levels_black_slider_mouse_down,
        ))
        .child(value(
            "levels-black-value",
            format!("{:.0}", levels.black_point),
            palette,
        ));

    let white_group = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .child(label("白场", palette))
        .child(slider(
            "levels-white-slider",
            fraction_from_white(levels.white_point),
            palette,
            white_bounds,
            cx,
            App::on_levels_white_slider_mouse_down,
        ))
        .child(value(
            "levels-white-value",
            format!("{:.0}", levels.white_point),
            palette,
        ));

    let first_row = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_3()
        .child(black_group)
        .child(white_group);

    let second_row = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .child(label("伽马", palette))
        .child(slider(
            "levels-gamma-slider",
            fraction_from_gamma(levels.gamma),
            palette,
            gamma_bounds,
            cx,
            App::on_levels_gamma_slider_mouse_down,
        ))
        .child(value(
            "levels-gamma-value",
            format!("{:.2}", levels.gamma),
            palette,
        ))
        .child(button(
            "levels-auto",
            "自动",
            palette,
            cx,
            App::auto_levels,
        ))
        .child(button(
            "levels-reset",
            "重置",
            palette,
            cx,
            App::reset_levels,
        ));

    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap_1()
        .child(first_row)
        .child(second_row)
}
