//! 调整栏脸型页签：三行两列布局（瘦脸/大眼、瘦鼻/下巴、重置）。

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    Bounds, ClickEvent, Context, FontFeatures, Hsla, IntoElement, MouseButton, MouseDownEvent,
    Pixels, Window, canvas, div, px,
};

use crate::app::App;
use crate::engine::FaceShape;
use crate::ui::theme::Theme;

/// 脸型滑块轨道宽度（px）。
pub const FACE_TRACK_WIDTH: f32 = 28.0;
/// 脸型数值显示宽度（px）。
pub const FACE_VALUE_WIDTH: f32 = 36.0;
/// 脸型页签三行布局时的调整栏高度（px）。
pub const FACE_BAR_HEIGHT: f32 = 112.0;

const SLIDER_HEIGHT: f32 = 24.0;
const TRACK_HEIGHT: f32 = 4.0;
const HANDLE_SIZE: f32 = 12.0;
const HANDLE_HOVER_SIZE: f32 = 14.0;
const GROUP_LABEL_WIDTH: f32 = 28.0;

/// 把 0..=1 的单位值映射到滑块位置比例。
pub fn fraction_from_unit(value: f32) -> f32 {
    value.clamp(0.0, 1.0)
}

/// 把滑块位置比例映射回 0..=1 的单位值（步进 0.05）。
pub fn unit_from_fraction(fraction: f32) -> f32 {
    (fraction.clamp(0.0, 1.0) * 20.0).round() / 20.0
}

/// 把下巴值映射到滑块位置比例（-1..=1 → 0..=1）。
pub fn fraction_from_chin(value: f32) -> f32 {
    ((value + 1.0) / 2.0).clamp(0.0, 1.0)
}

/// 把滑块位置比例映射回下巴值（步进 0.05）。
pub fn chin_from_fraction(fraction: f32) -> f32 {
    let raw = fraction.clamp(0.0, 1.0) * 2.0 - 1.0;
    (raw * 20.0).round() / 20.0
}

/// 格式化瘦脸/大眼/瘦鼻数值文本：无符号两位小数（`0.00`）。
pub fn format_unit(value: f32) -> String {
    format!("{value:.2}")
}

/// 格式化下巴数值文本：`0.00` / `+0.50` / `-0.25`。
pub fn format_chin(value: f32) -> String {
    if value.abs() < 0.005 {
        "0.00".to_string()
    } else {
        format!("{value:+.2}")
    }
}

/// 把窗口坐标中的鼠标 x 换算为滑块位置比例。
fn fraction_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    let track_left =
        bounds.origin.x.as_f32() + (bounds.size.width.as_f32() - FACE_TRACK_WIDTH) / 2.0;
    (mouse_x.as_f32() - track_left) / FACE_TRACK_WIDTH
}

/// 把鼠标 x 换算为瘦脸/大眼/瘦鼻的 0..=1 值。
pub fn unit_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    unit_from_fraction(fraction_at_position(bounds, mouse_x))
}

/// 把鼠标 x 换算为下巴值。
pub fn chin_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    chin_from_fraction(fraction_at_position(bounds, mouse_x))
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
    let filled_width = FACE_TRACK_WIDTH * fraction;
    let handle_left = FACE_TRACK_WIDTH * fraction - HANDLE_SIZE / 2.0;
    let handle_hover_left = FACE_TRACK_WIDTH * fraction - HANDLE_HOVER_SIZE / 2.0;
    let handle_top = (TRACK_HEIGHT - HANDLE_SIZE) / 2.0;
    let handle_hover_top = (TRACK_HEIGHT - HANDLE_HOVER_SIZE) / 2.0;
    let handle_hover_color = Hsla {
        l: (palette.accent.l + 0.12).min(1.0),
        ..palette.accent
    };

    let track = div()
        .relative()
        .w(px(FACE_TRACK_WIDTH))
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
        .w(px(FACE_TRACK_WIDTH))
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
        .w(px(GROUP_LABEL_WIDTH))
        .text_sm()
        .text_color(palette.text_muted)
        .child(text)
}

fn value(id: &'static str, text: String, palette: &'static Theme) -> impl IntoElement {
    let tabular = FontFeatures(Arc::new(vec![("tnum".to_string(), 1)]));
    div()
        .id(id)
        .flex_shrink_0()
        .w(px(FACE_VALUE_WIDTH))
        .text_sm()
        .font_features(tabular)
        .whitespace_nowrap()
        .text_color(palette.text)
        .child(text)
}

/// 渲染脸型页签内容：三行两列（瘦脸/大眼、瘦鼻/下巴、重置）。
pub fn render(
    shape: FaceShape,
    palette: &'static Theme,
    slim_bounds: Rc<Cell<Bounds<Pixels>>>,
    eyes_bounds: Rc<Cell<Bounds<Pixels>>>,
    nose_bounds: Rc<Cell<Bounds<Pixels>>>,
    chin_bounds: Rc<Cell<Bounds<Pixels>>>,
    cx: &mut Context<App>,
) -> impl IntoElement + use<> {
    let slim_group = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .child(label("瘦脸", palette))
        .child(slider(
            "face-slim-slider",
            fraction_from_unit(shape.slim_face),
            palette,
            slim_bounds,
            cx,
            App::on_face_slim_slider_mouse_down,
        ))
        .child(value(
            "face-slim-value",
            format_unit(shape.slim_face),
            palette,
        ));

    let eyes_group = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .child(label("大眼", palette))
        .child(slider(
            "face-eyes-slider",
            fraction_from_unit(shape.big_eyes),
            palette,
            eyes_bounds,
            cx,
            App::on_face_eyes_slider_mouse_down,
        ))
        .child(value(
            "face-eyes-value",
            format_unit(shape.big_eyes),
            palette,
        ));

    let nose_group = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .child(label("瘦鼻", palette))
        .child(slider(
            "face-nose-slider",
            fraction_from_unit(shape.slim_nose),
            palette,
            nose_bounds,
            cx,
            App::on_face_nose_slider_mouse_down,
        ))
        .child(value(
            "face-nose-value",
            format_unit(shape.slim_nose),
            palette,
        ));

    let chin_group = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .child(label("下巴", palette))
        .child(slider(
            "face-chin-slider",
            fraction_from_chin(shape.chin),
            palette,
            chin_bounds,
            cx,
            App::on_face_chin_slider_mouse_down,
        ))
        .child(value(
            "face-chin-value",
            format_chin(shape.chin),
            palette,
        ));

    let first_row = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_2()
        .child(slim_group)
        .child(eyes_group);

    let second_row = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_2()
        .child(nose_group)
        .child(chin_group);

    let third_row = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_2()
        .child(button(
            "face-reset",
            "重置",
            palette,
            cx,
            App::reset_face_shape,
        ));

    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap_1()
        .child(first_row)
        .child(second_row)
        .child(third_row)
}
