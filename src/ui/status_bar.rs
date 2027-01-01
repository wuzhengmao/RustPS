//! 底部状态栏：图片路径、尺寸、缩放文本与原图对比/缩放控件。

use gpui::prelude::*;
use gpui::{ClickEvent, Context, IntoElement, div, px};

use crate::app::App;
use crate::engine::ImageDocument;
use crate::ui::theme::Theme;
use crate::ui::tooltip::{
    SHORTCUT_ZOOM_ACTUAL, SHORTCUT_ZOOM_FIT, SHORTCUT_ZOOM_IN, SHORTCUT_ZOOM_OUT, build_tooltip,
    tooltip_text,
};

/// 状态栏高度。
pub const STATUS_BAR_HEIGHT: f32 = 24.0;
/// 原图对比切换按钮 id。
pub const COMPARE_BUTTON_ID: &str = "status-compare";
/// 缩小按钮 id。
pub const ZOOM_OUT_BUTTON_ID: &str = "status-zoom-out";
/// 放大按钮 id。
pub const ZOOM_IN_BUTTON_ID: &str = "status-zoom-in";
/// 适应窗口按钮 id。
pub const ZOOM_FIT_BUTTON_ID: &str = "status-zoom-fit";
/// 实际大小按钮 id。
pub const ZOOM_ACTUAL_BUTTON_ID: &str = "status-zoom-actual";
/// 缩放百分比文本 id。
pub const ZOOM_LABEL_ID: &str = "status-zoom-label";

/// 缩放比例转状态栏文案；非有限值显示占位符。
pub fn zoom_text(zoom: f32) -> String {
    if !zoom.is_finite() {
        "缩放 —".to_string()
    } else {
        format!("缩放 {:.0}%", zoom * 100.0)
    }
}

/// 图片尺寸文案。
pub fn image_size_text(width: u32, height: u32) -> String {
    format!("{width} × {height} 像素")
}

/// 原图对比按钮 tooltip：按当前是否处于对比状态切换文案。
pub fn compare_tooltip(active: bool) -> &'static str {
    if active {
        "退出原图对比"
    } else {
        "对比原图"
    }
}

fn small_button(
    id: &'static str,
    label: &'static str,
    tooltip: String,
    palette: &'static Theme,
    active: bool,
    cx: &mut Context<App>,
    on_click: fn(&mut App, &mut Context<App>),
) -> impl IntoElement {
    let mut button = div()
        .id(id)
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .h(px(20.0))
        .px_2()
        .rounded_md()
        .text_xs()
        .text_color(if active {
            palette.accent
        } else {
            palette.text_muted
        })
        .cursor_pointer()
        .hover(move |style| style.bg(palette.surface).text_color(palette.text))
        .tooltip(build_tooltip(tooltip, palette))
        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
            on_click(this, cx);
        }))
        .child(label);
    if active {
        button = button.bg(palette.accent.opacity(0.18));
    }
    button
}

/// 渲染窗口底部的状态栏。
pub fn render(
    document: Option<&ImageDocument>,
    zoom: f32,
    error: Option<&str>,
    compare_active: bool,
    palette: &'static Theme,
    cx: &mut Context<App>,
) -> impl IntoElement + use<> {
    let left = match (error, document) {
        (Some(error), _) => div().text_color(palette.danger).child(error.to_string()),
        (None, Some(document)) => {
            let path = document
                .path
                .as_ref()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| document.name.clone());
            div().text_color(palette.text).child(path)
        }
        (None, None) => div().text_color(palette.text_muted).child("未打开图片"),
    };

    let mut right = div()
        .flex()
        .flex_row()
        .items_center()
        .flex_shrink_0()
        .gap_1();
    match document {
        Some(document) => {
            right = right
                .child(small_button(
                    COMPARE_BUTTON_ID,
                    "原图",
                    compare_tooltip(compare_active).to_string(),
                    palette,
                    compare_active,
                    cx,
                    App::toggle_compare_original,
                ))
                .child(small_button(
                    ZOOM_OUT_BUTTON_ID,
                    "−",
                    tooltip_text("缩小", Some(SHORTCUT_ZOOM_OUT)),
                    palette,
                    false,
                    cx,
                    App::zoom_out,
                ))
                .child(
                    div()
                        .id(ZOOM_LABEL_ID)
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .h(px(20.0))
                        .px_1()
                        .text_xs()
                        .text_color(palette.text_muted)
                        .child(zoom_text(zoom)),
                )
                .child(small_button(
                    ZOOM_IN_BUTTON_ID,
                    "+",
                    tooltip_text("放大", Some(SHORTCUT_ZOOM_IN)),
                    palette,
                    false,
                    cx,
                    App::zoom_in,
                ))
                .child(small_button(
                    ZOOM_FIT_BUTTON_ID,
                    "适应",
                    tooltip_text("适应窗口", Some(SHORTCUT_ZOOM_FIT)),
                    palette,
                    false,
                    cx,
                    App::zoom_fit,
                ))
                .child(small_button(
                    ZOOM_ACTUAL_BUTTON_ID,
                    "1:1",
                    tooltip_text("实际大小", Some(SHORTCUT_ZOOM_ACTUAL)),
                    palette,
                    false,
                    cx,
                    App::zoom_actual,
                ))
                .child(
                    div()
                        .flex_shrink_0()
                        .text_xs()
                        .text_color(palette.text_muted)
                        .child(image_size_text(document.width(), document.height())),
                );
        }
        None => {
            right = right.child(
                div()
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(palette.text_muted)
                    .child(zoom_text(f32::NAN)),
            );
        }
    }

    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .w_full()
        .h(px(STATUS_BAR_HEIGHT))
        .px_3()
        .gap_4()
        .bg(palette.panel)
        .border_t_1()
        .border_color(palette.border)
        .text_xs()
        .text_color(palette.text_muted)
        .child(div().flex_1().min_w(px(0.0)).truncate().child(left))
        .child(right)
}
