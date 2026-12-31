//! 调整栏滤镜页签：横向排列 6 个预设按钮。

use gpui::prelude::*;
use gpui::{ClickEvent, Context, IntoElement, div, px};

use crate::app::App;
use crate::engine::filter::ALL;
use crate::engine::FilterPreset;
use crate::ui::theme::Theme;

/// 滤镜按钮元素 id，形如 `filter-black_white`。
pub fn button_id(preset: FilterPreset) -> String {
    format!("filter-{}", preset.id())
}

fn preset_button(
    preset: FilterPreset,
    selected: bool,
    palette: &'static Theme,
    cx: &mut Context<App>,
) -> impl IntoElement {
    let mut button = div()
        .id(button_id(preset))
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
            .bg(palette.panel)
            .border_color(palette.accent)
            .text_color(palette.accent);
    } else {
        button = button
            .bg(palette.surface)
            .border_color(palette.border)
            .text_color(palette.text_muted)
            .hover(move |style| style.border_color(palette.accent).text_color(palette.text));
    }
    button
        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
            this.set_filter(preset, cx);
        }))
        .child(preset.display_name())
}

/// 渲染滤镜页签内容：横向 6 个预设按钮，当前预设高亮。
pub fn render(
    preset: FilterPreset,
    palette: &'static Theme,
    cx: &mut Context<App>,
) -> impl IntoElement {
    let mut row = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1();
    for candidate in ALL {
        row = row.child(preset_button(candidate, candidate == preset, palette, cx));
    }
    row
}
