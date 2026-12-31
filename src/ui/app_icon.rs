//! 内嵌应用图标：解码 PNG 供窗口图标使用，并以 18px 圆角图像显示在标题栏。

use gpui::prelude::*;
use gpui::{Image, ImageFormat, IntoElement, img, px};
use image::RgbaImage;

/// 内嵌的 256×256 RGBA 应用图标 PNG。
pub const APP_ICON_PNG: &[u8] = include_bytes!("../../assets/icon.png");

/// 解码内嵌 PNG 为 RGBA8 图像。
pub fn app_icon_rgba() -> RgbaImage {
    let image = image::load_from_memory(APP_ICON_PNG).expect("内嵌应用图标 PNG 应可解码");
    image.to_rgba8()
}

/// 主窗口图标（256×256 RGBA）。
pub fn window_icon() -> std::sync::Arc<RgbaImage> {
    std::sync::Arc::new(app_icon_rgba())
}

/// 渲染指定边长的圆角应用图标。
pub fn render(size: f32) -> impl IntoElement {
    let image = std::sync::Arc::new(Image::from_bytes(
        ImageFormat::Png,
        APP_ICON_PNG.to_vec(),
    ));
    img(image)
        .flex_shrink_0()
        .size(px(size))
        .rounded(px(size * 0.1875))
}
