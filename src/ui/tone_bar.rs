//! 调整栏影调页签：两行布局（阴影/高光滑块与重置按钮）。

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    Bounds, ClickEvent, Context, FontFeatures, Hsla, IntoElement, MouseButton, MouseDownEvent,
    Pixels, Window, canvas, div, px,
};

use crate::app::App;
use crate::engine::ToneMapping;
use crate::ui::theme::Theme;

/// 影调滑块轨道宽度（px）。
pub const TONE_TRACK_WIDTH: f32 = 48.0;
/// 影调数值显示宽度（px）。
pub const TONE_VALUE_WIDTH: f32 = 36.0;

const SLIDER_HEIGHT: f32 = 24.0;
const TRACK_HEIGHT: f32 = 4.0;
const HANDLE_SIZE: f32 = 12.0;
const HANDLE_HOVER_SIZE: f32 = 14.0;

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

/// 把窗口坐标中的鼠标 x 换算为滑块位置比例。
fn fraction_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    let track_left =
        bounds.origin.x.as_f32() + (bounds.size.width.as_f32() - TONE_TRACK_WIDTH) / 2.0;
    (mouse_x.as_f32() - track_left) / TONE_TRACK_WIDTH
}

/// 把鼠标 x 换算为影调值。
pub(crate) fn tone_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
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
    let filled_width = TONE_TRACK_WIDTH * fraction;
    let handle_left = TONE_TRACK_WIDTH * fraction - HANDLE_SIZE / 2.0;
    let handle_hover_left = TONE_TRACK_WIDTH * fraction - HANDLE_HOVER_SIZE / 2.0;
    let handle_top = (TRACK_HEIGHT - HANDLE_SIZE) / 2.0;
    let handle_hover_top = (TRACK_HEIGHT - HANDLE_HOVER_SIZE) / 2.0;
    let handle_hover_color = Hsla {
        l: (palette.accent.l + 0.12).min(1.0),
        ..palette.accent
    };

    let track = div()
        .relative()
        .w(px(TONE_TRACK_WIDTH))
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
        .w(px(TONE_TRACK_WIDTH))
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
        .w(px(TONE_VALUE_WIDTH))
        .text_sm()
        .font_features(tabular)
        .whitespace_nowrap()
        .text_color(palette.text)
        .child(text)
}

/// 渲染影调页签内容：第一行阴影滑块，第二行高光滑块 + 重置按钮。
pub fn render(
    tone: ToneMapping,
    palette: &'static Theme,
    shadows_bounds: Rc<Cell<Bounds<Pixels>>>,
    highlights_bounds: Rc<Cell<Bounds<Pixels>>>,
    cx: &mut Context<App>,
) -> impl IntoElement + use<> {
    let shadows_row = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .child(label("阴影", palette))
        .child(slider(
            "tone-shadows-slider",
            fraction_from_tone(tone.shadows),
            palette,
            shadows_bounds,
            cx,
            App::on_tone_shadows_slider_mouse_down,
        ))
        .child(value(
            "tone-shadows-value",
            format_tone(tone.shadows),
            palette,
        ));

    let highlights_row = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .child(label("高光", palette))
        .child(slider(
            "tone-highlights-slider",
            fraction_from_tone(tone.highlights),
            palette,
            highlights_bounds,
            cx,
            App::on_tone_highlights_slider_mouse_down,
        ))
        .child(value(
            "tone-highlights-value",
            format_tone(tone.highlights),
            palette,
        ))
        .child(button(
            "tone-reset",
            "重置",
            palette,
            cx,
            App::reset_tone_mapping,
        ));

    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap_1()
        .child(shadows_row)
        .child(highlights_row)
}
