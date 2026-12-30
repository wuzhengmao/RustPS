//! Theme palette shared across the UI.

use gpui::{Hsla, WindowAppearance, hsla};

use crate::settings::ThemeMode;

/// Colours used by the RustPS interface.
#[derive(Debug, Clone, Copy, PartialEq)]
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

/// Light theme.
pub const LIGHT: Theme = Theme {
    background: hsla(0.0, 0.0, 0.96, 1.0),
    panel: hsla(0.0, 0.0, 0.93, 1.0),
    surface: hsla(0.0, 0.0, 0.88, 1.0),
    border: hsla(0.0, 0.0, 0.80, 1.0),
    text: hsla(0.0, 0.0, 0.12, 1.0),
    text_muted: hsla(0.0, 0.0, 0.42, 1.0),
    accent: hsla(0.58, 0.70, 0.48, 1.0),
    danger: hsla(0.0, 0.72, 0.50, 1.0),
};

/// Resolve the palette for a theme mode and the system's dark/light state.
pub fn resolve(mode: ThemeMode, system_dark: bool) -> &'static Theme {
    match mode {
        ThemeMode::Light => &LIGHT,
        ThemeMode::Dark => &DARK,
        ThemeMode::System if system_dark => &DARK,
        ThemeMode::System => &LIGHT,
    }
}

/// Whether a platform window appearance corresponds to a dark theme.
pub fn is_dark_appearance(appearance: WindowAppearance) -> bool {
    matches!(
        appearance,
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}
