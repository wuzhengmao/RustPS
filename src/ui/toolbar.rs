//! 左侧面板中的裁剪/修复/区域模式控件（保留角度纯函数供测试与 App 使用）。

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    Bounds, ClickEvent, Context, FontFeatures, Hsla, IntoElement, MouseButton, MouseDownEvent,
    Pixels, canvas, div, px,
};

use crate::app::App;
use crate::ui::crop_tool::CropRatio;
use crate::ui::theme::Theme;

/// 工具条高度（px），保留常量兼容旧引用。
pub const TOOLBAR_HEIGHT: f32 = 40.0;

const ANGLE_TRACK_WIDTH: f32 = 140.0;
const TRACK_HEIGHT: f32 = 4.0;
const HANDLE_SIZE: f32 = 12.0;
const HANDLE_HOVER_SIZE: f32 = 14.0;
const ANGLE_SLIDER_WIDTH: f32 = 152.0;
const ANGLE_SLIDER_HEIGHT: f32 = 24.0;

/// 规范化到 `[0, 360)`；`rem_euclid` 对极小负数可能舍入到 360，这里折叠回 0。
fn normalized_degrees(degrees: f32) -> f32 {
    let normalized = degrees.rem_euclid(360.0);
    if normalized >= 360.0 { 0.0 } else { normalized }
}

/// 把角度映射到角度滑块位置比例（0.0..=1.0）。
pub fn fraction_from_angle(degrees: f32) -> f32 {
    let normalized = normalized_degrees(degrees);
    let display = if normalized > 180.0 {
        normalized - 360.0
    } else {
        normalized
    };
    ((display + 180.0) / 360.0).clamp(0.0, 1.0)
}

/// 把角度滑块位置比例（钳制到 0.0..=1.0）映射回 `[0, 360)` 内的整数角度。
pub fn angle_from_fraction(fraction: f32) -> f32 {
    let fraction = fraction.clamp(0.0, 1.0);
    let display = (fraction * 360.0 - 180.0).round();
    display.rem_euclid(360.0)
}

/// 格式化角度文本：`0°` / `+90°` / `-90°` 等带符号整数角度。
pub fn format_angle(degrees: f32) -> String {
    let normalized = normalized_degrees(degrees);
    let mut rounded = normalized.round() as i64;
    if rounded > 180 {
        rounded -= 360;
    }
    if rounded == 0 {
        "0°".to_string()
    } else {
        format!("{rounded:+}°")
    }
}

/// 把窗口坐标中的鼠标 x 换算为角度滑块对应的角度。
pub(crate) fn angle_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    let track_left =
        bounds.origin.x.as_f32() + (bounds.size.width.as_f32() - ANGLE_TRACK_WIDTH) / 2.0;
    let fraction = (mouse_x.as_f32() - track_left) / ANGLE_TRACK_WIDTH;
    angle_from_fraction(fraction)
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

/// 左侧面板中显示的模式。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ToolbarMode {
    Crop { ratio: CropRatio },
    Erase,
    Region,
}

fn toolbar_button(
    id: &'static str,
    label: &'static str,
    palette: &'static Theme,
    cx: &mut Context<App>,
    on_click: impl Fn(&mut App, &mut Context<App>) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .h(px(28.0))
        .px_3()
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

fn ratio_button_id(ratio: CropRatio) -> &'static str {
    match ratio {
        CropRatio::Free => "toolbar-ratio-free",
        CropRatio::Square => "toolbar-ratio-square",
        CropRatio::FourThree => "toolbar-ratio-four-three",
        CropRatio::SixteenNine => "toolbar-ratio-sixteen-nine",
        CropRatio::ThreeTwo => "toolbar-ratio-three-two",
    }
}

fn ratio_button(
    ratio: CropRatio,
    selected: bool,
    palette: &'static Theme,
    cx: &mut Context<App>,
) -> impl IntoElement {
    let mut button = div()
        .id(ratio_button_id(ratio))
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .h(px(28.0))
        .px_2()
        .rounded_md()
        .border_1()
        .text_sm()
        .cursor_pointer();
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
            this.set_crop_ratio(ratio, cx);
        }))
        .child(ratio.label())
}

fn confirm_button(
    id: &'static str,
    label: &'static str,
    palette: &'static Theme,
    cx: &mut Context<App>,
    on_click: impl Fn(&mut App, &mut Context<App>) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .h(px(28.0))
        .px_3()
        .rounded_md()
        .border_1()
        .border_color(palette.accent)
        .bg(palette.accent)
        .text_sm()
        .text_color(palette.background)
        .cursor_pointer()
        .hover(move |style| style.border_color(palette.text))
        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
            on_click(this, cx);
        }))
        .child(label)
}

fn hint(text: &'static str, palette: &'static Theme) -> impl IntoElement {
    div()
        .w_full()
        .text_sm()
        .text_color(palette.text_muted)
        .child(text)
}

fn action_row(children: Vec<gpui::AnyElement>) -> impl IntoElement {
    let mut row = div().flex().flex_row().flex_wrap().items_center().gap_2();
    for child in children {
        row = row.child(child);
    }
    row
}

