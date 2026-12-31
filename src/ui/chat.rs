//! 对话面板：消息历史、执行步骤与推理过程折叠、复制与撤回、输入区。

use std::collections::HashSet;

use gpui::prelude::*;
use gpui::{ClickEvent, Context, Entity, Hsla, IntoElement, ScrollHandle, div, px, relative, svg};

use crate::app::App;
use crate::llm::{CANCELED_MESSAGE, ExecutedStep};
use crate::settings::ModelSettings;
use crate::ui::layout::CHAT_PANEL_WIDTH;
use crate::ui::text_input::TextInput;
use crate::ui::theme::Theme;
use crate::ui::tooltip::build_tooltip;

/// 复制按钮的图标（两张重叠的纸）。
const ICON_COPY: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 16 16"><rect x="5.2" y="5.2" width="8" height="8" rx="1.2" fill="none" stroke="#000" stroke-width="1.3"/><path d="M10.8 3.2H4.2a1 1 0 0 0-1 1v6.6" fill="none" stroke="#000" stroke-width="1.3" stroke-linecap="round"/></svg>"##;

/// 撤回按钮的图标（逆时针回退箭头）。
const ICON_RETRACT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 16 16"><path d="M5.4 3.4L2.4 6.4l3 3" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/><path d="M2.8 6.4h5.6a4 4 0 0 1 4 4v1.4" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/></svg>"##;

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
    /// 本轮推理（思考）文本，仅界面展示，不写入持久化会话。
    pub reasoning: Option<String>,
}

/// 对话面板状态。
#[derive(Debug, Default)]
pub struct ChatState {
    pub messages: Vec<ChatMessage>,
    pub is_busy: bool,
    /// 当前流式回复已累积的文本。
    pub streaming: String,
    /// 当前流式回复已累积的推理文本。
    pub streaming_reasoning: String,
}

impl ChatState {
    /// 开始新一轮流式回复，清空上一轮残留的文本与推理。
    pub fn begin_streaming(&mut self) {
        self.streaming.clear();
        self.streaming_reasoning.clear();
    }

    /// 追加一段流式文本增量。
    pub fn append_streaming(&mut self, delta: &str) {
        self.streaming.push_str(delta);
    }

    /// 追加一段流式推理增量。
    pub fn append_reasoning(&mut self, delta: &str) {
        self.streaming_reasoning.push_str(delta);
    }

    /// 取走并清空当前的流式文本。
    pub fn take_streaming(&mut self) -> String {
        std::mem::take(&mut self.streaming)
    }

    /// 取走并清空当前的流式推理文本。
    pub fn take_reasoning(&mut self) -> String {
        std::mem::take(&mut self.streaming_reasoning)
    }

    pub fn push_user(&mut self, text: impl Into<String>) {
        self.messages.push(ChatMessage {
            role: ChatRole::User,
            content: text.into(),
            steps: Vec::new(),
            reasoning: None,
        });
    }

    pub fn push_assistant(&mut self, text: impl Into<String>, steps: Vec<ExecutedStep>) {
        self.push_assistant_with_reasoning(text, steps, None);
    }

    /// 追加一条助手消息，可附带推理文本。
    pub fn push_assistant_with_reasoning(
        &mut self,
        text: impl Into<String>,
        steps: Vec<ExecutedStep>,
        reasoning: Option<String>,
    ) {
        self.messages.push(ChatMessage {
            role: ChatRole::Assistant,
            content: text.into(),
            steps,
            reasoning,
        });
    }

    pub fn push_system(&mut self, text: impl Into<String>) {
        self.messages.push(ChatMessage {
            role: ChatRole::System,
            content: text.into(),
            steps: Vec::new(),
            reasoning: None,
        });
    }

    /// 撤回 `index` 处的用户消息及其后的所有消息，返回被撤回的用户文本。
    ///
    /// `index` 处不是用户消息或越界时返回 `None` 且不修改任何状态。
    pub fn retract_at(&mut self, index: usize) -> Option<String> {
        let message = self.messages.get(index)?;
        if message.role != ChatRole::User {
            return None;
        }
        let text = message.content.clone();
        self.messages.truncate(index);
        Some(text)
    }

    /// 删除 `index` 及其之前的全部消息，返回被删掉的最后一条（`index` 处）消息。
    pub fn remove_through(&mut self, index: usize) -> Option<ChatMessage> {
        if index >= self.messages.len() {
            return None;
        }
        let tail = self.messages.split_off(index + 1);
        let head = std::mem::replace(&mut self.messages, tail);
        head.into_iter().next_back()
    }
}

/// 消息区滚动容器 id。
pub const MESSAGES_ID: &str = "chat-messages";

