//! 主窗口列宽分配与收折状态（v0.2.7）。
//!
//! 布局自左向右为：左侧栏图标轨 → 左侧栏类别面板 → 预览列 → 对话面板。
//! 收折的列宽度归零（整列不渲染），展开/收起入口在标题栏的 `titlebar-toggle-sidebar`
//! 与 `titlebar-toggle-chat`；预览列宽度 = 窗口宽度 − 其余三列合计。

use crate::ui::sidebar::{SIDEBAR_PANEL_WIDTH, SIDEBAR_RAIL_WIDTH};

/// 窗口最小宽度（px），与 `main.rs` 的 `WINDOW_MIN_WIDTH` 一致。
pub const MIN_WINDOW_WIDTH: f32 = 1024.0;
/// 对话面板宽度（px）。
pub const CHAT_PANEL_WIDTH: f32 = 380.0;
/// 对话面板收折后再展开时使用的宽度（px）。
pub const CHAT_PANEL_REEXPAND_WIDTH: f32 = 300.0;
/// 对话面板允许的最小宽度（px）。
pub const CHAT_PANEL_MIN_WIDTH: f32 = 260.0;

/// 左侧栏图标轨宽度（px）：收折为 0.0。
pub fn sidebar_rail_width(sidebar_collapsed: bool) -> f32 {
    if sidebar_collapsed {
        0.0
    } else {
        SIDEBAR_RAIL_WIDTH
    }
}

/// 左侧栏类别面板宽度（px）：收折为 0.0。
pub fn sidebar_panel_width(sidebar_collapsed: bool) -> f32 {
    if sidebar_collapsed {
        0.0
    } else {
        SIDEBAR_PANEL_WIDTH
    }
}

/// 左侧栏两列合计宽度（px）。
pub fn left_column_width(sidebar_collapsed: bool) -> f32 {
    sidebar_rail_width(sidebar_collapsed) + sidebar_panel_width(sidebar_collapsed)
}

/// 对话面板宽度（px）：收折为 0.0。
pub fn chat_panel_width(chat_collapsed: bool) -> f32 {
    if chat_collapsed {
        0.0
    } else {
        CHAT_PANEL_WIDTH
    }
}

/// 非预览列的合计宽度（px）。
pub fn total_width(sidebar_collapsed: bool, chat_collapsed: bool) -> f32 {
    left_column_width(sidebar_collapsed) + chat_panel_width(chat_collapsed)
}

/// 最小窗口下预览列可用宽度（px）：`MIN_WINDOW_WIDTH` 减去三列合计。
pub fn min_preview_width(sidebar_collapsed: bool, chat_collapsed: bool) -> f32 {
    (MIN_WINDOW_WIDTH - total_width(sidebar_collapsed, chat_collapsed)).max(0.0)
}

/// 把对话面板宽度钳制到不小于最小宽度（非有限值回落到最小宽度）。
pub fn clamp_chat_width(width: f32) -> f32 {
    if !width.is_finite() {
        return CHAT_PANEL_MIN_WIDTH;
    }
    width.max(CHAT_PANEL_MIN_WIDTH)
}

/// 主内容行列顺序：`sidebar → preview → chat`，收折的列不包含（`preview` 恒在）。
pub fn body_columns(sidebar_collapsed: bool, chat_collapsed: bool) -> Vec<&'static str> {
    let mut columns = Vec::new();
    if !sidebar_collapsed {
        columns.push("sidebar");
    }
    columns.push("preview");
    if !chat_collapsed {
        columns.push("chat");
    }
    columns
}

/// 收折按钮的 tooltip 文案：收折时为「展开{label}」，展开时为「收起{label}」。
/// 英文开头的标签与动词之间补一个空格（如「收起 AI 助手」）。
pub fn toggle_hint(collapsed: bool, label: &str) -> String {
    let verb = if collapsed { "展开" } else { "收起" };
    if label.starts_with(|ch: char| ch.is_ascii_alphanumeric()) {
        format!("{verb} {label}")
    } else {
        format!("{verb}{label}")
    }
}
