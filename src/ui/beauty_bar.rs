//! 调整栏美颜页签：三行两列布局（磨皮/美白、肤色/祛斑、一键美颜/重置）。

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    Bounds, ClickEvent, Context, FontFeatures, Hsla, IntoElement, MouseButton, MouseDownEvent,
    Pixels, Window, canvas, div, px,
};

use crate::app::App;
use crate::engine::SkinBeauty;
use crate::ui::theme::Theme;

/// 美颜滑块轨道宽度（px）。
pub const BEAUTY_TRACK_WIDTH: f32 = 28.0;
/// 美颜数值显示宽度（px）。
pub const BEAUTY_VALUE_WIDTH: f32 = 36.0;
/// 美颜页签三行布局时的调整栏高度（px）。
pub const BEAUTY_BAR_HEIGHT: f32 = 112.0;

const SLIDER_HEIGHT: f32 = 24.0;
const TRACK_HEIGHT: f32 = 4.0;
const HANDLE_SIZE: f32 = 12.0;
const HANDLE_HOVER_SIZE: f32 = 14.0;
const GROUP_LABEL_WIDTH: f32 = 28.0;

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

/// 把窗口坐标中的鼠标 x 换算为滑块位置比例。
fn fraction_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    let track_left =
        bounds.origin.x.as_f32() + (bounds.size.width.as_f32() - BEAUTY_TRACK_WIDTH) / 2.0;
    (mouse_x.as_f32() - track_left) / BEAUTY_TRACK_WIDTH
}

/// 把鼠标 x 换算为美颜值。
pub fn beauty_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    beauty_from_fraction(fraction_at_position(bounds, mouse_x))
}

/// 把鼠标 x 换算为肤色值。
pub fn tone_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    tone_from_fraction(fraction_at_position(bounds, mouse_x))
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
    let filled_width = BEAUTY_TRACK_WIDTH * fraction;
    let handle_left = BEAUTY_TRACK_WIDTH * fraction - HANDLE_SIZE / 2.0;
    let handle_hover_left = BEAUTY_TRACK_WIDTH * fraction - HANDLE_HOVER_SIZE / 2.0;
    let handle_top = (TRACK_HEIGHT - HANDLE_SIZE) / 2.0;
    let handle_hover_top = (TRACK_HEIGHT - HANDLE_HOVER_SIZE) / 2.0;
    let handle_hover_color = Hsla {
        l: (palette.accent.l + 0.12).min(1.0),
        ..palette.accent
    };

    let track = div()
        .relative()
        .w(px(BEAUTY_TRACK_WIDTH))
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
        .w(px(BEAUTY_TRACK_WIDTH))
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
        .w(px(BEAUTY_VALUE_WIDTH))
        .text_sm()
        .font_features(tabular)
        .whitespace_nowrap()
        .text_color(palette.text)
        .child(text)
}

/// 渲染美颜页签内容：三行两列（磨皮/美白、肤色/祛斑、一键美颜/重置）。
pub fn render(
    beauty: SkinBeauty,
    palette: &'static Theme,
    smooth_bounds: Rc<Cell<Bounds<Pixels>>>,
    whiten_bounds: Rc<Cell<Bounds<Pixels>>>,
    tone_bounds: Rc<Cell<Bounds<Pixels>>>,
    blemish_bounds: Rc<Cell<Bounds<Pixels>>>,
    cx: &mut Context<App>,
) -> impl IntoElement + use<> {
    let smooth_group = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .child(label("磨皮", palette))
        .child(slider(
            "beauty-smooth-slider",
            fraction_from_beauty(beauty.smooth),
            palette,
            smooth_bounds,
            cx,
            App::on_beauty_smooth_slider_mouse_down,
        ))
        .child(value(
            "beauty-smooth-value",
            format_beauty(beauty.smooth),
            palette,
        ));

    let whiten_group = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .child(label("美白", palette))
        .child(slider(
            "beauty-whiten-slider",
            fraction_from_beauty(beauty.whiten),
            palette,
            whiten_bounds,
            cx,
            App::on_beauty_whiten_slider_mouse_down,
        ))
        .child(value(
            "beauty-whiten-value",
            format_beauty(beauty.whiten),
            palette,
        ));

    let tone_group = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .child(label("肤色", palette))
        .child(slider(
            "beauty-tone-slider",
            fraction_from_tone(beauty.tone),
            palette,
            tone_bounds,
            cx,
            App::on_beauty_tone_slider_mouse_down,
        ))
        .child(value(
            "beauty-tone-value",
            format_tone(beauty.tone),
            palette,
        ));

    let blemish_group = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .child(label("祛斑", palette))
        .child(slider(
            "beauty-blemish-slider",
            fraction_from_beauty(beauty.blemish),
            palette,
            blemish_bounds,
            cx,
            App::on_beauty_blemish_slider_mouse_down,
        ))
        .child(value(
            "beauty-blemish-value",
            format_beauty(beauty.blemish),
            palette,
        ));

    let first_row = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_2()
        .child(smooth_group)
        .child(whiten_group);

    let second_row = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_2()
        .child(tone_group)
        .child(blemish_group);

    let third_row = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_2()
        .child(button(
            "beauty-preset",
            "一键美颜",
            palette,
            cx,
            App::apply_beauty_preset,
        ))
        .child(button(
            "beauty-reset",
            "重置",
            palette,
            cx,
            App::reset_beauty,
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