/// 复制按钮 id：`chat-copy-{index}`。
pub fn copy_button_id(index: usize) -> String {
    format!("chat-copy-{index}")
}

/// 工具调用折叠行 id：`chat-steps-{index}`。
pub fn steps_button_id(index: usize) -> String {
    format!("chat-steps-{index}")
}

/// 推理折叠行 id：`chat-reasoning-{index}`。
pub fn reasoning_button_id(index: usize) -> String {
    format!("chat-reasoning-{index}")
}

/// 撤回按钮 id：`chat-retract-{index}`。
pub fn retract_button_id(index: usize) -> String {
    format!("chat-retract-{index}")
}

/// 工具调用折叠行的摘要文本：`{n} 步 · {第一个工具}`，`n > 1` 时后缀「 等」。
pub fn steps_summary_line(steps: &[ExecutedStep]) -> String {
    let Some(first) = steps.first() else {
        return String::new();
    };
    if steps.len() == 1 {
        format!("1 步 · {}", first.tool)
    } else {
        format!("{} 步 · {} 等", steps.len(), first.tool)
    }
}

/// 单行折叠预览：连续空白压成单个空格，超过 `max_chars` 个字符时截断并加 `…`。
pub fn brief_preview(text: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() > max_chars {
        let prefix: String = collapsed.chars().take(max_chars).collect();
        format!("{prefix}…")
    } else {
        collapsed
    }
}

/// 新消息是否应自动滚到底部：`offset_y` 为距顶部滚动距离，距底 80px 内即跟随。
pub fn should_follow_scroll(offset_y: f32, content_height: f32, viewport_height: f32) -> bool {
    content_height - offset_y - viewport_height <= 80.0
}

/// 系统消息的配色：取消提示用弱化色，其余（错误）用警示色。
fn system_color(content: &str, palette: &'static Theme) -> Hsla {
    if content == CANCELED_MESSAGE {
        palette.text_muted
    } else {
        palette.danger
    }
}

fn small_button(
    id: String,
    label: impl IntoElement,
    tooltip: String,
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
        .h(px(20.0))
        .px_1()
        .rounded_md()
        .text_xs()
        .text_color(palette.text_muted)
        .cursor_pointer()
        .hover(move |style| style.bg(palette.surface).text_color(palette.text))
        .tooltip(build_tooltip(tooltip, palette))
        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
            on_click(this, cx);
        }))
        .child(label)
}

fn icon_action_button(
    id: String,
    icon_data: &'static str,
    tooltip: String,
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
        .w(px(20.0))
        .h(px(20.0))
        .rounded_md()
        .text_color(palette.text_muted)
        .cursor_pointer()
        .hover(move |style| style.bg(palette.surface).text_color(palette.text))
        .tooltip(build_tooltip(tooltip, palette))
        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
            on_click(this, cx);
        }))
        .child(
            svg()
                .data(icon_data.as_bytes())
                .size(px(12.0))
                .text_color(palette.text_muted),
        )
}

