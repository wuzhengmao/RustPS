//! 对话面板：消息历史、执行步骤与输入区。

use gpui::prelude::*;
use gpui::{ClickEvent, Context, Entity, IntoElement, div, px};

use crate::app::App;
use crate::llm::ExecutedStep;
use crate::settings::ModelSettings;
use crate::ui::text_input::TextInput;
use crate::ui::theme::Theme;

/// 对话消息的发送方角色。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatRole {
    User,
    Assistant,
    System,
}

/// 对话面板中的一条消息。
#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub role: ChatRole,
    pub content: String,
    pub steps: Vec<ExecutedStep>,
}

/// 对话面板状态。
#[derive(Debug, Default)]
pub struct ChatState {
    pub messages: Vec<ChatMessage>,
    pub is_busy: bool,
}

impl ChatState {
    pub fn push_user(&mut self, text: impl Into<String>) {
        self.messages.push(ChatMessage {
            role: ChatRole::User,
            content: text.into(),
            steps: Vec::new(),
        });
    }

    pub fn push_assistant(&mut self, text: impl Into<String>, steps: Vec<ExecutedStep>) {
        self.messages.push(ChatMessage {
            role: ChatRole::Assistant,
            content: text.into(),
            steps,
        });
    }

    pub fn push_system(&mut self, text: impl Into<String>) {
        self.messages.push(ChatMessage {
            role: ChatRole::System,
            content: text.into(),
            steps: Vec::new(),
        });
    }
}

fn role_label(role: ChatRole, palette: &'static Theme) -> (&'static str, gpui::Hsla) {
    match role {
        ChatRole::User => ("你", palette.accent),
        ChatRole::Assistant => ("AI", palette.text_muted),
        ChatRole::System => ("系统", palette.danger),
    }
}

/// 渲染右侧 AI 助手对话面板。
pub fn render(
    chat: &ChatState,
    chat_input: &Entity<TextInput>,
    model_settings: &ModelSettings,
    model_menu_open: bool,
    palette: &'static Theme,
    cx: &mut Context<App>,
) -> impl IntoElement + use<> {
    let mut messages = div().flex().flex_col().flex_1().gap_3().overflow_hidden();

    if chat.messages.is_empty() {
        messages = messages.child(
            div()
                .text_sm()
                .text_color(palette.text_muted)
                .child("描述你想怎么修图，例如“把照片调亮一点”"),
        );
    } else {
        for message in &chat.messages {
            let (label, color) = role_label(message.role, palette);
            let mut block = div()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().text_xs().text_color(color).child(label))
                .child(
                    div()
                        .text_sm()
                        .text_color(palette.text)
                        .child(message.content.clone()),
                );
            for step in &message.steps {
                let step_color = if step.ok {
                    palette.text_muted
                } else {
                    palette.danger
                };
                block = block.child(
                    div()
                        .text_xs()
                        .text_color(step_color)
                        .child(step.summary()),
                );
            }
            messages = messages.child(block);
        }
    }

    if chat.is_busy {
        messages = messages.child(
            div()
                .text_sm()
                .text_color(palette.text_muted)
                .child("思考中…"),
        );
    }

    let send_label = if chat.is_busy { "发送中…" } else { "发送" };
    let mut send_button = div()
        .id("chat-send")
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .h(px(32.0))
        .px_3()
        .rounded_md()
        .border_1()
        .text_sm();
    if chat.is_busy {
        send_button = send_button
            .bg(palette.surface)
            .border_color(palette.border)
            .text_color(palette.text_muted);
    } else {
        send_button = send_button
            .bg(palette.accent)
            .border_color(palette.accent)
            .text_color(palette.background)
            .cursor_pointer()
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.send_chat(window, cx);
            }));
    }

    let active_profile = model_settings.active();
    let mut header = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .w_full()
        .child(div().text_lg().child("AI 助手"));
    if let Some(active) = active_profile {
        let label = format!("{} ▾", active.summary());
        header = header.child(
            div()
                .id("chat-model-button")
                .flex()
                .items_center()
                .h(px(24.0))
                .px_2()
                .rounded_md()
                .bg(palette.panel)
                .border_1()
                .border_color(palette.border)
                .text_xs()
                .text_color(palette.text)
                .cursor_pointer()
                .hover(move |style| style.border_color(palette.accent))
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    this.toggle_model_menu(cx);
                }))
                .child(label),
        );
    }

    let mut menu = div().flex().flex_col().gap_1();
    if model_menu_open && !model_settings.profiles.is_empty() {
        for profile in &model_settings.profiles {
            let selected = active_profile.is_some_and(|active| active.id == profile.id);
            let option_id = format!("chat-model-option-{}", profile.id);
            let profile_id = profile.id.clone();
            let mut option = div()
                .id(option_id)
                .flex()
                .items_center()
                .w_full()
                .px_2()
                .py_1()
                .rounded_md()
                .text_xs()
                .cursor_pointer();
            if selected {
                option = option
                    .bg(palette.surface)
                    .border_1()
                    .border_color(palette.accent)
                    .text_color(palette.accent);
            } else {
                option = option
                    .text_color(palette.text)
                    .hover(move |style| style.bg(palette.surface));
            }
            menu = menu.child(
                option
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.select_model_profile(&profile_id, cx);
                    }))
                    .child(profile.summary()),
            );
        }
    }

    let mut panel = div()
        .flex()
        .flex_col()
        .w(px(380.0))
        .h_full()
        .p_4()
        .gap_3()
        .bg(palette.panel)
        .border_l_1()
        .border_color(palette.border)
        .child(header);
    if model_menu_open && !model_settings.profiles.is_empty() {
        panel = panel.child(menu);
    }

    panel
        .child(messages)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(div().flex_1().min_w(px(0.0)).child(chat_input.clone()))
                .child(send_button.child(send_label)),
        )
}
