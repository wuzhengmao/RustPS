//! 应用内设置弹窗：左侧固定导航 + 右侧固定标题行（含关闭按钮）+ 可滚动内容区。

use gpui::prelude::*;
use gpui::{
    ClickEvent, Context, Div, Entity, FontWeight, Hsla, IntoElement, MouseButton, SharedString,
    Stateful, div, px, svg,
};

use crate::app::App;
use crate::settings::ModelSettings;
use crate::settings::ThemeMode;
use crate::ui::ai_settings::env_override_hint;
use crate::ui::app_icon;
use crate::ui::text_input::TextInput;
use crate::ui::theme::Theme;
use crate::ui::tooltip::build_tooltip;

/// 设置弹窗宽度（px）。
pub const SETTINGS_DIALOG_WIDTH: f32 = 640.0;
/// 设置弹窗高度（px）。
pub const SETTINGS_DIALOG_HEIGHT: f32 = 520.0;
/// 右侧固定标题行高度（px），关闭按钮在此区域内、不随内容滚动。
pub const SETTINGS_HEADER_HEIGHT: f32 = 52.0;
/// 左侧分类导航宽度（px）。
pub const SETTINGS_NAV_WIDTH: f32 = 170.0;
/// 导航项高度（px）。
pub const SETTINGS_NAV_ITEM_HEIGHT: f32 = 36.0;

const ICON_CLOSE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path d="M3.5 3.5l9 9M12.5 3.5l-9 9" fill="none" stroke="#000" stroke-width="1.3" stroke-linecap="round"/></svg>"##;

/// 设置弹窗左侧分类。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsCategory {
    #[default]
    Appearance,
    Ai,
}

fn icon(data: &'static str, size: f32, color: Hsla) -> impl IntoElement {
    svg()
        .data(data.as_bytes())
        .flex_shrink_0()
        .size(px(size))
        .text_color(color)
}

fn category_button(
    id: &'static str,
    label: &'static str,
    category: SettingsCategory,
    current: SettingsCategory,
    palette: &'static Theme,
    cx: &mut Context<App>,
) -> impl IntoElement + use<> {
    let selected = category == current;
    let mut button = div()
        .id(id)
        .flex()
        .items_center()
        .w_full()
        .h(px(SETTINGS_NAV_ITEM_HEIGHT))
        .px_3()
        .rounded_md()
        .border_1()
        .text_sm()
        .cursor_pointer();
    if selected {
        button = button
            .border_color(palette.accent)
            .bg(palette.accent.opacity(0.16))
            .text_color(palette.accent);
    } else {
        button = button
            .border_color(palette.border)
            .bg(palette.surface)
            .text_color(palette.text)
            .hover(move |style| style.bg(palette.panel));
    }
    button
        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
            this.set_settings_category(category, cx);
        }))
        .child(label)
}

fn theme_option(
    id: &'static str,
    label: &'static str,
    mode: ThemeMode,
    current: ThemeMode,
    palette: &'static Theme,
    cx: &mut Context<App>,
) -> impl IntoElement + use<> {
    let selected = mode == current;
    let border = if selected {
        palette.accent
    } else {
        palette.border
    };
    let background = if selected {
        palette.surface
    } else {
        palette.panel
    };
    let indicator_border = if selected {
        palette.accent
    } else {
        palette.text_muted
    };

    let mut indicator = div()
        .flex()
        .items_center()
        .justify_center()
        .w(px(16.0))
        .h(px(16.0))
        .rounded_full()
        .border_1()
        .border_color(indicator_border);
    if selected {
        indicator = indicator.child(
            div()
                .w(px(8.0))
                .h(px(8.0))
                .rounded_full()
                .bg(palette.accent),
        );
    }

    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .w_full()
        .px_4()
        .py_3()
        .rounded_md()
        .border_1()
        .border_color(border)
        .bg(background)
        .cursor_pointer()
        .hover(move |style| style.bg(palette.surface))
        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
            this.set_theme_mode(mode, cx);
        }))
        .child(indicator)
        .child(div().text_sm().child(label))
}

fn labeled_input(
    label: &'static str,
    input: &Entity<TextInput>,
    palette: &'static Theme,
) -> impl IntoElement + use<> {
    input_section(label, None, input, palette)
}

fn input_section(
    label: &'static str,
    hint: Option<&'static str>,
    input: &Entity<TextInput>,
    palette: &'static Theme,
) -> impl IntoElement + use<> {
    let mut section = div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_sm().text_color(palette.text_muted).child(label))
        .child(input.clone());
    if let Some(hint) = hint {
        section = section.child(div().text_xs().text_color(palette.text_muted).child(hint));
    }
    section
}

