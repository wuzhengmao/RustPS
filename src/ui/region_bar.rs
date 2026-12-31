//! 调整栏区域页签：三行布局（图层/形状、启停/反选/清除、曝光/羽化滑块）。

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    Bounds, ClickEvent, Context, FontFeatures, Hsla, IntoElement, MouseButton, MouseDownEvent,
    Pixels, Window, canvas, div, px,
};

use crate::app::App;
use crate::engine::{
    MAX_REGION_FEATHER, REGION_EXPOSURE_MAX, REGION_EXPOSURE_MIN, RegionLayer, RegionShape,
};
use crate::ui::theme::Theme;

/// 区域滑块轨道宽度（px）。
pub const REGION_TRACK_WIDTH: f32 = 30.0;
/// 区域数值显示宽度（px）。
pub const REGION_VALUE_WIDTH: f32 = 36.0;

const SLIDER_HEIGHT: f32 = 24.0;
const TRACK_HEIGHT: f32 = 4.0;
const HANDLE_SIZE: f32 = 12.0;
const HANDLE_HOVER_SIZE: f32 = 14.0;
const ROW_BUTTON_WIDTH: f32 = 32.0;
const GROUP_LABEL_WIDTH: f32 = 28.0;

/// 把区域曝光映射到滑块位置比例（0.0..=1.0）。
pub fn fraction_from_region_exposure(ev: f32) -> f32 {
    ((ev - REGION_EXPOSURE_MIN) / (REGION_EXPOSURE_MAX - REGION_EXPOSURE_MIN)).clamp(0.0, 1.0)
}

/// 把滑块位置比例（钳制到 0.0..=1.0）映射回区域曝光，量化到 0.05 步进并钳制到 [-5, 5]。
pub fn region_exposure_from_fraction(fraction: f32) -> f32 {
    let fraction = fraction.clamp(0.0, 1.0);
    let raw = REGION_EXPOSURE_MIN + fraction * (REGION_EXPOSURE_MAX - REGION_EXPOSURE_MIN);
    ((raw * 20.0).round() / 20.0).clamp(REGION_EXPOSURE_MIN, REGION_EXPOSURE_MAX)
}

/// 格式化区域曝光文本：`0.00` / `+0.50` / `-0.25`。
pub fn format_region_exposure(ev: f32) -> String {
    if ev.abs() < 0.005 {
        "0.00".to_string()
    } else {
        format!("{ev:+.2}")
    }
}

/// 把区域羽化映射到滑块位置比例（0..=50 → 0..=1）。
pub fn fraction_from_region_feather(feather: f32) -> f32 {
    (feather / MAX_REGION_FEATHER).clamp(0.0, 1.0)
}

/// 把滑块位置比例映射回区域羽化（取整并钳制到 0..=50）。
pub fn region_feather_from_fraction(fraction: f32) -> f32 {
    (fraction.clamp(0.0, 1.0) * MAX_REGION_FEATHER)
        .round()
        .clamp(0.0, MAX_REGION_FEATHER)
}

/// 格式化区域羽化文本（整数）。
pub fn format_region_feather(feather: f32) -> String {
    format!("{feather:.0}")
}

/// 把窗口坐标中的鼠标 x 换算为滑块位置比例。
fn fraction_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    let track_left =
        bounds.origin.x.as_f32() + (bounds.size.width.as_f32() - REGION_TRACK_WIDTH) / 2.0;
    (mouse_x.as_f32() - track_left) / REGION_TRACK_WIDTH
}

/// 把鼠标 x 换算为区域曝光。
pub fn region_exposure_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    region_exposure_from_fraction(fraction_at_position(bounds, mouse_x))
}

