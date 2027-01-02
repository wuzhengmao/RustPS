//! 左侧分类栏：图标轨道与类别面板。

use gpui::prelude::*;
use gpui::{ClickEvent, Context, Hsla, IntoElement, div, px, svg};

use crate::app::App;
use crate::ui::adjust_bar::AdjustTab;
use crate::ui::theme::Theme;

/// 图标轨道宽度（px）。
pub const SIDEBAR_RAIL_WIDTH: f32 = 68.0;
/// 类别面板宽度（px）。
pub const SIDEBAR_PANEL_WIDTH: f32 = 340.0;
/// 轨道内单个类别按钮高度（px）。
const SIDEBAR_ITEM_HEIGHT: f32 = 60.0;

/// 左侧栏分类。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarCategory {
    Basic,
    Color,
    Detail,
    Portrait,
    Region,
    Repair,
    Crop,
}

const BASIC_TABS: &[AdjustTab] = &[
    AdjustTab::Exposure,
    AdjustTab::WhiteBalance,
    AdjustTab::Tone,
];
const COLOR_TABS: &[AdjustTab] = &[AdjustTab::Filter, AdjustTab::Levels, AdjustTab::Curve];
const DETAIL_TABS: &[AdjustTab] = &[AdjustTab::Detail];
const PORTRAIT_TABS: &[AdjustTab] = &[
    AdjustTab::Cutout,
    AdjustTab::Beauty,
    AdjustTab::Face,
    AdjustTab::Body,
    AdjustTab::Makeup,
    AdjustTab::BackgroundBlur,
    AdjustTab::Recipe,
    AdjustTab::MeshWarp,
];

const ICON_BASIC: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20"><path d="M3 5h14M3 10h14M3 15h14" fill="none" stroke="#000" stroke-width="1.5" stroke-linecap="round"/><circle cx="7" cy="5" r="2.2" fill="none" stroke="#000" stroke-width="1.5"/><circle cx="13" cy="10" r="2.2" fill="none" stroke="#000" stroke-width="1.5"/><circle cx="8.5" cy="15" r="2.2" fill="none" stroke="#000" stroke-width="1.5"/></svg>"##;

const ICON_COLOR: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20"><path d="M10 3.2c2.8 3.1 4.6 5.4 4.6 7.9a4.6 4.6 0 0 1-9.2 0c0-2.5 1.8-4.8 4.6-7.9z" fill="none" stroke="#000" stroke-width="1.5" stroke-linejoin="round"/><path d="M8 12.5a2 2 0 0 0 2 2" fill="none" stroke="#000" stroke-width="1.3" stroke-linecap="round"/></svg>"##;

const ICON_DETAIL: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20"><circle cx="8.5" cy="8.5" r="4.8" fill="none" stroke="#000" stroke-width="1.5"/><path d="M12.2 12.2l4.3 4.3" fill="none" stroke="#000" stroke-width="1.5" stroke-linecap="round"/></svg>"##;

const ICON_PORTRAIT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20"><circle cx="10" cy="7" r="3.2" fill="none" stroke="#000" stroke-width="1.5"/><path d="M4.2 16.5c0-3 2.6-5 5.8-5s5.8 2 5.8 5" fill="none" stroke="#000" stroke-width="1.5" stroke-linecap="round"/></svg>"##;

const ICON_REGION: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20"><rect x="3.2" y="3.2" width="13.6" height="13.6" rx="1.5" fill="none" stroke="#000" stroke-width="1.5" stroke-dasharray="3 2.4"/></svg>"##;

const ICON_REPAIR: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20"><rect x="3.2" y="3.2" width="13.6" height="13.6" rx="3" fill="none" stroke="#000" stroke-width="1.5"/><path d="M10 6.8v6.4M6.8 10h6.4" fill="none" stroke="#000" stroke-width="1.5" stroke-linecap="round"/></svg>"##;

const ICON_CROP: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20"><path d="M6.5 3v10.5H17M3 6.5h10.5V17" fill="none" stroke="#000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>"##;

impl SidebarCategory {
    /// 分类顺序。
    pub const ALL: [SidebarCategory; 7] = [
        SidebarCategory::Basic,
        SidebarCategory::Color,
        SidebarCategory::Detail,
        SidebarCategory::Portrait,
        SidebarCategory::Region,
        SidebarCategory::Repair,
        SidebarCategory::Crop,
    ];

