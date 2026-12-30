//! Theme palette shared across the UI.

use gpui::{Hsla, hsla};

/// Colours used by the RustPS interface.
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub background: Hsla,
    pub panel: Hsla,
    pub surface: Hsla,
    pub border: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    pub accent: Hsla,
    pub danger: Hsla,
}

/// Default dark theme.
pub const DARK: Theme = Theme {
    background: hsla(0.0, 0.0, 0.07, 1.0),
    panel: hsla(0.0, 0.0, 0.10, 1.0),
    surface: hsla(0.0, 0.0, 0.14, 1.0),
    border: hsla(0.0, 0.0, 0.22, 1.0),
    text: hsla(0.0, 0.0, 0.93, 1.0),
    text_muted: hsla(0.0, 0.0, 0.60, 1.0),
    accent: hsla(0.58, 0.70, 0.60, 1.0),
    danger: hsla(0.0, 0.72, 0.65, 1.0),
};
