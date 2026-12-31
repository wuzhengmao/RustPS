//! 顶部工具条：普通模式显示裁剪与旋转控件，裁剪模式显示比例与确认/取消控件。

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

/// 工具条高度（px）。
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

/// 工具条当前显示模式。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ToolbarMode {
    Normal { rotation_degrees: f32 },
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

/// 撤销/重做按钮：可用时正常样式并绑定点击，不可用时降低不透明度且不绑定点击。
fn history_button(
    id: &'static str,
    label: &'static str,
    enabled: bool,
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
        .h(px(28.0))
        .px_2()
        .rounded_md()
        .border_1()
        .border_color(palette.border)
        .bg(palette.surface)
        .text_sm()
        .text_color(palette.text)
        .child(label);
    if enabled {
        button = button
            .cursor_pointer()
            .hover(move |style| style.border_color(palette.accent).bg(palette.panel))
            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                on_click(this, cx);
            }));
    } else {
        button = button.opacity(0.4);
    }
    button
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
        .px_3()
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

fn confirm_button(palette: &'static Theme, cx: &mut Context<App>) -> impl IntoElement {
    div()
        .id("toolbar-crop-confirm")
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
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.confirm_crop(cx);
        }))
        .child("确认裁剪")
}

fn confirm_erase_button(palette: &'static Theme, cx: &mut Context<App>) -> impl IntoElement {
    div()
        .id("toolbar-erase-confirm")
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
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.confirm_erase(cx);
        }))
        .child("确认擦除")
}

fn confirm_region_button(palette: &'static Theme, cx: &mut Context<App>) -> impl IntoElement {
    div()
        .id("toolbar-region-confirm")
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
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.confirm_region(cx);
        }))
        .child("确认区域")
}

/// 渲染工具条：普通模式（裁剪/旋转）或裁剪模式（比例/确认/取消）。
pub fn render(
    mode: ToolbarMode,
    palette: &'static Theme,
    can_undo: bool,
    can_redo: bool,
    angle_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    cx: &mut Context<App>,
) -> impl IntoElement {
    let toolbar = div()
        .id("toolbar")
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .w_full()
        .h(px(TOOLBAR_HEIGHT))
        .px_4()
        .gap_2()
        .bg(palette.panel)
        .border_b_1()
        .border_color(palette.border)
        .text_color(palette.text);
    match mode {
        ToolbarMode::Normal { rotation_degrees } => {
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
                .w(px(48.0))
                .text_sm()
                .font_features(tabular_numbers)
                .whitespace_nowrap()
                .text_color(palette.text)
                .child(format_angle(rotation_degrees));
            toolbar
                .child(history_button(
                    "undo-button",
                    "撤销",
                    can_undo,
                    palette,
                    cx,
                    |this, cx| this.undo(cx),
                ))
                .child(history_button(
                    "redo-button",
                    "重做",
                    can_redo,
                    palette,
                    cx,
                    |this, cx| this.redo(cx),
                ))
                .child(toolbar_button(
                    "history-button",
                    "历史",
                    palette,
                    cx,
                    |this, cx| this.toggle_history(cx),
                ))
                .child(toolbar_button(
                    "toolbar-crop",
                    "裁剪",
                    palette,
                    cx,
                    |this, cx| this.enter_crop_mode(cx),
                ))
                .child(toolbar_button(
                    "toolbar-erase",
                    "修复",
                    palette,
                    cx,
                    |this, cx| this.enter_erase_mode(cx),
                ))
                .child(toolbar_button(
                    "toolbar-region",
                    "区域",
                    palette,
                    cx,
                    |this, cx| this.enter_region_mode(cx),
                ))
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
                ))
                .child(
                    div()
                        .flex_shrink_0()
                        .text_sm()
                        .text_color(palette.text_muted)
                        .child("角度"),
                )
                .child(slider)
                .child(value)
        }
        ToolbarMode::Crop { ratio } => {
            let mut row = toolbar
                .child(history_button(
                    "undo-button",
                    "撤销",
                    can_undo,
                    palette,
                    cx,
                    |this, cx| this.undo(cx),
                ))
                .child(history_button(
                    "redo-button",
                    "重做",
                    can_redo,
                    palette,
                    cx,
                    |this, cx| this.redo(cx),
                ));
            for option in CropRatio::ALL {
                row = row.child(ratio_button(option, option == ratio, palette, cx));
            }
            row.child(confirm_button(palette, cx))
                .child(toolbar_button(
                    "toolbar-crop-cancel",
                    "取消",
                    palette,
                    cx,
                    |this, cx| this.cancel_crop(cx),
                ))
                .child(
                    div()
                        .flex_shrink_0()
                        .text_sm()
                        .text_color(palette.text_muted)
                        .child("在画布上拖拽选择裁剪区域"),
                )
        }
        ToolbarMode::Erase => toolbar
            .child(history_button(
                "undo-button",
                "撤销",
                can_undo,
                palette,
                cx,
                |this, cx| this.undo(cx),
            ))
            .child(history_button(
                "redo-button",
                "重做",
                can_redo,
                palette,
                cx,
                |this, cx| this.redo(cx),
            ))
            .child(confirm_erase_button(palette, cx))
            .child(toolbar_button(
                "toolbar-erase-cancel",
                "取消",
                palette,
                cx,
                |this, cx| this.cancel_erase(cx),
            ))
            .child(
                div()
                    .flex_shrink_0()
                    .text_sm()
                    .text_color(palette.text_muted)
                    .child("在画布上拖拽选择要擦除的区域"),
            ),
        ToolbarMode::Region => toolbar
            .child(history_button(
                "undo-button",
                "撤销",
                can_undo,
                palette,
                cx,
                |this, cx| this.undo(cx),
            ))
            .child(history_button(
                "redo-button",
                "重做",
                can_redo,
                palette,
                cx,
                |this, cx| this.redo(cx),
            ))
            .child(confirm_region_button(palette, cx))
            .child(toolbar_button(
                "toolbar-region-cancel",
                "取消",
                palette,
                cx,
                |this, cx| this.cancel_region(cx),
            ))
            .child(
                div()
                    .flex_shrink_0()
                    .text_sm()
                    .text_color(palette.text_muted)
                    .child("在画布上拖拽选择区域"),
            ),
    }
}
