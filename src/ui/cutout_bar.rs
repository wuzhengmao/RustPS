//! 调整栏抠图页签：两行布局（启用/重置按钮与容差/羽化滑块）。

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    Bounds, ClickEvent, Context, FontFeatures, Hsla, IntoElement, MouseButton, MouseDownEvent,
    Pixels, Window, canvas, div, px,
};

use crate::app::App;
use crate::engine::{Cutout, MAX_FEATHER, MAX_TOLERANCE};
use crate::ui::theme::Theme;

/// 抠图滑块轨道宽度（px）。
pub const CUTOUT_TRACK_WIDTH: f32 = 48.0;
/// 抠图数值显示宽度（px）。
pub const CUTOUT_VALUE_WIDTH: f32 = 36.0;

const SLIDER_HEIGHT: f32 = 24.0;
const TRACK_HEIGHT: f32 = 4.0;
const HANDLE_SIZE: f32 = 12.0;
const HANDLE_HOVER_SIZE: f32 = 14.0;

/// 把容差映射到滑块位置比例（0..=100 → 0..=1）。
pub fn fraction_from_tolerance(tolerance: f32) -> f32 {
    (tolerance / MAX_TOLERANCE).clamp(0.0, 1.0)
}

/// 把滑块位置比例映射回容差（取整并钳制到 0..=100）。
pub fn tolerance_from_fraction(fraction: f32) -> f32 {
    (fraction.clamp(0.0, 1.0) * MAX_TOLERANCE)
        .round()
        .clamp(0.0, MAX_TOLERANCE)
}

/// 把羽化映射到滑块位置比例（0..=10 → 0..=1）。
pub fn fraction_from_feather(feather: f32) -> f32 {
    (feather / MAX_FEATHER).clamp(0.0, 1.0)
}

/// 把滑块位置比例映射回羽化（取整并钳制到 0..=10）。
pub fn feather_from_fraction(fraction: f32) -> f32 {
    (fraction.clamp(0.0, 1.0) * MAX_FEATHER)
        .round()
        .clamp(0.0, MAX_FEATHER)
}

/// 切换按钮文案：未启用显示「启用抠图」，启用后显示「关闭抠图」。
pub fn cutout_toggle_label(enabled: bool) -> &'static str {
    if enabled {
        "关闭抠图"
    } else {
        "启用抠图"
    }
}

/// 把窗口坐标中的鼠标 x 换算为滑块位置比例。
fn fraction_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    let track_left =
        bounds.origin.x.as_f32() + (bounds.size.width.as_f32() - CUTOUT_TRACK_WIDTH) / 2.0;
    (mouse_x.as_f32() - track_left) / CUTOUT_TRACK_WIDTH
}

/// 把鼠标 x 换算为容差。
pub(crate) fn tolerance_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    tolerance_from_fraction(fraction_at_position(bounds, mouse_x))
}

/// 把鼠标 x 换算为羽化。
pub(crate) fn feather_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    feather_from_fraction(fraction_at_position(bounds, mouse_x))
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
    let filled_width = CUTOUT_TRACK_WIDTH * fraction;
    let handle_left = CUTOUT_TRACK_WIDTH * fraction - HANDLE_SIZE / 2.0;
    let handle_hover_left = CUTOUT_TRACK_WIDTH * fraction - HANDLE_HOVER_SIZE / 2.0;
    let handle_top = (TRACK_HEIGHT - HANDLE_SIZE) / 2.0;
    let handle_hover_top = (TRACK_HEIGHT - HANDLE_HOVER_SIZE) / 2.0;
    let handle_hover_color = Hsla {
        l: (palette.accent.l + 0.12).min(1.0),
        ..palette.accent
    };

    let track = div()
        .relative()
        .w(px(CUTOUT_TRACK_WIDTH))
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
        .w(px(CUTOUT_TRACK_WIDTH))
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
        .w(px(CUTOUT_VALUE_WIDTH))
        .text_sm()
        .font_features(tabular)
        .whitespace_nowrap()
        .text_color(palette.text)
        .child(text)
}

/// 渲染抠图页签内容：第一行启用/重置按钮，第二行容差与羽化滑块。
pub fn render(
    cutout: Cutout,
    palette: &'static Theme,
    tolerance_bounds: Rc<Cell<Bounds<Pixels>>>,
    feather_bounds: Rc<Cell<Bounds<Pixels>>>,
    cx: &mut Context<App>,
) -> impl IntoElement + use<> {
    let first_row = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_2()
        .child(button(
            "cutout-toggle",
            cutout_toggle_label(cutout.enabled),
            palette,
            cx,
            App::toggle_cutout,
        ))
        .child(button(
            "cutout-reset",
            "重置",
            palette,
            cx,
            App::reset_cutout,
        ));

    let tolerance_group = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .child(label("容差", palette))
        .child(slider(
            "cutout-tolerance-slider",
            fraction_from_tolerance(cutout.tolerance),
            palette,
            tolerance_bounds,
            cx,
            App::on_cutout_tolerance_slider_mouse_down,
        ))
        .child(value(
            "cutout-tolerance-value",
            format!("{:.0}", cutout.tolerance),
            palette,
        ));

    let feather_group = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .child(label("羽化", palette))
        .child(slider(
            "cutout-feather-slider",
            fraction_from_feather(cutout.feather),
            palette,
            feather_bounds,
            cx,
            App::on_cutout_feather_slider_mouse_down,
        ))
        .child(value(
            "cutout-feather-value",
            format!("{:.0}", cutout.feather),
            palette,
        ));

    let second_row = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_2()
        .child(tolerance_group)
        .child(feather_group);

    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap_1()
        .child(first_row)
        .child(second_row)
}