fn action_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    palette: &'static Theme,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .h(px(28.0))
        .px_3()
        .rounded_md()
        .bg(palette.surface)
        .border_1()
        .border_color(palette.border)
        .text_sm()
        .text_color(palette.text)
        .cursor_pointer()
        .hover(move |style| style.border_color(palette.accent).bg(palette.panel))
        .child(label)
}

/// 渲染设置弹窗遮罩。
#[allow(clippy::too_many_arguments)]
pub fn render(
    current: ThemeMode,
    category: SettingsCategory,
    profile_name_input: &Entity<TextInput>,
    base_url_input: &Entity<TextInput>,
    model_input: &Entity<TextInput>,
    api_key_input: &Entity<TextInput>,
    memory_input: &Entity<TextInput>,
    max_requests_input: &Entity<TextInput>,
    ai_vision_enabled: bool,
    model_settings: &ModelSettings,
    ai_models: &[String],
    ai_models_error: Option<&str>,
    ai_models_loading: bool,
    ai_status: Option<&std::result::Result<(), String>>,
    palette: &'static Theme,
    cx: &mut Context<App>,
) -> impl IntoElement + use<> {
    let scrim = palette.background.opacity(0.65);

    let nav = div()
        .flex()
        .flex_col()
        .w(px(SETTINGS_NAV_WIDTH))
        .h_full()
        .flex_shrink_0()
        .bg(palette.surface)
        .border_r_1()
        .border_color(palette.border)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .h(px(SETTINGS_HEADER_HEIGHT))
                .px_4()
                .flex_shrink_0()
                .child(app_icon::render(18.0))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.text)
                        .child("设置"),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .child(category_button(
                    "settings-category-appearance",
                    "外观",
                    SettingsCategory::Appearance,
                    category,
                    palette,
                    cx,
                ))
                .child(category_button(
                    "settings-category-ai",
                    "AI",
                    SettingsCategory::Ai,
                    category,
                    palette,
                    cx,
                )),
        );

    let title = match category {
        SettingsCategory::Appearance => "外观",
        SettingsCategory::Ai => "AI",
    };

    let header = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .h(px(SETTINGS_HEADER_HEIGHT))
        .flex_shrink_0()
        .w_full()
        .px_6()
        .border_b_1()
        .border_color(palette.border)
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.text)
                .child(title),
        )
        .child(
            div()
                .id("settings-close")
                .flex()
                .items_center()
                .justify_center()
                .w(px(28.0))
                .h(px(28.0))
                .rounded_md()
                .cursor_pointer()
                .hover(move |style| style.bg(palette.surface))
                .tooltip(build_tooltip("关闭设置", palette))
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    this.close_settings(cx);
                }))
                .child(icon(ICON_CLOSE, 14.0, palette.text)),
        );

    let mut content = div()
        .id("settings-content")
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .min_w(px(0.0))
        .w_full()
        .px_6()
        .py_5()
        .gap_4()
        .overflow_y_scroll();

    match category {
        SettingsCategory::Appearance => {
            content = content
                .child(div().text_sm().text_color(palette.text_muted).child("主题"))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(theme_option(
                            "theme-option-light",
                            "浅色",
                            ThemeMode::Light,
                            current,
                            palette,
                            cx,
                        ))
                        .child(theme_option(
                            "theme-option-dark",
                            "深色",
                            ThemeMode::Dark,
                            current,
                            palette,
                            cx,
                        ))
                        .child(theme_option(
                            "theme-option-system",
                            "跟随系统",
                            ThemeMode::System,
                            current,
                            palette,
                            cx,
                        )),
                );
        }
        SettingsCategory::Ai => {
            content = content.child(labeled_input("档案名称", profile_name_input, palette));

            let active_id = model_settings.active().map(|profile| profile.id.clone());
            let mut profile_list = div().flex().flex_col().gap_1();
            for profile in &model_settings.profiles {
                let selected = active_id.as_deref() == Some(profile.id.as_str());
                let profile_id = profile.id.clone();
                let mut option = div()
                    .id(format!("ai-profile-option-{}", profile.id))
                    .flex()
                    .items_center()
                    .w_full()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .border_1()
                    .text_sm()
                    .cursor_pointer();
                if selected {
                    option = option
                        .bg(palette.surface)
                        .border_color(palette.accent)
                        .text_color(palette.accent);
                } else {
                    option = option
                        .border_color(palette.border)
                        .text_color(palette.text)
                        .hover(move |style| style.bg(palette.surface));
                }
                profile_list = profile_list.child(
                    option
                        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.select_model_profile(&profile_id, cx);
                        }))
                        .child(profile.summary()),
                );
            }
            content = content.child(profile_list);
            content = content.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        action_button("ai-profile-new", "新建档案", palette).on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                this.new_model_profile(cx);
                            },
                        )),
                    )
                    .child(
                        action_button("ai-profile-delete", "删除档案", palette).on_click(
                            cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.delete_model_profile(cx);
                            }),
                        ),
                    ),
            );

            content = content.child(labeled_input("Base URL", base_url_input, palette));

            let mut model_section =
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(labeled_input("模型", model_input, palette));
            if ai_models_loading {
                model_section = model_section.child(
                    div()
                        .id("ai-models-fetch")
                        .flex()
                        .items_center()
                        .justify_center()
                        .h(px(28.0))
                        .px_3()
                        .rounded_md()
                        .bg(palette.surface)
                        .border_1()
                        .border_color(palette.border)
                        .text_sm()
                        .text_color(palette.text_muted)
                        .child("加载中…"),
                );
            } else {
                model_section = model_section.child(
                    action_button("ai-models-fetch", "获取模型列表", palette).on_click(
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.fetch_models(window, cx);
                        }),
                    ),
                );
            }
            if let Some(error) = ai_models_error {
                model_section = model_section.child(
                    div()
                        .text_xs()
                        .text_color(palette.danger)
                        .child(error.to_string()),
                );
            }
            if !ai_models.is_empty() {
                let mut list = div().flex().flex_col().gap_1();
                for (index, model) in ai_models.iter().enumerate() {
                    list = list.child(
                        div()
                            .id(format!("ai-model-option-{index}"))
                            .flex()
                            .items_center()
                            .w_full()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .text_xs()
                            .text_color(palette.text)
                            .cursor_pointer()
                            .hover(move |style| style.bg(palette.surface))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.choose_model_from_list(index, cx);
                            }))
                            .child(model.clone()),
                    );
                }
                model_section = model_section.child(list);
            }
            content = content.child(model_section);

            content = content.child(labeled_input("API Key", api_key_input, palette));
            let env = |key: &str| std::env::var_os(key);
            if let Some(hint) = env_override_hint(&env) {
                content = content.child(div().text_xs().text_color(palette.text_muted).child(hint));
            }
            content = content.child(input_section(
                "单次消息模型请求上限",
                Some("范围 1–100，默认 8"),
                max_requests_input,
                palette,
            ));
            let vision_border = if ai_vision_enabled {
                palette.accent
            } else {
                palette.border
            };
            let vision_background = if ai_vision_enabled {
                palette.surface
            } else {
                palette.panel
            };
            let vision_status_color = if ai_vision_enabled {
                palette.accent
            } else {
                palette.text_muted
            };
            content = content.child(
                div()
                    .id("ai-vision-toggle")
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .px_4()
                    .py_3()
                    .rounded_md()
                    .border_1()
                    .border_color(vision_border)
                    .bg(vision_background)
                    .text_sm()
                    .cursor_pointer()
                    .hover(move |style| style.bg(palette.surface))
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.toggle_vision(cx);
                    }))
                    .child("支持图片输入（视觉）")
                    .child(
                        div()
                            .text_color(vision_status_color)
                            .child(if ai_vision_enabled { "开" } else { "关" }),
                    ),
            );
            content = content.child(labeled_input("长期记忆", memory_input, palette));
            let save_button = action_button("ai-settings-save", "保存", palette).on_click(
                cx.listener(|this, _: &ClickEvent, _window, cx| {
                    this.save_ai_settings(cx);
                }),
            );
            let mut row = div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(save_button);
            if let Some(status) = ai_status {
                let (text, color) = match status {
                    Ok(()) => ("已保存".to_string(), palette.accent),
                    Err(error) => (error.clone(), palette.danger),
                };
                row = row.child(div().text_sm().text_color(color).child(text));
            }
            content = content.child(row);
        }
    }

    let dialog = div()
        .id("settings-dialog")
        .flex()
        .flex_row()
        .w(px(SETTINGS_DIALOG_WIDTH))
        .h(px(SETTINGS_DIALOG_HEIGHT))
        .rounded_lg()
        .bg(palette.panel)
        .border_1()
        .border_color(palette.border)
        .shadow_lg()
        .overflow_hidden()
        .text_color(palette.text)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(nav)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w(px(0.0))
                .h_full()
                .child(header)
                .child(content),
        );

    div()
        .id("settings-overlay")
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
                this.close_settings(cx);
            }),
        )
        .child(dialog)
}