/// 渲染左侧面板中的模式控件：裁剪（旋转/角度/比例/确认取消/提示）、修复、区域。
pub fn render_panel(
    mode: ToolbarMode,
    rotation_degrees: f32,
    palette: &'static Theme,
    angle_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    cx: &mut Context<App>,
) -> impl IntoElement {
    let panel = div()
        .id("toolbar-panel")
        .flex()
        .flex_col()
        .w_full()
        .gap_2()
        .text_color(palette.text);

    match mode {
        ToolbarMode::Crop { ratio } => {
            let fraction = fraction_from_angle(rotation_degrees);
            let filled_width = ANGLE_TRACK_WIDTH * fraction;
            let handle_left = ANGLE_TRACK_WIDTH * fraction - HANDLE_SIZE / 2.0;
            let handle_hover_left = ANGLE_TRACK_WIDTH * fraction - HANDLE_HOVER_SIZE / 2.0;
            let handle_top = (TRACK_HEIGHT - HANDLE_SIZE) / 2.0;
            let handle_hover_top = (TRACK_HEIGHT - HANDLE_HOVER_SIZE) / 2.0;
            let handle_hover_color = Hsla {
                l: (palette.accent.l + 0.12).min(1.0),
                ..palette.accent
            };
            let track = div()
                .relative()
                .w(px(ANGLE_TRACK_WIDTH))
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
                        .group_hover("toolbar-angle-slider", move |style| {
                            style
                                .bg(handle_hover_color)
                                .w(px(HANDLE_HOVER_SIZE))
                                .h(px(HANDLE_HOVER_SIZE))
                                .left(px(handle_hover_left))
                                .top(px(handle_hover_top))
                        }),
                );
            let slider = div()
                .id("toolbar-angle-slider")
                .group("toolbar-angle-slider")
                .relative()
                .flex()
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .w(px(ANGLE_SLIDER_WIDTH))
                .h(px(ANGLE_SLIDER_HEIGHT))
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, event: &MouseDownEvent, _window, cx| {
                        this.on_angle_slider_mouse_down(event, cx);
                    }),
                )
                .child(bounds_probe(angle_slider_bounds))
                .child(track);
            let tabular_numbers = FontFeatures(Arc::new(vec![("tnum".to_string(), 1)]));
            let value = div()
                .flex_shrink_0()
                .w(px(44.0))
                .text_sm()
                .font_features(tabular_numbers)
                .whitespace_nowrap()
                .text_color(palette.text)
                .child(format_angle(rotation_degrees));
            let angle_row = div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_shrink_0()
                        .text_sm()
                        .text_color(palette.text_muted)
                        .child("角度"),
                )
                .child(slider)
                .child(value);

            let rotation_row = div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_1()
                .child(toolbar_button(
                    "toolbar-rotate-ccw",
                    "↺ 90°",
                    palette,
                    cx,
                    |this, cx| this.rotate_by(-90.0, cx),
                ))
                .child(toolbar_button(
                    "toolbar-rotate-cw",
                    "↻ 90°",
                    palette,
                    cx,
                    |this, cx| this.rotate_by(90.0, cx),
                ))
                .child(toolbar_button(
                    "toolbar-rotate-180",
                    "180°",
                    palette,
                    cx,
                    |this, cx| this.rotate_by(180.0, cx),
                ));

            let mut ratio_row = div().flex().flex_row().flex_wrap().items_center().gap_1();
            for option in CropRatio::ALL {
                ratio_row = ratio_row.child(ratio_button(option, option == ratio, palette, cx));
            }

            panel
                .child(rotation_row)
                .child(angle_row)
                .child(ratio_row)
                .child(action_row(vec![
                    confirm_button(
                        "toolbar-crop-confirm",
                        "确认裁剪",
                        palette,
                        cx,
                        |this, cx| this.confirm_crop(cx),
                    )
                    .into_any_element(),
                    toolbar_button(
                        "toolbar-crop-cancel",
                        "取消",
                        palette,
                        cx,
                        |this, cx| this.cancel_crop(cx),
                    )
                    .into_any_element(),
                ]))
                .child(hint("在画布上拖拽选择裁剪区域", palette))
        }
        ToolbarMode::Erase => panel
            .child(hint("在画布上拖拽选择要擦除的区域", palette))
            .child(action_row(vec![
                confirm_button(
                    "toolbar-erase-confirm",
                    "确认擦除",
                    palette,
                    cx,
                    |this, cx| this.confirm_erase(cx),
                )
                .into_any_element(),
                toolbar_button(
                    "toolbar-erase-cancel",
                    "取消",
                    palette,
                    cx,
                    |this, cx| this.cancel_erase(cx),
                )
                .into_any_element(),
            ])),
        ToolbarMode::Region => panel
            .child(hint("在画布上拖拽选择区域", palette))
            .child(action_row(vec![
                confirm_button(
                    "toolbar-region-confirm",
                    "确认区域",
                    palette,
                    cx,
                    |this, cx| this.confirm_region(cx),
                )
                .into_any_element(),
                toolbar_button(
                    "toolbar-region-cancel",
                    "取消",
                    palette,
                    cx,
                    |this, cx| this.cancel_region(cx),
                )
                .into_any_element(),
            ])),
    }
}
