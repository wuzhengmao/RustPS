//! 类别面板妆容页签：口红/腮红/眼影/修容/高光与双眼皮/眉毛/鼻影/发际线阴影/美瞳各一行滑块，一键妆容与重置独占一行。

use gpui::prelude::*;
use gpui::{IntoElement, div, px};

use crate::app::App;
use crate::engine::Makeup;
use crate::ui::control_row::{
    ROW_GAP, RowContext, ValueField, button_row, panel_button, slider_row,
};
use crate::ui::theme::Theme;

/// 把 0..=1 的单位值映射到滑块位置比例。
pub fn fraction_from_unit(value: f32) -> f32 {
    value.clamp(0.0, 1.0)
}

/// 把滑块位置比例映射回 0..=1 的单位值（步进 0.05）。
pub fn unit_from_fraction(fraction: f32) -> f32 {
    (fraction.clamp(0.0, 1.0) * 20.0).round() / 20.0
}

/// 格式化妆容数值文本：无符号两位小数（`0.00`）。
pub fn format_unit(value: f32) -> String {
    format!("{value:.2}")
}

/// 渲染妆容页签：十行参数 + 一行按钮。
pub fn render(
    makeup: Makeup,
    palette: &'static Theme,
    row: &RowContext,
    cx: &mut Context<App>,
) -> impl IntoElement + use<> {
    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .w_full()
        .gap(px(ROW_GAP))
        .child(slider_row(
            ValueField::MakeupLipstick,
            fraction_from_unit(makeup.lipstick),
            format_unit(makeup.lipstick),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::MakeupBlush,
            fraction_from_unit(makeup.blush),
            format_unit(makeup.blush),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::MakeupEyeshadow,
            fraction_from_unit(makeup.eyeshadow),
            format_unit(makeup.eyeshadow),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::MakeupContour,
            fraction_from_unit(makeup.contour),
            format_unit(makeup.contour),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::MakeupHighlight,
            fraction_from_unit(makeup.highlight),
            format_unit(makeup.highlight),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::MakeupDoubleEyelid,
            fraction_from_unit(makeup.double_eyelid),
            format_unit(makeup.double_eyelid),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::MakeupBrows,
            fraction_from_unit(makeup.brows),
            format_unit(makeup.brows),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::MakeupNoseShadow,
            fraction_from_unit(makeup.nose_shadow),
            format_unit(makeup.nose_shadow),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::MakeupHairlineShadow,
            fraction_from_unit(makeup.hairline_shadow),
            format_unit(makeup.hairline_shadow),
            row,
            palette,
            cx,
        ))
        .child(slider_row(
            ValueField::MakeupContacts,
            fraction_from_unit(makeup.contacts),
            format_unit(makeup.contacts),
            row,
            palette,
            cx,
        ))
        .child(
            button_row()
                .child(panel_button(
                    "makeup-preset",
                    "一键妆容",
                    palette,
                    cx,
                    App::apply_makeup_preset,
                ))
                .child(panel_button(
                    "makeup-reset",
                    "重置",
                    palette,
                    cx,
                    App::reset_makeup,
                )),
        )
}
