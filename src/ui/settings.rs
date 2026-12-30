//! In-app settings dialog: centered modal with category navigation and theme options.

use gpui::prelude::*;
use gpui::{
    ClickEvent, Context, FontWeight, Hsla, IntoElement, MouseButton, div, px, svg,
};

use crate::app::App;
use crate::settings::ThemeMode;
use crate::ui::theme::Theme;

const ICON_CLOSE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path d="M3.5 3.5l9 9M12.5 3.5l-9 9" fill="none" stroke="#000" stroke-width="1.3" stroke-linecap="round"/></svg>"##;

fn icon(data: &'static str, size: f32, color: Hsla) -> impl IntoElement {
    svg()
        .data(data.as_bytes())
        .flex_shrink_0()
        .size(px(size))
        .text_color(color)
}

fn theme_option(
    id: &'static str,
    label: &'static str,
    mode: ThemeMode,
    current: ThemeMode,
    palette: &'static Theme,
    cx: &mut Context<App>,
) -> impl IntoElement {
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

/// Render the settings modal overlay.
pub fn render(
    current: ThemeMode,
    palette: &'static Theme,
    cx: &mut Context<App>,
) -> impl IntoElement {
    let scrim = palette.background.opacity(0.65);

    let nav = div()
        .flex()
        .flex_col()
        .w(px(170.0))
        .h_full()
        .p_4()
        .gap_2()
        .flex_shrink_0()
        .bg(palette.surface)
        .border_r_1()
        .border_color(palette.border)
        .child(
            div()
                .px_2()
                .text_sm()
                .text_color(palette.text_muted)
                .child("设置"),
        )
        .child(
            div()
                .flex()
                .items_center()
                .px_3()
                .py_2()
                .rounded_md()
                .bg(palette.panel)
                .text_sm()
                .text_color(palette.accent)
                .child("外观"),
        );

    let content = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .p_6()
        .gap_4()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::MEDIUM)
                        .child("外观"),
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
                        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                            this.close_settings(cx);
                        }))
                        .child(icon(ICON_CLOSE, 14.0, palette.text)),
                ),
        )
        .child(
            div()
                .text_sm()
                .text_color(palette.text_muted)
                .child("主题"),
        )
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

    let dialog = div()
        .id("settings-dialog")
        .flex()
        .flex_row()
        .w(px(640.0))
        .h(px(420.0))
        .rounded_lg()
        .bg(palette.panel)
        .border_1()
        .border_color(palette.border)
        .shadow_lg()
        .overflow_hidden()
        .text_color(palette.text)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(nav)
        .child(content);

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
