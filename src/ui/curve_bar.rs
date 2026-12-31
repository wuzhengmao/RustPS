//! 调整栏曲线页签：两行布局（暗部/中间调滑块与高光滑块、重置）。

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    Bounds, ClickEvent, Context, FontFeatures, Hsla, IntoElement, MouseButton, MouseDownEvent,
    Pixels, Window, canvas, div, px,
};

use crate::app::App;
use crate::engine::curve::Curve;
use crate::ui::theme::Theme;

/// 曲线滑块轨道宽度（px）。
pub const CURVE_TRACK_WIDTH: f32 = 64.0;
/// 曲线数值显示宽度（px）。
pub const CURVE_VALUE_WIDTH: f32 = 44.0;

const SLIDER_HEIGHT: f32 = 24.0;
const TRACK_HEIGHT: f32 = 4.0;
const HANDLE_SIZE: f32 = 12.0;
const HANDLE_HOVER_SIZE: f32 = 14.0;

/// 把曲线输出值映射到滑块位置比例（0..=255 → 0..=1）。
pub fn fraction_from_curve_value(value: f32) -> f32 {
    (value / 255.0).clamp(0.0, 1.0)
}

/// 把滑块位置比例映射回曲线输出值（取整并钳制到 0..=255）。
pub fn curve_value_from_fraction(fraction: f32) -> f32 {
    (fraction.clamp(0.0, 1.0) * 255.0).round()
}

/// 把窗口坐标中的鼠标 x 换算为滑块位置比例。
fn fraction_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    let track_left =
        bounds.origin.x.as_f32() + (bounds.size.width.as_f32() - CURVE_TRACK_WIDTH) / 2.0;
    (mouse_x.as_f32() - track_left) / CURVE_TRACK_WIDTH
}

/// 把鼠标 x 换算为曲线输出值。
pub(crate) fn value_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    curve_value_from_fraction(fraction_at_position(bounds, mouse_x))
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
    let filled_width = CURVE_TRACK_WIDTH * fraction;
    let handle_left = CURVE_TRACK_WIDTH * fraction - HANDLE_SIZE / 2.0;
    let handle_hover_left = CURVE_TRACK_WIDTH * fraction - HANDLE_HOVER_SIZE / 2.0;
    let handle_top = (TRACK_HEIGHT - HANDLE_SIZE) / 2.0;
    let handle_hover_top = (TRACK_HEIGHT - HANDLE_HOVER_SIZE) / 2.0;
    let handle_hover_color = Hsla {
        l: (palette.accent.l + 0.12).min(1.0),
        ..palette.accent
    };

    let track = div()
        .relative()
        .w(px(CURVE_TRACK_WIDTH))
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
        .w(px(CURVE_TRACK_WIDTH))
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
        .w(px(CURVE_VALUE_WIDTH))
        .text_sm()
        .font_features(tabular)
        .whitespace_nowrap()
        .text_color(palette.text)
        .child(text)
}

/// 渲染曲线页签内容：第一行暗部/中间调，第二行高光 + 重置。
pub fn render(
    curve: Curve,
    palette: &'static Theme,
    shadows_bounds: Rc<Cell<Bounds<Pixels>>>,
    midtones_bounds: Rc<Cell<Bounds<Pixels>>>,
    highlights_bounds: Rc<Cell<Bounds<Pixels>>>,
    cx: &mut Context<App>,
) -> impl IntoElement + use<> {
    let shadows_group = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .child(label("暗部", palette))
        .child(slider(
            "curve-shadows-slider",
            fraction_from_curve_value(curve.shadows),
            palette,
            shadows_bounds,
            cx,
            App::on_curve_shadows_slider_mouse_down,
        ))
        .child(value(
            "curve-shadows-value",
            format!("{:.0}", curve.shadows),
            palette,
        ));

    let midtones_group = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .child(label("中间调", palette))
        .child(slider(
            "curve-midtones-slider",
            fraction_from_curve_value(curve.midtones),
            palette,
            midtones_bounds,
            cx,
            App::on_curve_midtones_slider_mouse_down,
        ))
        .child(value(
            "curve-midtones-value",
            format!("{:.0}", curve.midtones),
            palette,
        ));

    let first_row = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_3()
        .child(shadows_group)
        .child(midtones_group);

    let highlights_group = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .child(label("高光", palette))
        .child(slider(
            "curve-highlights-slider",
            fraction_from_curve_value(curve.highlights),
            palette,
            highlights_bounds,
            cx,
            App::on_curve_highlights_slider_mouse_down,
        ))
        .child(value(
            "curve-highlights-value",
            format!("{:.0}", curve.highlights),
            palette,
        ));

    let second_row = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .child(highlights_group)
        .child(button(
            "curve-reset",
            "重置",
            palette,
            cx,
            App::reset_curve,
        ));

    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap_1()
        .child(first_row)
        .child(second_row)
}
