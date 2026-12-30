//! Chat panel: conversation history and input area.

use gpui::prelude::*;
use gpui::{IntoElement, div, px};

use crate::app::{ChatRole, ChatState};
use crate::ui::theme::Theme;

/// Render the AI chat panel on the right-hand side of the window.
pub fn render(chat: &ChatState, palette: &'static Theme) -> impl IntoElement {
    let mut messages = div().flex().flex_col().flex_1().gap_3().overflow_hidden();

    if chat.messages.is_empty() {
        messages = messages.child(
            div()
                .text_sm()
                .text_color(palette.text_muted)
                .child("Describe the edit you want, for example \"brighten the photo by 1 stop\"."),
        );
    } else {
        for message in &chat.messages {
            let (author, color) = match message.role {
                ChatRole::User => ("You", palette.accent),
                ChatRole::Assistant => ("AI", palette.text_muted),
            };
            messages = messages.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_xs().text_color(color).child(author))
                    .child(div().text_sm().child(message.content.clone())),
            );
        }
    }

    let input_text = if chat.input.is_empty() {
        div()
            .text_color(palette.text_muted)
            .child("Ask the AI to edit your photo...")
    } else {
        div().text_color(palette.text).child(chat.input.clone())
    };

    div()
        .flex()
        .flex_col()
        .w(px(380.0))
        .h_full()
        .p_4()
        .gap_3()
        .bg(palette.panel)
        .border_l_1()
        .border_color(palette.border)
        .child(div().text_lg().child("Chat"))
        .child(messages)
        .child(
            div()
                .px_3()
                .py_2()
                .rounded_md()
                .bg(palette.surface)
                .border_1()
                .border_color(palette.border)
                .child(input_text),
        )
}