/// 把鼠标 x 换算为区域羽化。
pub fn region_feather_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    region_feather_from_fraction(fraction_at_position(bounds, mouse_x))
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
    let filled_width = REGION_TRACK_WIDTH * fraction;
    let handle_left = REGION_TRACK_WIDTH * fraction - HANDLE_SIZE / 2.0;
    let handle_hover_left = REGION_TRACK_WIDTH * fraction - HANDLE_HOVER_SIZE / 2.0;
    let handle_top = (TRACK_HEIGHT - HANDLE_SIZE) / 2.0;
    let handle_hover_top = (TRACK_HEIGHT - HANDLE_HOVER_SIZE) / 2.0;
    let handle_hover_color = Hsla {
        l: (palette.accent.l + 0.12).min(1.0),
        ..palette.accent
    };

    let track = div()
        .relative()
        .w(px(REGION_TRACK_WIDTH))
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
        .w(px(REGION_TRACK_WIDTH))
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
    selected: bool,
    width: Option<f32>,
    palette: &'static Theme,
    cx: &mut Context<App>,
    on_click: impl Fn(&mut App, &mut Context<App>) + 'static,
) -> impl IntoElement {
    let mut button = div()
        .id(id)
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .h(px(24.0))
        .rounded_md()
        .border_1()
        .text_sm()
        .cursor_pointer();
    button = match width {
        Some(width) => button.w(px(width)),
        None => button.px_2(),
    };
    if selected {
        button = button
            .bg(palette.accent)
            .border_color(palette.accent)
            .text_color(palette.background);
    } else {
        button = button
            .bg(palette.surface)
            .border_color(palette.border)
            .text_color(palette.text)
            .hover(move |style| style.border_color(palette.accent).bg(palette.panel));
    }
    button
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
        .w(px(REGION_VALUE_WIDTH))
        .text_sm()
        .font_features(tabular)
        .whitespace_nowrap()
        .text_color(palette.text)
        .child(text)
}

const LAYER_IDS: [&str; 4] = [
    "region-layer-0",
    "region-layer-1",
    "region-layer-2",
    "region-layer-3",
];
const LAYER_LABELS: [&str; 4] = ["1", "2", "3", "4"];

fn shape_button_id(shape: RegionShape) -> &'static str {
    match shape {
        RegionShape::Rect => "region-shape-rect",
        RegionShape::Ellipse => "region-shape-ellipse",
    }
}

fn shape_button_label(shape: RegionShape) -> &'static str {
    match shape {
        RegionShape::Rect => "矩",
        RegionShape::Ellipse => "椭",
    }
}

/// 渲染区域页签内容：图层/形状、启停/反选/清除与曝光/羽化三行。
pub fn render(
    layer: RegionLayer,
    index: usize,
    palette: &'static Theme,
    exposure_bounds: Rc<Cell<Bounds<Pixels>>>,
    feather_bounds: Rc<Cell<Bounds<Pixels>>>,
    cx: &mut Context<App>,
) -> impl IntoElement + use<> {
    let mut first_row = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1();
    for (slot, label_text) in LAYER_LABELS.iter().enumerate() {
        first_row = first_row.child(button(
            LAYER_IDS[slot],
            label_text,
            slot == index,
            Some(ROW_BUTTON_WIDTH),
            palette,
            cx,
            move |this, cx| this.set_region_index(slot, cx),
        ));
    }
    for shape in RegionShape::ALL {
        first_row = first_row.child(button(
            shape_button_id(shape),
            shape_button_label(shape),
            layer.shape == shape,
            Some(ROW_BUTTON_WIDTH),
            palette,
            cx,
            move |this, cx| this.set_region_shape(shape, cx),
        ));
    }

    let toggle_label = if layer.enabled { "停用" } else { "启用" };
    let second_row = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .child(button(
            "region-toggle",
            toggle_label,
            false,
            None,
            palette,
            cx,
            |this, cx| this.toggle_region_enabled(cx),
        ))
        .child(button(
            "region-invert",
            "反选",
            layer.invert,
            None,
            palette,
            cx,
            |this, cx| this.toggle_region_invert(cx),
        ))
        .child(button(
            "region-clear",
            "清除",
            false,
            None,
            palette,
            cx,
            |this, cx| this.clear_regions(cx),
        ));

    let exposure_group = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .child(label("曝光", palette))
        .child(slider(
            "region-exposure-slider",
            fraction_from_region_exposure(layer.exposure_ev),
            palette,
            exposure_bounds,
            cx,
            App::on_region_exposure_slider_mouse_down,
        ))
        .child(value(
            "region-exposure-value",
            format_region_exposure(layer.exposure_ev),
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
            "region-feather-slider",
            fraction_from_region_feather(layer.feather),
            palette,
            feather_bounds,
            cx,
            App::on_region_feather_slider_mouse_down,
        ))
        .child(value(
            "region-feather-value",
            format_region_feather(layer.feather),
            palette,
        ));

    let third_row = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_2()
        .child(exposure_group)
        .child(feather_group);

    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap_1()
        .child(first_row)
        .child(second_row)
        .child(third_row)
}
