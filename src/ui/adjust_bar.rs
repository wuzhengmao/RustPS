//! 左侧类别面板：类别子页签与曝光控件（其余控件在各 bar 模块内）。

use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, Entity, IntoElement, div, px};

use crate::app::App;
use crate::engine::{EditParams, MAX_REGION_LAYERS};
use crate::recipe_store::CustomRecipeStore;
use crate::ui::background_blur_bar;
use crate::ui::beauty_bar;
use crate::ui::body_bar;
use crate::ui::control_row::{ROW_GAP, RowContext, button_row, panel_button, slider_row};
use crate::ui::curve_bar;
use crate::ui::cutout_bar;
use crate::ui::detail_bar;
use crate::ui::face_shape_bar;
use crate::ui::filter_bar;
use crate::ui::levels_bar;
use crate::ui::makeup_bar;
use crate::ui::mesh_warp_bar;
use crate::ui::recipe_bar;
use crate::ui::region_bar;
use crate::ui::sidebar::SidebarCategory;
use crate::ui::theme::Theme;
use crate::ui::text_input::TextInput;
use crate::ui::tone_bar;
use crate::ui::tooltip::{build_tooltip, tooltip_label};
use crate::ui::white_balance_bar;

pub const EXPOSURE_MIN_EV: f32 = -5.0;
pub const EXPOSURE_MAX_EV: f32 = 5.0;
pub const EXPOSURE_STEP: f32 = 0.05;

/// 调整栏页签。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdjustTab {
    Exposure,
    WhiteBalance,
    Filter,
    Levels,
    Curve,
    Detail,
    Cutout,
    Tone,
    Region,
    Beauty,
    Face,
    Body,
    Makeup,
    BackgroundBlur,
    Recipe,
    MeshWarp,
}

/// 把 EV 映射到滑块位置比例（0.0..=1.0）。
pub fn fraction_from_ev(ev: f32) -> f32 {
    ((ev - EXPOSURE_MIN_EV) / (EXPOSURE_MAX_EV - EXPOSURE_MIN_EV)).clamp(0.0, 1.0)
}

/// 把滑块位置比例（钳制到 0.0..=1.0）映射回 EV，量化到 0.05 步进并钳制到 [-5, 5]。
pub fn ev_from_fraction(fraction: f32) -> f32 {
    let fraction = fraction.clamp(0.0, 1.0);
    let raw = EXPOSURE_MIN_EV + fraction * (EXPOSURE_MAX_EV - EXPOSURE_MIN_EV);
    let stepped = (raw / EXPOSURE_STEP).round() * EXPOSURE_STEP;
    stepped.clamp(EXPOSURE_MIN_EV, EXPOSURE_MAX_EV)
}

/// 格式化曝光数值文本：`0.00 EV` / `+0.50 EV` / `-0.25 EV`。
pub fn format_ev(ev: f32) -> String {
    if ev.abs() < 0.005 {
        "0.00 EV".to_string()
    } else {
        format!("{ev:+.2} EV")
    }
}

fn tab_button(
    id: &'static str,
    label: &'static str,
    selected: bool,
    palette: &'static Theme,
    cx: &mut Context<App>,
    on_click: fn(&mut App, AdjustTab, &mut Context<App>),
    tab: AdjustTab,
) -> impl IntoElement + use<> {
    let mut button = div()
        .id(id)
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .h(px(28.0))
        .px_2()
        .rounded_md()
        .border_1()
        .text_sm()
        .cursor_pointer()
        .tooltip(build_tooltip(tooltip_label(label, None::<&str>), palette));
    if selected {
        button = button
            .bg(palette.accent)
            .border_color(palette.accent)
            .text_color(palette.background);
    } else {
        button = button
            .bg(palette.surface)
            .border_color(palette.border)
            .text_color(palette.text)
            .hover(move |style| style.border_color(palette.accent).bg(palette.panel));
    }
    button
        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
            on_click(this, tab, cx);
        }))
        .child(label)
}

fn tab_id(tab: AdjustTab) -> &'static str {
    match tab {
        AdjustTab::Exposure => "adjust-tab-exposure",
        AdjustTab::WhiteBalance => "adjust-tab-white-balance",
        AdjustTab::Filter => "adjust-tab-filter",
        AdjustTab::Levels => "adjust-tab-levels",
        AdjustTab::Curve => "adjust-tab-curve",
        AdjustTab::Detail => "adjust-tab-detail",
        AdjustTab::Cutout => "adjust-tab-cutout",
        AdjustTab::Tone => "adjust-tab-tone",
        AdjustTab::Region => "adjust-tab-region",
        AdjustTab::Beauty => "adjust-tab-beauty",
        AdjustTab::Face => "adjust-tab-face",
        AdjustTab::Body => "adjust-tab-body",
        AdjustTab::Makeup => "adjust-tab-makeup",
        AdjustTab::BackgroundBlur => "adjust-tab-background-blur",
        AdjustTab::Recipe => "adjust-tab-recipe",
        AdjustTab::MeshWarp => "adjust-tab-mesh-warp",
    }
}

