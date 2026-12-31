//! 预览区底部调整栏：页签切换与曝光/白平衡控件。

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, ClickEvent, Context, FontFeatures, Hsla, IntoElement, MouseButton,
    MouseDownEvent, Pixels, canvas, div, px,
};

use crate::app::App;
use crate::engine::levels::Levels;
use crate::engine::{
    Curve, Cutout, Detail, FaceShape, FilterPreset, MAX_REGION_LAYERS, RegionLayer, SkinBeauty,
    ToneMapping,
};
use crate::ui::beauty_bar;
use crate::ui::curve_bar;
use crate::ui::cutout_bar;
use crate::ui::detail_bar;
use crate::ui::face_shape_bar;
use crate::ui::filter_bar;
use crate::ui::levels_bar;
use crate::ui::region_bar;
use crate::ui::sidebar::{SidebarCategory, category_for_tab};
use crate::ui::theme::Theme;
use crate::ui::tone_bar;
use crate::ui::white_balance_bar;

pub const EXPOSURE_MIN_EV: f32 = -5.0;
pub const EXPOSURE_MAX_EV: f32 = 5.0;
pub const EXPOSURE_STEP: f32 = 0.05;

/// 调整栏高度（px）。
pub const ADJUST_BAR_HEIGHT: f32 = 48.0;
/// 色阶页签两行布局时的调整栏高度（px）。
pub const LEVELS_BAR_HEIGHT: f32 = 84.0;
/// 曲线页签两行布局时的调整栏高度（px）。
pub const CURVE_BAR_HEIGHT: f32 = 84.0;
/// 抠图页签两行布局时的调整栏高度（px）。
pub const CUTOUT_BAR_HEIGHT: f32 = 84.0;
/// 影调页签两行布局时的调整栏高度（px）。
pub const TONE_BAR_HEIGHT: f32 = 84.0;
/// 区域页签三行布局时的调整栏高度（px）。
pub const REGION_BAR_HEIGHT: f32 = 112.0;

const SLIDER_WIDTH: f32 = 144.0;
const SLIDER_HEIGHT: f32 = 24.0;
const TRACK_WIDTH: f32 = 124.0;
const TRACK_HEIGHT: f32 = 4.0;
const HANDLE_SIZE: f32 = 12.0;
const HANDLE_HOVER_SIZE: f32 = 14.0;
const PANEL_VALUE_WIDTH: f32 = 60.0;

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

/// 把窗口坐标中的鼠标 x 换算为滑块对应的 EV（供点击与拖动使用）。
pub(crate) fn ev_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    let track_left = bounds.origin.x.as_f32() + (bounds.size.width.as_f32() - TRACK_WIDTH) / 2.0;
    let fraction = (mouse_x.as_f32() - track_left) / TRACK_WIDTH;
    ev_from_fraction(fraction)
}

