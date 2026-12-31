//! 类别面板区域页签：图层/形状按钮行、启停/反选/清除按钮行、曝光与羽化各一行滑块。

use gpui::prelude::*;
use gpui::{IntoElement, div, px};

use crate::app::App;
use crate::engine::{
    MAX_REGION_FEATHER, REGION_EXPOSURE_MAX, REGION_EXPOSURE_MIN, RegionLayer, RegionShape,
};
use crate::ui::control_row::{
    ROW_GAP, RowContext, ValueField, button_row, panel_button_selectable, slider_row,
};
use crate::ui::theme::Theme;

const ROW_BUTTON_WIDTH: f32 = 32.0;

/// 把区域曝光映射到滑块位置比例（0.0..=1.0）。
pub fn fraction_from_region_exposure(ev: f32) -> f32 {
    ((ev - REGION_EXPOSURE_MIN) / (REGION_EXPOSURE_MAX - REGION_EXPOSURE_MIN)).clamp(0.0, 1.0)
}

/// 把滑块位置比例（钳制到 0.0..=1.0）映射回区域曝光，量化到 0.05 步进并钳制到 [-5, 5]。
pub fn region_exposure_from_fraction(fraction: f32) -> f32 {
    let fraction = fraction.clamp(0.0, 1.0);
    let raw = REGION_EXPOSURE_MIN + fraction * (REGION_EXPOSURE_MAX - REGION_EXPOSURE_MIN);
    ((raw * 20.0).round() / 20.0).clamp(REGION_EXPOSURE_MIN, REGION_EXPOSURE_MAX)
}

/// 格式化区域曝光文本：`0.00` / `+0.50` / `-0.25`。
pub fn format_region_exposure(ev: f32) -> String {
    if ev.abs() < 0.005 {
        "0.00".to_string()
    } else {
        format!("{ev:+.2}")
    }
}

/// 把区域羽化映射到滑块位置比例（0..=50 → 0..=1）。
pub fn fraction_from_region_feather(feather: f32) -> f32 {
    (feather / MAX_REGION_FEATHER).clamp(0.0, 1.0)
}

/// 把滑块位置比例映射回区域羽化（取整并钳制到 0..=50）。
pub fn region_feather_from_fraction(fraction: f32) -> f32 {
    (fraction.clamp(0.0, 1.0) * MAX_REGION_FEATHER)
        .round()
        .clamp(0.0, MAX_REGION_FEATHER)
}

/// 格式化区域羽化文本（整数）。
pub fn format_region_feather(feather: f32) -> String {
    format!("{feather:.0}")
}

const LAYER_IDS: [&str; 4] = [
    "region-layer-0",
    "region-layer-1",
    "region-layer-2",
    "region-layer-3",
];
const LAYER_LABELS: [&str; 4] = ["1", "2", "3", "4"];

fn shape_button_id(shape: RegionShape) -> &'static str {
    match shape {
        RegionShape::Rect => "region-shape-rect",
        RegionShape::Ellipse => "region-shape-ellipse",
    }
}

fn shape_button_label(shape: RegionShape) -> &'static str {
    match shape {
        RegionShape::Rect => "矩",
        RegionShape::Ellipse => "椭",
    }
}

/// 渲染区域页签：两行按钮 + 曝光一行 + 羽化一行。
pub fn render(
    layer: RegionLayer,
    index: usize,
    palette: &'static Theme,
    row: &RowContext,
    cx: &mut Context<App>,
) -> impl IntoElement + use<> {
    let mut layer_row = button_row();
    for (slot, label_text) in LAYER_LABELS.iter().enumerate() {
        layer_row = layer_row.child(panel_button_selectable(
            LAYER_IDS[slot],
            label_text,
            slot == index,
            Some(ROW_BUTTON_WIDTH),
            palette,
            cx,
            move |this, cx| this.set_region_index(slot, cx),
        ));
    }
    for shape in RegionShape::ALL {
        layer_row = layer_row.child(panel_button_selectable(
            shape_button_id(shape),
            shape_button_label(shape),
            layer.shape == shape,
            Some(ROW_BUTTON_WIDTH),
            palette,
            cx,
            move |this, cx| this.set_region_shape(shape, cx),
        ));
    }

    let toggle_label = if layer.enabled { "停用" } else { "启用" };
    let toggle_row = button_row()
        .child(panel_button_selectable(
            "region-toggle",
            toggle_label,
            false,
            None,
            palette,
            cx,
            |this, cx| this.toggle_region_enabled(cx),
        ))
        .child(panel_button_selectable(
            "region-invert",
            "反选",
            layer.invert,
            None,
            palette,
            cx,
            |this, cx| this.toggle_region_invert(cx),
        ))
        .child(panel_button_selectable(
            "region-clear",
            "清除",
            false,
            None,
            palette,
            cx,
            |this, cx| this.clear_regions(cx),
        ));

    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .w_full()
        .gap(px(ROW_GAP))
        .child(layer_row)
        .child(toggle_row)
        .child(slider_row(
            ValueField::RegionExposure,
            fraction_from_region_exposure(layer.exposure_ev),
            format_region_exposure(layer.exposure_ev),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::RegionFeather,
            fraction_from_region_feather(layer.feather),
            format_region_feather(layer.feather),
            row,
            palette,
            cx,
        ))
}
