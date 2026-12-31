//! 调整栏细节页签：单行布局（锐化/降噪滑块与重置）。

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    Bounds, ClickEvent, Context, FontFeatures, Hsla, IntoElement, MouseButton, MouseDownEvent,
    Pixels, Window, canvas, div, px,
};

use crate::app::App;
use crate::engine::detail::{Detail, MAX_DENOISE_STRENGTH, MAX_SHARPEN_AMOUNT};
use crate::ui::theme::Theme;

/// 细节滑块轨道宽度（px）。
pub const DETAIL_TRACK_WIDTH: f32 = 56.0;
/// 细节数值显示宽度（px）。
pub const DETAIL_VALUE_WIDTH: f32 = 44.0;

const SLIDER_HEIGHT: f32 = 24.0;
const TRACK_HEIGHT: f32 = 4.0;
const HANDLE_SIZE: f32 = 12.0;
const HANDLE_HOVER_SIZE: f32 = 14.0;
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

/// 把窗口坐标中的鼠标 x 换算为滑块位置比例。
fn fraction_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    let track_left =
        bounds.origin.x.as_f32() + (bounds.size.width.as_f32() - DETAIL_TRACK_WIDTH) / 2.0;
    (mouse_x.as_f32() - track_left) / DETAIL_TRACK_WIDTH
}

/// 把鼠标 x 换算为锐化强度。
pub(crate) fn sharpen_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    sharpen_from_fraction(fraction_at_position(bounds, mouse_x))
}

/// 把鼠标 x 换算为降噪强度。
pub(crate) fn denoise_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    denoise_from_fraction(fraction_at_position(bounds, mouse_x))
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
    let filled_width = DETAIL_TRACK_WIDTH * fraction;
    let handle_left = DETAIL_TRACK_WIDTH * fraction - HANDLE_SIZE / 2.0;
    let handle_hover_left = DETAIL_TRACK_WIDTH * fraction - HANDLE_HOVER_SIZE / 2.0;
    let handle_top = (TRACK_HEIGHT - HANDLE_SIZE) / 2.0;
    let handle_hover_top = (TRACK_HEIGHT - HANDLE_HOVER_SIZE) / 2.0;
    let handle_hover_color = Hsla {
        l: (palette.accent.l + 0.12).min(1.0),
        ..palette.accent
    };

    let track = div()
        .relative()
        .w(px(DETAIL_TRACK_WIDTH))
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
        .w(px(DETAIL_TRACK_WIDTH))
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
        .w(px(DETAIL_VALUE_WIDTH))
        .text_sm()
        .font_features(tabular)
        .whitespace_nowrap()
        .text_color(palette.text)
        .child(text)
}

/// 渲染细节页签内容：单行锐化/降噪滑块与重置按钮。
pub fn render(
    detail: Detail,
    palette: &'static Theme,
    sharpen_bounds: Rc<Cell<Bounds<Pixels>>>,
    denoise_bounds: Rc<Cell<Bounds<Pixels>>>,
    cx: &mut Context<App>,
) -> impl IntoElement + use<> {
    let sharpen_group = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .child(label("锐化", palette))
        .child(slider(
            "detail-sharpen-slider",
            fraction_from_sharpen(detail.sharpen_amount),
            palette,
            sharpen_bounds,
            cx,
            App::on_detail_sharpen_slider_mouse_down,
        ))
        .child(value(
            "detail-sharpen-value",
            format!("{:.2}", detail.sharpen_amount),
            palette,
        ));

    let denoise_group = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .child(label("降噪", palette))
        .child(slider(
            "detail-denoise-slider",
            fraction_from_denoise(detail.denoise_strength),
            palette,
            denoise_bounds,
            cx,
            App::on_detail_denoise_slider_mouse_down,
        ))
        .child(value(
            "detail-denoise-value",
            format!("{:.2}", detail.denoise_strength),
            palette,
        ));

    div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_3()
        .child(sharpen_group)
        .child(denoise_group)
        .child(button(
            "detail-reset",
            "重置",
            palette,
            cx,
            App::reset_detail,
        ))
}
