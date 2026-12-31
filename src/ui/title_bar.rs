//! Integrated 40px title bar with quick actions and window controls.

use gpui::prelude::*;
use gpui::{
    ClickEvent, Context, FontWeight, Hsla, IntoElement, Window, WindowControlArea, div, px, svg,
};

use crate::app::App;
use crate::ui::app_icon;
use crate::ui::theme::Theme;

pub const TITLE_BAR_HEIGHT: f32 = 40.0;

const ICON_OPEN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path d="M1.5 3.2h4.6l1.4 1.6h7v7.9h-13z" fill="none" stroke="#000" stroke-width="1.3" stroke-linejoin="round"/></svg>"##;

const ICON_SAVE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path d="M2.5 2.5h8.3l2.7 2.7v8.3h-11z" fill="none" stroke="#000" stroke-width="1.3" stroke-linejoin="round"/><path d="M5.2 2.5v3.4h5.2V2.5" fill="none" stroke="#000" stroke-width="1.3" stroke-linejoin="round"/><rect x="4.8" y="8.6" width="6.4" height="4.9" rx="0.6" fill="none" stroke="#000" stroke-width="1.3"/></svg>"##;

const ICON_SETTINGS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path d="M1.8 4h12.4M1.8 8h12.4M1.8 12h12.4" fill="none" stroke="#000" stroke-width="1.3" stroke-linecap="round"/><circle cx="5" cy="4" r="1.9" fill="none" stroke="#000" stroke-width="1.3"/><circle cx="10.5" cy="8" r="1.9" fill="none" stroke="#000" stroke-width="1.3"/><circle cx="6.5" cy="12" r="1.9" fill="none" stroke="#000" stroke-width="1.3"/></svg>"##;

const ICON_UNDO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path d="M5.4 3.4L2.4 6.4l3 3" fill="none" stroke="#000" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/><path d="M2.8 6.4h5.6a4 4 0 0 1 4 4v1.4" fill="none" stroke="#000" stroke-width="1.4" stroke-linecap="round"/></svg>"##;

const ICON_REDO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path d="M10.6 3.4l3 3-3 3" fill="none" stroke="#000" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/><path d="M13.2 6.4H7.6a4 4 0 0 0-4 4v1.4" fill="none" stroke="#000" stroke-width="1.4" stroke-linecap="round"/></svg>"##;

const ICON_MINIMIZE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path d="M3 8h10" fill="none" stroke="#000" stroke-width="1.3" stroke-linecap="round"/></svg>"##;

const ICON_MAXIMIZE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><rect x="3.2" y="3.2" width="9.6" height="9.6" rx="1" fill="none" stroke="#000" stroke-width="1.3"/></svg>"##;

const ICON_RESTORE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path d="M5.2 5.2V3.6h7.2v7.2h-1.6" fill="none" stroke="#000" stroke-width="1.3" stroke-linejoin="round"/><rect x="3.6" y="5.2" width="7.2" height="7.2" rx="1" fill="none" stroke="#000" stroke-width="1.3"/></svg>"##;

const ICON_CLOSE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path d="M3.5 3.5l9 9M12.5 3.5l-9 9" fill="none" stroke="#000" stroke-width="1.3" stroke-linecap="round"/></svg>"##;

fn icon(data: &'static str, size: f32, color: Hsla) -> impl IntoElement {
    svg()
        .data(data.as_bytes())
        .flex_shrink_0()
        .size(px(size))
        .text_color(color)
}

fn control_button(
    id: &'static str,
    icon_data: &'static str,
    palette: &'static Theme,
    area: WindowControlArea,
    hover_bg: Hsla,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let button = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .w(px(46.0))
        .h_full()
        .cursor_pointer()
        .window_control_area(area)
        .hover(move |style| style.bg(hover_bg))
        .child(icon(icon_data, 15.0, palette.text));
    #[cfg(not(target_os = "windows"))]
    let button = button.on_click(on_click);
    #[cfg(target_os = "windows")]
    let _ = on_click;
    button
}

