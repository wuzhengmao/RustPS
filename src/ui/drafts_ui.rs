//! 草稿面板：全屏遮罩 + 居中列表（打开/删除草稿）。

use gpui::prelude::*;
use gpui::{ClickEvent, Context, FontWeight, IntoElement, MouseButton, div, px, svg};

use crate::app::App;
use crate::drafts::{Draft, DraftStore};
use crate::ui::theme::Theme;
use crate::ui::tooltip::build_tooltip;

/// 草稿面板宽度（px）。
pub const DRAFTS_PANEL_WIDTH: f32 = 420.0;
/// 草稿面板最大高度（px）。
pub const DRAFTS_PANEL_MAX_HEIGHT: f32 = 480.0;

const ICON_CLOSE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 16 16"><path d="M3.5 3.5l9 9M12.5 3.5l-9 9" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/></svg>"##;
const ICON_DELETE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 16 16"><path d="M2.8 4.4h10.4M6.2 4.4V3a.6.6 0 0 1 .6-.6h2.4a.6.6 0 0 1 .6.6v1.4M4.2 4.4l.6 8.2a.8.8 0 0 0 .8.8h4.8a.8.8 0 0 0 .8-.8l.6-8.2" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/></svg>"##;

/// 草稿条目行 id：`drafts-item-{id}`。
pub fn draft_item_id(id: &str) -> String {
    format!("drafts-item-{id}")
}

/// 草稿删除按钮 id：`drafts-item-delete-{id}`。
pub fn draft_delete_id(id: &str) -> String {
    format!("drafts-item-delete-{id}")
}

/// 草稿条目摘要：`{title} · {n} 条消息`。
pub fn draft_summary(draft: &Draft) -> String {
    format!("{} · {} 条消息", draft.title, draft.messages.len())
}

/// 渲染草稿面板（全屏遮罩点击关闭）。
pub fn render(
    store: &DraftStore,
    palette: &'static Theme,
    cx: &mut Context<App>,
) -> impl IntoElement + use<> {
    let scrim = palette.background.opacity(0.65);

    let header = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .w_full()
        .px_4()
        .py_3()
        .border_b_1()
        .border_color(palette.border)
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.text)
                .child("草稿"),
        )
        .child(
            div()
                .id("drafts-close")
                .flex()
                .items_center()
                .justify_center()
                .w(px(28.0))
                .h(px(28.0))
                .rounded_md()
                .cursor_pointer()
                .hover(move |style| style.bg(palette.surface))
                .tooltip(build_tooltip("关闭草稿", palette))
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    this.toggle_drafts(cx);
                }))
                .child(
                    svg()
                        .data(ICON_CLOSE.as_bytes())
                        .size(px(14.0))
                        .text_color(palette.text),
                ),
        );

    let mut list = div()
        .id("drafts-list")
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .gap_2()
        .p_3()
        .overflow_y_scroll();
    if store.drafts.is_empty() {
        list = list.child(
            div()
                .text_sm()
                .text_color(palette.text_muted)
                .child("暂无草稿"),
        );
    } else {
        for draft in store.sorted() {
            let open_id = draft.id.clone();
            let delete_id = draft.id.clone();
            let row = div()
                .id(draft_item_id(&draft.id))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .w_full()
                .px_3()
                .py_2()
                .rounded_md()
                .border_1()
                .border_color(palette.border)
                .cursor_pointer()
                .hover(move |style| style.bg(palette.surface))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_draft(&open_id, window, cx);
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .truncate()
                        .text_sm()
                        .text_color(palette.text)
                        .child(draft_summary(draft)),
                )
                .child(
                    div()
                        .id(draft_delete_id(&delete_id))
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_shrink_0()
                        .w(px(24.0))
                        .h(px(24.0))
                        .rounded_md()
                        .cursor_pointer()
                        .hover(move |style| style.bg(palette.surface))
                        .tooltip(build_tooltip("删除草稿", palette))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            cx.stop_propagation();
                            this.delete_draft(&delete_id, cx);
                        }))
                        .child(
                            svg()
                                .data(ICON_DELETE.as_bytes())
                                .size(px(14.0))
                                .text_color(palette.text_muted),
                        ),
                );
            list = list.child(row);
        }
    }

    let panel = div()
        .id("drafts-panel")
        .flex()
        .flex_col()
        .w(px(DRAFTS_PANEL_WIDTH))
        .max_h(px(DRAFTS_PANEL_MAX_HEIGHT))
        .rounded_lg()
        .bg(palette.panel)
        .border_1()
        .border_color(palette.border)
        .shadow_lg()
        .overflow_hidden()
        .text_color(palette.text)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(header)
        .child(list);

    div()
        .id("drafts-overlay")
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
                this.toggle_drafts(cx);
            }),
        )
        .child(panel)
}