/// 渲染右侧 AI 助手对话面板。
#[allow(clippy::too_many_arguments)]
pub fn render(
    chat: &ChatState,
    chat_input: &Entity<TextInput>,
    model_settings: &ModelSettings,
    model_menu_open: bool,
    scroll: &ScrollHandle,
    steps_open: &HashSet<usize>,
    palette: &'static Theme,
    cx: &mut Context<App>,
) -> impl IntoElement + use<> {
    let mut messages = div()
        .id(MESSAGES_ID)
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .gap_2()
        .overflow_y_scroll()
        .track_scroll(scroll);

    if chat.messages.is_empty() {
        messages = messages.child(
            div()
                .text_sm()
                .text_color(palette.text_muted)
                .child("描述你想怎么修图，例如“把照片调亮一点”"),
        );
    } else {
        for (index, message) in chat.messages.iter().enumerate() {
            let expanded = steps_open.contains(&index);
            let bubble_color = palette.text;
            match message.role {
                ChatRole::User => {
                    let mut actions =
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .child(small_button(
                                copy_button_id(index),
                                svg()
                                    .data(ICON_COPY.as_bytes())
                                    .size(px(12.0))
                                    .text_color(palette.text_muted),
                                "复制消息内容".to_string(),
                                palette,
                                cx,
                                move |this, cx| this.copy_message(index, cx),
                            ));
                    if !chat.is_busy {
                        actions = actions.child(icon_action_button(
                            retract_button_id(index),
                            ICON_RETRACT,
                            "撤回该轮对话并回退期间的图片修改".to_string(),
                            palette,
                            cx,
                            move |this, cx| this.retract_turn(index, cx),
                        ));
                    }
                    messages = messages.child(
                        div().flex().flex_row().justify_end().w_full().child(
                            div()
                                .flex()
                                .flex_col()
                                .items_end()
                                .gap_1()
                                .max_w(relative(0.92))
                                .child(
                                    div()
                                        .rounded_lg()
                                        .px_3()
                                        .py_2()
                                        .bg(palette.accent.opacity(0.18))
                                        .text_sm()
                                        .text_color(bubble_color)
                                        .child(message.content.clone()),
                                )
                                .child(actions),
                        ),
                    );
                }
                ChatRole::Assistant => {
                    let mut block = div().flex().flex_col().items_start().gap_1();
                    if let Some(reasoning) = message
                        .reasoning
                        .as_deref()
                        .filter(|text| !text.trim().is_empty())
                    {
                        let preview = if expanded {
                            reasoning.to_string()
                        } else {
                            format!("思考：{}", brief_preview(reasoning, 40))
                        };
                        block = block.child(
                            div()
                                .id(reasoning_button_id(index))
                                .text_xs()
                                .text_color(palette.text_muted)
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                    this.toggle_chat_steps(index, cx);
                                }))
                                .child(preview),
                        );
                    }
                    if !message.steps.is_empty() {
                        let summary = steps_summary_line(&message.steps);
                        block = block.child(
                            div()
                                .id(steps_button_id(index))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .text_xs()
                                .text_color(palette.text_muted)
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                    this.toggle_chat_steps(index, cx);
                                }))
                                .child(format!(
                                    "{} 工具调用 · {summary}",
                                    if expanded { "▾" } else { "▸" }
                                )),
                        );
                        if expanded {
                            for step in &message.steps {
                                let color = if step.ok {
                                    palette.text_muted
                                } else {
                                    palette.danger
                                };
                                block = block
                                    .child(div().text_xs().text_color(color).child(step.summary()));
                            }
                        }
                    }
                    let mut bubble_row = div().flex().flex_row().items_end().gap_1().w_full();
                    bubble_row = bubble_row
                        .child(
                            div().flex().flex_col().gap_1().max_w(relative(0.92)).child(
                                div()
                                    .rounded_lg()
                                    .px_3()
                                    .py_2()
                                    .bg(palette.surface)
                                    .text_sm()
                                    .text_color(bubble_color)
                                    .child(message.content.clone()),
                            ),
                        )
                        .child(small_button(
                            copy_button_id(index),
                            svg()
                                .data(ICON_COPY.as_bytes())
                                .size(px(12.0))
                                .text_color(palette.text_muted),
                            "复制消息内容".to_string(),
                            palette,
                            cx,
                            move |this, cx| this.copy_message(index, cx),
                        ));
                    messages = messages.child(block.child(bubble_row));
                }
                ChatRole::System => {
                    messages = messages.child(
                        div()
                            .flex()
                            .justify_center()
                            .w_full()
                            .text_xs()
                            .text_color(system_color(&message.content, palette))
                            .child(message.content.clone()),
                    );
                }
            }
        }
    }

    if chat.is_busy {
        if !chat.streaming_reasoning.is_empty() {
            messages = messages.child(div().text_xs().text_color(palette.text_muted).child(
                format!("思考：{}", brief_preview(&chat.streaming_reasoning, 80)),
            ));
        }
        if chat.streaming.is_empty() && chat.streaming_reasoning.is_empty() {
            messages = messages.child(
                div()
                    .text_sm()
                    .text_color(palette.text_muted)
                    .child("思考中…"),
            );
        } else if !chat.streaming.is_empty() {
            messages = messages.child(
                div().flex().flex_row().w_full().child(
                    div()
                        .max_w(relative(0.92))
                        .rounded_lg()
                        .px_3()
                        .py_2()
                        .bg(palette.surface)
                        .text_sm()
                        .text_color(palette.text)
                        .child(chat.streaming.clone()),
                ),
            );
        }
    }

    let action_button = if chat.is_busy {
        div()
            .id("chat-cancel")
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .h(px(32.0))
            .px_3()
            .rounded_md()
            .border_1()
            .text_sm()
            .bg(palette.surface)
            .border_color(palette.danger)
            .text_color(palette.danger)
            .cursor_pointer()
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.cancel_chat(cx);
            }))
            .child("停止")
    } else {
        div()
            .id("chat-send")
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .h(px(32.0))
            .px_3()
            .rounded_md()
            .border_1()
            .text_sm()
            .bg(palette.accent)
            .border_color(palette.accent)
            .text_color(palette.background)
            .cursor_pointer()
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.send_chat(window, cx);
            }))
            .child("发送")
    };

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
        .w(px(CHAT_PANEL_WIDTH))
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

    panel.child(messages).child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(div().flex_1().min_w(px(0.0)).child(chat_input.clone()))
            .child(action_button),
    )
}
