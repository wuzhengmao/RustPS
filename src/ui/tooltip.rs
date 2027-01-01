//! 悬浮提示（tooltip）：文案组装、跨平台快捷键写法与浮层视图。

use gpui::prelude::*;
use gpui::{AnyView, App, Context, IntoElement, SharedString, Window, div};

use crate::ui::theme::Theme;

/// 撤销的规范快捷键文案（macOS 上由 `shortcut_text` 转换为 `⌘`）。
pub const SHORTCUT_UNDO: &str = "Ctrl+Z";
/// 重做的规范快捷键文案。
pub const SHORTCUT_REDO: &str = "Ctrl+Y";
/// 打开图片的规范快捷键文案。
pub const SHORTCUT_OPEN: &str = "Ctrl+O";
/// 保存图片的规范快捷键文案。
pub const SHORTCUT_SAVE: &str = "Ctrl+S";
/// 文本框上下文菜单：剪切。
pub const SHORTCUT_CUT: &str = "Ctrl+X";
/// 文本框上下文菜单：复制。
pub const SHORTCUT_COPY: &str = "Ctrl+C";
/// 文本框上下文菜单：粘贴。
pub const SHORTCUT_PASTE: &str = "Ctrl+V";
/// 文本框上下文菜单：全选。
pub const SHORTCUT_SELECT_ALL: &str = "Ctrl+A";
/// 放大预览的规范快捷键文案。
pub const SHORTCUT_ZOOM_IN: &str = "Ctrl+=";
/// 缩小预览的规范快捷键文案。
pub const SHORTCUT_ZOOM_OUT: &str = "Ctrl+-";
/// 适应窗口的规范快捷键文案。
pub const SHORTCUT_ZOOM_FIT: &str = "Ctrl+0";
/// 实际大小的规范快捷键文案。
pub const SHORTCUT_ZOOM_ACTUAL: &str = "Ctrl+1";

/// 组装 tooltip 文案：有快捷键时附加括号，如 `撤销 (Ctrl+Z)`。
pub fn tooltip_label(label: &str, shortcut: Option<&str>) -> String {
    match shortcut {
        Some(shortcut) if !shortcut.is_empty() => format!("{label} ({shortcut})"),
        _ => label.to_string(),
    }
}

/// 把规范快捷键文案转成当前平台的写法：macOS 下前缀 `Ctrl+` 换成 `⌘`。
pub fn shortcut_text(canonical: &str) -> String {
    #[cfg(target_os = "macos")]
    {
        if let Some(rest) = canonical.strip_prefix("Ctrl+") {
            return format!("⌘{rest}");
        }
    }
    canonical.to_string()
}

/// 带快捷键的 tooltip 文案：先按平台转换快捷键写法再拼接。
pub fn tooltip_text(label: &str, canonical_shortcut: Option<&str>) -> String {
    let shortcut = canonical_shortcut.map(shortcut_text);
    tooltip_label(label, shortcut.as_deref())
}

/// 自绘 tooltip 浮层视图。
pub struct AppTooltip {
    text: SharedString,
    palette: &'static Theme,
}

impl Render for AppTooltip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let palette = self.palette;
        div()
            .absolute()
            .px_2()
            .py_1()
            .rounded_md()
            .text_xs()
            .whitespace_nowrap()
            .bg(palette.panel)
            .border_1()
            .border_color(palette.border)
            .text_color(palette.text)
            .shadow_lg()
            .child(self.text.clone())
    }
}

/// 构造 tooltip 浮层：深色/浅色跟随当前调色板。
pub fn build_tooltip(
    text: impl Into<SharedString>,
    palette: &'static Theme,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |_window, cx| {
        cx.new(|_| AppTooltip {
            text: text.clone(),
            palette,
        })
        .into()
    }
}