fn tab_label(tab: AdjustTab) -> &'static str {
    match tab {
        AdjustTab::Exposure => "曝光",
        AdjustTab::WhiteBalance => "白平衡",
        AdjustTab::Filter => "滤镜",
        AdjustTab::Levels => "色阶",
        AdjustTab::Curve => "曲线",
        AdjustTab::Detail => "细节",
        AdjustTab::Cutout => "抠图",
        AdjustTab::Tone => "影调",
        AdjustTab::Region => "区域",
        AdjustTab::Beauty => "美颜",
        AdjustTab::Face => "脸型",
        AdjustTab::Body => "美体",
        AdjustTab::Makeup => "妆容",
        AdjustTab::BackgroundBlur => "虚化",
        AdjustTab::Recipe => "配方",
        AdjustTab::MeshWarp => "变形",
    }
}

/// 面板内纵向堆叠所有行。
fn stack(rows: Vec<AnyElement>) -> impl IntoElement {
    let mut column = div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .w_full()
        .gap(px(ROW_GAP));
    for row in rows {
        column = column.child(row);
    }
    column
}

/// 渲染左侧面板的类别内容：顶部为类别子页签，下方为可纵向滚动的单列控件。
pub fn render_panel(
    category: SidebarCategory,
    tab: AdjustTab,
    params: EditParams,
    region_index: usize,
    custom_recipes: &CustomRecipeStore,
    recipe_name_input: &Entity<TextInput>,
    row: &RowContext,
    palette: &'static Theme,
    cx: &mut Context<App>,
) -> impl IntoElement {
    let mut tabs = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .flex_shrink_0()
        .items_center()
        .w_full()
        .gap_1();
    for &candidate in category.tabs() {
        tabs = tabs.child(tab_button(
            tab_id(candidate),
            tab_label(candidate),
            candidate == tab,
            palette,
            cx,
            App::set_adjust_tab,
            candidate,
        ));
    }

    let content: AnyElement = match tab {
        AdjustTab::Exposure => exposure_content(params.exposure_ev, row, palette, cx),
        AdjustTab::WhiteBalance => {
            white_balance_bar::render(params.temperature_k, params.tint, palette, row, cx)
                .into_any_element()
        }
        AdjustTab::Filter => filter_bar::render(params.filter, palette, cx).into_any_element(),
        AdjustTab::Levels => levels_bar::render(params.levels, palette, row, cx).into_any_element(),
        AdjustTab::Curve => curve_bar::render(params.curve, palette, row, cx).into_any_element(),
        AdjustTab::Detail => detail_bar::render(params.detail, palette, row, cx).into_any_element(),
        AdjustTab::Cutout => cutout_bar::render(params.cutout, palette, row, cx).into_any_element(),
        AdjustTab::Tone => tone_bar::render(params.tone, palette, row, cx).into_any_element(),
        AdjustTab::Region => {
            let safe_index = region_index.min(MAX_REGION_LAYERS - 1);
            region_bar::render(params.regions[safe_index], safe_index, palette, row, cx)
                .into_any_element()
        }
        AdjustTab::Beauty => beauty_bar::render(params.beauty, palette, row, cx).into_any_element(),
        AdjustTab::Face => {
            face_shape_bar::render(params.face_shape, palette, row, cx).into_any_element()
        }
        AdjustTab::Body => body_bar::render(params.body, palette, row, cx).into_any_element(),
        AdjustTab::Makeup => makeup_bar::render(params.makeup, palette, row, cx).into_any_element(),
        AdjustTab::BackgroundBlur => {
            background_blur_bar::render(params.background_blur, palette, row, cx).into_any_element()
        }
        AdjustTab::Recipe => {
            recipe_bar::render(custom_recipes, recipe_name_input, palette, cx).into_any_element()
        }
        AdjustTab::MeshWarp => {
            mesh_warp_bar::render(params.mesh_warp, palette, row, cx).into_any_element()
        }
    };

    div()
        .id("adjust-panel")
        .flex()
        .flex_col()
        .w_full()
        .h_full()
        .gap(px(ROW_GAP))
        .child(tabs)
        .child(
            div()
                .id("adjust-panel-scroll")
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .overflow_y_scroll()
                .child(content),
        )
}

/// 曝光页签内容：单行曝光滑块 + 重置按钮行。
fn exposure_content(
    ev: f32,
    row: &RowContext,
    palette: &'static Theme,
    cx: &mut Context<App>,
) -> gpui::AnyElement {
    stack(vec![
        slider_row(
            crate::ui::control_row::ValueField::Exposure,
            fraction_from_ev(ev),
            format_ev(ev),
            row,
            palette,
            cx,
        )
        .into_any_element(),
        button_row()
            .child(
                panel_button("exposure-reset", "重置", palette, cx, App::reset_exposure)
                    .into_any_element(),
            )
            .into_any_element(),
    ])
    .into_any_element()
}
