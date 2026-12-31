//! 历史面板：居中弹窗展示编辑历史条目，点击条目跳转到对应状态。

use gpui::prelude::*;
use gpui::{
    ClickEvent, Context, FontWeight, Hsla, IntoElement, MouseButton, div, px, svg,
};

use crate::app::App;
use crate::engine::HistoryEntry;
use crate::ui::theme::Theme;

/// 历史面板宽度（px）。
pub const HISTORY_PANEL_WIDTH: f32 = 380.0;
/// 历史面板最大高度（px）。
pub const HISTORY_PANEL_MAX_HEIGHT: f32 = 460.0;
/// 历史面板标题。
pub const HISTORY_PANEL_TITLE: &str = "编辑历史";

const ICON_CLOSE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path d="M3.5 3.5l9 9M12.5 3.5l-9 9" fill="none" stroke="#000" stroke-width="1.3" stroke-linecap="round"/></svg>"##;

/// 第 `index` 条历史条目的元素 id。
pub fn entry_id(index: usize) -> String {
    format!("history-entry-{index}")
}

fn icon(data: &'static str, size: f32, color: Hsla) -> impl IntoElement {
    svg()
        .data(data.as_bytes())
        .flex_shrink_0()
        .size(px(size))
        .text_color(color)
}

fn close_button(palette: &'static Theme, cx: &mut Context<App>) -> impl IntoElement + use<> {
    div()
        .id("history-close")
        .flex()
        .items_center()
        .justify_center()
        .w(px(28.0))
        .h(px(28.0))
        .rounded_md()
        .cursor_pointer()
        .hover(move |style| style.bg(palette.surface))
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.close_history(cx);
        }))
        .child(icon(ICON_CLOSE, 14.0, palette.text))
}

/// 渲染历史面板（居中遮罩 + 弹窗）。
pub fn render(
    entries: &[HistoryEntry],
    palette: &'static Theme,
    cx: &mut Context<App>,
) -> impl IntoElement + use<> {
    let scrim = palette.background.opacity(0.65);

    let header = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .px_4()
        .pt_4()
        .pb_2()
        .child(
            div()
                .text_lg()
                .font_weight(FontWeight::MEDIUM)
                .child(HISTORY_PANEL_TITLE),
        )
        .child(close_button(palette, cx));

    let mut list = div()
        .id("history-list")
        .flex()
        .flex_col()
        .gap_1()
        .flex_1()
        .min_h(px(0.0))
        .max_h(px(HISTORY_PANEL_MAX_HEIGHT - 140.0))
        .px_4()
        .py_2()
        .overflow_y_scroll();

    if entries.is_empty() {
        list = list.child(
            div()
                .px_2()
                .py_4()
                .text_sm()
                .text_color(palette.text_muted)
                .child("暂无编辑记录"),
        );
    } else {
        for (index, entry) in entries.iter().enumerate() {
            let mut item = div()
                .id(entry_id(index))
                .flex()
                .flex_row()
                .items_center()
                .w_full()
                .px_3()
                .py_2()
                .rounded_md()
                .border_1()
                .text_sm()
                .cursor_pointer();
            if entry.is_current {
                item = item
                    .bg(palette.surface)
                    .border_color(palette.accent)
                    .text_color(palette.accent);
            } else {
                item = item
                    .bg(palette.panel)
                    .border_color(palette.border)
                    .text_color(palette.text)
                    .hover(move |style| style.bg(palette.surface));
            }
            list = list.child(
                item.on_click(cx.listener(
                    move |this, _: &ClickEvent, _window, cx| {
                        this.jump_to_history(index, cx);
                    },
                ))
                .child(entry.label.clone()),
            );
        }
    }

    let footer = div()
        .px_4()
        .pt_2()
        .pb_3()
        .text_xs()
        .text_color(palette.text_muted)
        .child("点击条目可跳转到该状态");

    let dialog = div()
        .id("history-dialog")
        .flex()
        .flex_col()
        .w(px(HISTORY_PANEL_WIDTH))
        .max_h(px(HISTORY_PANEL_MAX_HEIGHT))
        .rounded_lg()
        .bg(palette.panel)
        .border_1()
        .border_color(palette.border)
        .shadow_lg()
        .overflow_hidden()
        .text_color(palette.text)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(header)
        .child(list)
        .child(footer);

    div()
        .id("history-overlay")
        .occlude()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(scrim)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                this.close_history(cx);
            }),
        )
        .child(dialog)
}
