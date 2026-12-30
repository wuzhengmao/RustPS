//! Bottom status bar: current image path, dimensions and zoom level.

use gpui::prelude::*;
use gpui::{IntoElement, div, px};

use crate::engine::ImageDocument;
use crate::ui::theme;

/// Render the status bar shown along the bottom of the window.
pub fn render(document: Option<&ImageDocument>, zoom: f32, error: Option<&str>) -> impl IntoElement {
    let left = match (error, document) {
        (Some(error), _) => div()
            .text_color(theme::DARK.danger)
            .child(error.to_string()),
        (None, Some(document)) => {
            let path = document
                .path
                .as_ref()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| document.name.clone());
            div().text_color(theme::DARK.text).child(path)
        }
        (None, None) => div()
            .text_color(theme::DARK.text_muted)
            .child("No image loaded"),
    };

    let info = match document {
        Some(document) => format!(
            "{} × {} px   Zoom {:.0}%",
            document.width(),
            document.height(),
            zoom * 100.0
        ),
        None => "Zoom —".to_string(),
    };

    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .w_full()
        .h(px(24.0))
        .px_3()
        .gap_4()
        .bg(theme::DARK.panel)
        .border_t_1()
        .border_color(theme::DARK.border)
        .text_xs()
        .text_color(theme::DARK.text_muted)
        .child(div().flex_1().min_w(px(0.0)).truncate().child(left))
        .child(div().flex_shrink_0().child(info))
}
