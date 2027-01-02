//! 类别面板变形页签：参考照片状态、参考强度滑块与选择/清除参考按钮。

use gpui::prelude::*;
use gpui::{ClickEvent, Context, IntoElement, SharedString, div, px};

use crate::app::App;
use crate::engine::MeshWarp;
use crate::ui::control_row::{
    ROW_GAP, RowContext, ValueField, button_row, panel_button, slider_row,
};
use crate::ui::face_shape_bar;
use crate::ui::theme::Theme;

/// 「选择参考照片」按钮的元素 id。
pub const MESH_WARP_LOAD_ID: &str = "mesh-warp-load";
/// 「清除参考」按钮的元素 id。
pub const MESH_WARP_CLEAR_ID: &str = "mesh-warp-clear";
/// 参考照片状态行的元素 id。
pub const MESH_WARP_STATUS_ID: &str = "mesh-warp-status";

/// 渲染变形页签：状态行、参考强度滑块与按钮行。
pub fn render(
    warp: MeshWarp,
    palette: &'static Theme,
    row: &RowContext,
    cx: &mut Context<App>,
) -> impl IntoElement + use<> {
    let status = if warp.has_reference() {
        "参考照片：已载入"
    } else {
        "参考照片：未设置"
    };
    let load_label: SharedString = "选择参考照片".into();
    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .w_full()
        .gap(px(ROW_GAP))
        .child(
            div()
                .id(MESH_WARP_STATUS_ID)
                .text_sm()
                .text_color(palette.text_muted)
                .child(status),
        )
        .child(slider_row(
            ValueField::MeshWarpStrength,
            face_shape_bar::fraction_from_unit(warp.strength),
            face_shape_bar::format_unit(warp.strength),
            row,
            palette,
            cx,
        ))
        .child(
            button_row()
                .child(
                    div()
                        .id(MESH_WARP_LOAD_ID)
                        .flex()
                        .flex_shrink_0()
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
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.open_reference_dialog(window, cx);
                        }))
                        .child(load_label),
                )
                .child(panel_button(
                    MESH_WARP_CLEAR_ID,
                    "清除参考",
                    palette,
                    cx,
                    App::clear_mesh_warp,
                )),
        )
}