fn bounds_probe(slot: Rc<Cell<Bounds<Pixels>>>) -> impl IntoElement {
    canvas(
        move |bounds, _window, _app| slot.set(bounds),
        |_bounds, _state, _window, _app| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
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
        .cursor_pointer();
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

fn exposure_content(
    ev: f32,
    palette: &'static Theme,
    slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    cx: &mut Context<App>,
) -> impl IntoElement {
    let fraction = fraction_from_ev(ev);
    let filled_width = TRACK_WIDTH * fraction;
    let handle_left = TRACK_WIDTH * fraction - HANDLE_SIZE / 2.0;
    let handle_hover_left = TRACK_WIDTH * fraction - HANDLE_HOVER_SIZE / 2.0;
    let handle_top = (TRACK_HEIGHT - HANDLE_SIZE) / 2.0;
    let handle_hover_top = (TRACK_HEIGHT - HANDLE_HOVER_SIZE) / 2.0;
    let handle_hover_color = Hsla {
        l: (palette.accent.l + 0.12).min(1.0),
        ..palette.accent
    };

    let label = div()
        .flex_shrink_0()
        .text_sm()
        .text_color(palette.text_muted)
        .child("曝光");

    let track = div()
        .relative()
        .w(px(TRACK_WIDTH))
        .h(px(TRACK_HEIGHT))
        .rounded_full()
        .bg(palette.surface)
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .h_full()
                .w(px(filled_width))
                .rounded_full()
                .bg(palette.accent),
        )
        .child(
            div()
                .absolute()
                .top(px(handle_top))
                .left(px(handle_left))
                .w(px(HANDLE_SIZE))
                .h(px(HANDLE_SIZE))
                .rounded_full()
                .bg(palette.text)
                .group_hover("exposure-slider", move |style| {
                    style
                        .bg(handle_hover_color)
                        .w(px(HANDLE_HOVER_SIZE))
                        .h(px(HANDLE_HOVER_SIZE))
                        .left(px(handle_hover_left))
                        .top(px(handle_hover_top))
                }),
        );

    let slider = div()
        .id("exposure-slider")
        .group("exposure-slider")
        .relative()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .w(px(SLIDER_WIDTH))
        .h(px(SLIDER_HEIGHT))
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, event: &MouseDownEvent, _window, cx| {
                this.on_exposure_slider_mouse_down(event, cx);
            }),
        )
        .child(bounds_probe(slider_bounds))
        .child(track);

    let tabular_numbers = FontFeatures(Arc::new(vec![("tnum".to_string(), 1)]));
    let value = div()
        .flex_shrink_0()
        .w(px(PANEL_VALUE_WIDTH))
        .text_sm()
        .font_features(tabular_numbers)
        .whitespace_nowrap()
        .text_color(palette.text)
        .child(format_ev(ev));

    let reset = div()
        .id("exposure-reset")
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .h(px(28.0))
        .px_2()
        .rounded_md()
        .border_1()
        .border_color(palette.border)
        .bg(palette.surface)
        .text_sm()
        .text_color(palette.text)
        .cursor_pointer()
        .hover(move |style| style.border_color(palette.accent).bg(palette.panel))
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.reset_exposure(cx);
        }))
        .child("重置");

    div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_2()
        .child(label)
        .child(slider)
        .child(value)
        .child(reset)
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
    }
}

/// 把横向超宽的内容放进可横向滚动的容器，保证不溢出 340px 面板。
fn scrollable_row(id: &'static str, content: impl IntoElement) -> impl IntoElement {
    div()
        .id(id)
        .w_full()
        .overflow_x_scroll()
        .child(div().flex().flex_row().flex_shrink_0().child(content))
}

/// 渲染左侧面板的类别内容：顶部为类别子页签，下方为对应控件。
#[allow(clippy::too_many_arguments)]
pub fn render_panel(
    category: SidebarCategory,
    tab: AdjustTab,
    ev: f32,
    temperature_k: f32,
    tint: f32,
    filter: FilterPreset,
    levels: Levels,
    curve: Curve,
    detail: Detail,
    cutout: Cutout,
    tone: ToneMapping,
    regions: [RegionLayer; MAX_REGION_LAYERS],
    region_index: usize,
    beauty: SkinBeauty,
    beauty_smooth_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    beauty_whiten_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    beauty_tone_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    beauty_blemish_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    face_shape: FaceShape,
    face_slim_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    face_eyes_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    face_nose_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    face_chin_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    palette: &'static Theme,
    slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    temperature_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    tint_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    levels_black_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    levels_white_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    levels_gamma_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    curve_shadows_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    curve_midtones_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    curve_highlights_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    detail_sharpen_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    detail_denoise_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    cutout_tolerance_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    cutout_feather_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    tone_shadows_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    tone_highlights_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    region_exposure_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    region_feather_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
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
        AdjustTab::Exposure => exposure_content(ev, palette, slider_bounds, cx).into_any_element(),
        AdjustTab::WhiteBalance => scrollable_row(
            "adjust-scroll-white-balance",
            white_balance_bar::render(
                temperature_k,
                tint,
                palette,
                temperature_slider_bounds,
                tint_slider_bounds,
                cx,
            ),
        )
        .into_any_element(),
        AdjustTab::Filter => scrollable_row(
            "adjust-scroll-filter",
            filter_bar::render(filter, palette, cx),
        )
        .into_any_element(),
        AdjustTab::Levels => scrollable_row(
            "adjust-scroll-levels",
            levels_bar::render(
                levels,
                palette,
                levels_black_slider_bounds,
                levels_white_slider_bounds,
                levels_gamma_slider_bounds,
                cx,
            ),
        )
        .into_any_element(),
        AdjustTab::Curve => scrollable_row(
            "adjust-scroll-curve",
            curve_bar::render(
                curve,
                palette,
                curve_shadows_slider_bounds,
                curve_midtones_slider_bounds,
                curve_highlights_slider_bounds,
                cx,
            ),
        )
        .into_any_element(),
        AdjustTab::Detail => scrollable_row(
            "adjust-scroll-detail",
            detail_bar::render(
                detail,
                palette,
                detail_sharpen_slider_bounds,
                detail_denoise_slider_bounds,
                cx,
            ),
        )
        .into_any_element(),
        AdjustTab::Cutout => scrollable_row(
            "adjust-scroll-cutout",
            cutout_bar::render(
                cutout,
                palette,
                cutout_tolerance_slider_bounds,
                cutout_feather_slider_bounds,
                cx,
            ),
        )
        .into_any_element(),
        AdjustTab::Tone => scrollable_row(
            "adjust-scroll-tone",
            tone_bar::render(
                tone,
                palette,
                tone_shadows_slider_bounds,
                tone_highlights_slider_bounds,
                cx,
            ),
        )
        .into_any_element(),
        AdjustTab::Region => {
            let safe_index = region_index.min(MAX_REGION_LAYERS - 1);
            scrollable_row(
                "adjust-scroll-region",
                region_bar::render(
                    regions[safe_index],
                    safe_index,
                    palette,
                    region_exposure_slider_bounds,
                    region_feather_slider_bounds,
                    cx,
                ),
            )
            .into_any_element()
        }
        AdjustTab::Beauty => scrollable_row(
            "adjust-scroll-beauty",
            beauty_bar::render(
                beauty,
                palette,
                beauty_smooth_slider_bounds,
                beauty_whiten_slider_bounds,
                beauty_tone_slider_bounds,
                beauty_blemish_slider_bounds,
                cx,
            ),
        )
        .into_any_element(),
        AdjustTab::Face => scrollable_row(
            "adjust-scroll-face",
            face_shape_bar::render(
                face_shape,
                palette,
                face_slim_slider_bounds,
                face_eyes_slider_bounds,
                face_nose_slider_bounds,
                face_chin_slider_bounds,
                cx,
            ),
        )
        .into_any_element(),
    };

    div()
        .id("adjust-panel")
        .flex()
        .flex_col()
        .w_full()
        .gap_2()
        .child(tabs)
        .child(content)
}