/// 32×32 图标按钮；不可用时降低不透明度且不绑定点击。
fn icon_button(
    id: &'static str,
    icon_data: &'static str,
    palette: &'static Theme,
    enabled: bool,
    cx: &mut Context<App>,
    on_click: impl Fn(&mut App, &mut Window, &mut Context<App>) + 'static,
) -> impl IntoElement {
    let mut button = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .w(px(32.0))
        .h(px(32.0))
        .rounded_md()
        .child(icon(icon_data, 16.0, palette.text));
    if enabled {
        button = button
            .cursor_pointer()
            .hover(move |style| style.bg(palette.surface))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                on_click(this, window, cx);
            }));
    } else {
        button = button.opacity(0.4);
    }
    button
}

/// Render the title bar for the main window.
pub fn render(
    title: &str,
    palette: &'static Theme,
    is_maximized: bool,
    has_image: bool,
    can_undo: bool,
    can_redo: bool,
    cx: &mut Context<App>,
) -> impl IntoElement {
    let left = div()
        .flex()
        .flex_row()
        .items_center()
        .h_full()
        .flex_shrink_1()
        .min_w(px(0.0))
        .overflow_hidden()
        .pl_3()
        .gap_2()
        .child(app_icon::render(18.0))
        .child(
            div()
                .min_w(px(0.0))
                .truncate()
                .pr_2()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .child(title.to_string()),
        )
        .child(icon_button(
            "titlebar-undo",
            ICON_UNDO,
            palette,
            can_undo,
            cx,
            |this, _window, cx| this.undo(cx),
        ))
        .child(icon_button(
            "titlebar-redo",
            ICON_REDO,
            palette,
            can_redo,
            cx,
            |this, _window, cx| this.redo(cx),
        ));

    let drag = div()
        .id("titlebar-drag-region")
        .flex()
        .flex_1()
        .h_full()
        .min_w(px(24.0))
        .window_control_area(WindowControlArea::Drag);

    #[cfg(not(target_os = "windows"))]
    let drag = drag
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(|this, event, window, cx| {
                this.on_titlebar_mouse_down(event, window, cx);
            }),
        )
        .on_mouse_up(
            gpui::MouseButton::Left,
            cx.listener(|this, event, window, cx| {
                this.on_titlebar_mouse_up(event, window, cx);
            }),
        );

    let mut actions = div()
        .flex()
        .flex_row()
        .items_center()
        .h_full()
        .flex_shrink_0()
        .child(icon_button(
            "titlebar-open",
            ICON_OPEN,
            palette,
            true,
            cx,
            |this, window, cx| this.open_file_dialog(window, cx),
        ));
    if has_image {
        actions = actions.child(icon_button(
            "titlebar-save",
            ICON_SAVE,
            palette,
            true,
            cx,
            |this, window, cx| this.save_image_dialog(window, cx),
        ));
    }
    actions = actions.child(icon_button(
        "titlebar-settings",
        ICON_SETTINGS,
        palette,
        true,
        cx,
        |this, _window, cx| this.open_settings(cx),
    ));

    let maximize_icon = if is_maximized {
        ICON_RESTORE
    } else {
        ICON_MAXIMIZE
    };

    div()
        .id("title-bar")
        .flex()
        .flex_row()
        .items_center()
        .flex_shrink_0()
        .w_full()
        .h(px(TITLE_BAR_HEIGHT))
        .bg(palette.panel)
        .border_b_1()
        .border_color(palette.border)
        .text_color(palette.text)
        .child(left)
        .child(drag)
        .child(actions)
        .child(control_button(
            "window-minimize",
            ICON_MINIMIZE,
            palette,
            WindowControlArea::Min,
            palette.surface,
            |_, window, _| window.minimize_window(),
        ))
        .child(control_button(
            "window-maximize",
            maximize_icon,
            palette,
            WindowControlArea::Max,
            palette.surface,
            |_, window, _| window.zoom_window(),
        ))
        .child(control_button(
            "window-close",
            ICON_CLOSE,
            palette,
            WindowControlArea::Close,
            palette.danger,
            |_, window, _| window.remove_window(),
        ))
}