    /// 稳定英文标识。
    pub fn id(&self) -> &'static str {
        match self {
            SidebarCategory::Basic => "basic",
            SidebarCategory::Color => "color",
            SidebarCategory::Detail => "detail",
            SidebarCategory::Portrait => "portrait",
            SidebarCategory::Region => "region",
            SidebarCategory::Repair => "repair",
            SidebarCategory::Crop => "crop",
        }
    }

    /// 界面显示名。
    pub fn label(&self) -> &'static str {
        match self {
            SidebarCategory::Basic => "基础",
            SidebarCategory::Color => "调色",
            SidebarCategory::Detail => "细节",
            SidebarCategory::Portrait => "人像",
            SidebarCategory::Region => "区域",
            SidebarCategory::Repair => "修复",
            SidebarCategory::Crop => "裁剪",
        }
    }

    /// 类别面板内的子页签列表。
    pub fn tabs(self) -> &'static [AdjustTab] {
        match self {
            SidebarCategory::Basic => BASIC_TABS,
            SidebarCategory::Color => COLOR_TABS,
            SidebarCategory::Detail => DETAIL_TABS,
            SidebarCategory::Portrait => PORTRAIT_TABS,
            SidebarCategory::Region | SidebarCategory::Repair | SidebarCategory::Crop => &[],
        }
    }

    /// 类别默认子页签。
    pub fn default_tab(self) -> Option<AdjustTab> {
        self.tabs().first().copied()
    }
}

/// 子页签所属的分类。
pub fn category_for_tab(tab: AdjustTab) -> SidebarCategory {
    match tab {
        AdjustTab::Exposure | AdjustTab::WhiteBalance | AdjustTab::Tone => SidebarCategory::Basic,
        AdjustTab::Filter | AdjustTab::Levels | AdjustTab::Curve => SidebarCategory::Color,
        AdjustTab::Detail => SidebarCategory::Detail,
        AdjustTab::Cutout
        | AdjustTab::Beauty
        | AdjustTab::Face
        | AdjustTab::Body
        | AdjustTab::Makeup
        | AdjustTab::BackgroundBlur
        | AdjustTab::Recipe
        | AdjustTab::MeshWarp => SidebarCategory::Portrait,
        AdjustTab::Region => SidebarCategory::Region,
    }
}

/// 分类按钮元素 id：`sidebar-cat-{id}`。
pub fn category_button_id(category: SidebarCategory) -> String {
    format!("sidebar-cat-{}", category.id())
}

fn icon_data(category: SidebarCategory) -> &'static str {
    match category {
        SidebarCategory::Basic => ICON_BASIC,
        SidebarCategory::Color => ICON_COLOR,
        SidebarCategory::Detail => ICON_DETAIL,
        SidebarCategory::Portrait => ICON_PORTRAIT,
        SidebarCategory::Region => ICON_REGION,
        SidebarCategory::Repair => ICON_REPAIR,
        SidebarCategory::Crop => ICON_CROP,
    }
}

fn icon(data: &'static str, size: f32, color: Hsla) -> impl IntoElement {
    svg()
        .data(data.as_bytes())
        .flex_shrink_0()
        .size(px(size))
        .text_color(color)
}

fn category_button(
    category: SidebarCategory,
    selected: bool,
    palette: &'static Theme,
    cx: &mut Context<App>,
) -> impl IntoElement {
    let mut button = div()
        .id(category_button_id(category))
        .relative()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .gap_1()
        .w(px(SIDEBAR_RAIL_WIDTH))
        .h(px(SIDEBAR_ITEM_HEIGHT))
        .cursor_pointer();
    let icon_color = if selected {
        button = button.bg(palette.surface).text_color(palette.accent).child(
            div()
                .absolute()
                .left_0()
                .top_0()
                .w(px(2.0))
                .h_full()
                .bg(palette.accent),
        );
        palette.accent
    } else {
        button = button
            .text_color(palette.text)
            .hover(move |style| style.bg(palette.surface).text_color(palette.accent));
        palette.text
    };
    button
        .tooltip(crate::ui::tooltip::build_tooltip(
            category.label().to_string(),
            palette,
        ))
        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
            this.select_sidebar_category(category, cx);
        }))
        .child(icon(icon_data(category), 20.0, icon_color))
        .child(div().text_xs().child(category.label()))
}

/// 渲染左侧图标分类轨道。
pub fn render_rail(
    active: SidebarCategory,
    palette: &'static Theme,
    cx: &mut Context<App>,
) -> impl IntoElement {
    let mut rail = div()
        .id("sidebar-rail")
        .flex()
        .flex_col()
        .flex_shrink_0()
        .w(px(SIDEBAR_RAIL_WIDTH))
        .h_full()
        .bg(palette.panel)
        .border_r_1()
        .border_color(palette.border);
    for category in SidebarCategory::ALL {
        rail = rail.child(category_button(category, category == active, palette, cx));
    }
    rail
}

/// 渲染 340px 类别面板容器。
pub fn panel(content: impl IntoElement, palette: &'static Theme) -> impl IntoElement {
    div()
        .id("sidebar-panel")
        .flex()
        .flex_col()
        .flex_shrink_0()
        .w(px(SIDEBAR_PANEL_WIDTH))
        .h_full()
        .p_3()
        .gap_2()
        .bg(palette.panel)
        .border_r_1()
        .border_color(palette.border)
        .overflow_hidden()
        .child(content)
}