/// 兼容旧调用：等价于按页签所属分类渲染面板。
#[allow(clippy::too_many_arguments)]
pub fn render(
    ev: f32,
    tab: AdjustTab,
    temperature_k: f32,
    tint: f32,
    filter: FilterPreset,
    levels: Levels,
    curve: Curve,
    detail: Detail,
    cutout: Cutout,
    tone: ToneMapping,
    regions: [RegionLayer; MAX_REGION_LAYERS],
    region_index: usize,
    beauty: SkinBeauty,
    beauty_smooth_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    beauty_whiten_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    beauty_tone_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    beauty_blemish_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    face_shape: FaceShape,
    face_slim_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    face_eyes_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    face_nose_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    face_chin_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    palette: &'static Theme,
    slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    temperature_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    tint_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    levels_black_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    levels_white_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    levels_gamma_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    curve_shadows_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    curve_midtones_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    curve_highlights_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    detail_sharpen_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    detail_denoise_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    cutout_tolerance_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    cutout_feather_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    tone_shadows_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    tone_highlights_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    region_exposure_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    region_feather_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    cx: &mut Context<App>,
) -> impl IntoElement {
    render_panel(
        category_for_tab(tab),
        tab,
        ev,
        temperature_k,
        tint,
        filter,
        levels,
        curve,
        detail,
        cutout,
        tone,
        regions,
        region_index,
        beauty,
        beauty_smooth_slider_bounds,
        beauty_whiten_slider_bounds,
        beauty_tone_slider_bounds,
        beauty_blemish_slider_bounds,
        face_shape,
        face_slim_slider_bounds,
        face_eyes_slider_bounds,
        face_nose_slider_bounds,
        face_chin_slider_bounds,
        palette,
        slider_bounds,
        temperature_slider_bounds,
        tint_slider_bounds,
        levels_black_slider_bounds,
        levels_white_slider_bounds,
        levels_gamma_slider_bounds,
        curve_shadows_slider_bounds,
        curve_midtones_slider_bounds,
        curve_highlights_slider_bounds,
        detail_sharpen_slider_bounds,
        detail_denoise_slider_bounds,
        cutout_tolerance_slider_bounds,
        cutout_feather_slider_bounds,
        tone_shadows_slider_bounds,
        tone_highlights_slider_bounds,
        region_exposure_slider_bounds,
        region_feather_slider_bounds,
        cx,
    )
}
