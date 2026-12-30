//! 裁剪选区数学（坐标换算、比例约束）与画布选区遮罩渲染。

use gpui::prelude::*;
use gpui::{IntoElement, div, hsla, px};

use crate::engine::Crop;
use crate::ui::theme::Theme;

/// 裁剪比例选项。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CropRatio {
    Free,
    Square,
    FourThree,
    SixteenNine,
    ThreeTwo,
}

impl CropRatio {
    pub const ALL: [CropRatio; 5] = [
        CropRatio::Free,
        CropRatio::Square,
        CropRatio::FourThree,
        CropRatio::SixteenNine,
        CropRatio::ThreeTwo,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CropRatio::Free => "自由",
            CropRatio::Square => "1:1",
            CropRatio::FourThree => "4:3",
            CropRatio::SixteenNine => "16:9",
            CropRatio::ThreeTwo => "3:2",
        }
    }

    pub fn aspect(self) -> Option<f32> {
        match self {
            CropRatio::Free => None,
            CropRatio::Square => Some(1.0),
            CropRatio::FourThree => Some(4.0 / 3.0),
            CropRatio::SixteenNine => Some(16.0 / 9.0),
            CropRatio::ThreeTwo => Some(1.5),
        }
    }
}

/// 由视口矩形、平移和缩放算出图像的屏幕显示矩形 `(left, top, display_width, display_height)`。
pub fn image_rect(
    viewport: (f32, f32, f32, f32),
    pan: (f32, f32),
    zoom: f32,
    image_size: (u32, u32),
) -> (f32, f32, f32, f32) {
    let (vx, vy, vw, vh) = viewport;
    let display_width = image_size.0 as f32 * zoom;
    let display_height = image_size.1 as f32 * zoom;
    let left = vx + (vw - display_width) / 2.0 + pan.0;
    let top = vy + (vh - display_height) / 2.0 + pan.1;
    (left, top, display_width, display_height)
}

/// 把窗口坐标映射到图像像素坐标，并钳制到图像范围内。
pub fn screen_to_image(
    screen: (f32, f32),
    image_rect: (f32, f32, f32, f32),
    image_size: (u32, u32),
) -> (f32, f32) {
    let (left, top, width, _height) = image_rect;
    if image_size.0 == 0 || image_size.1 == 0 || width <= 0.0 {
        return (0.0, 0.0);
    }
    let zoom = width / image_size.0 as f32;
    if zoom <= 0.0 {
        return (0.0, 0.0);
    }
    let ix = ((screen.0 - left) / zoom).clamp(0.0, image_size.0 as f32);
    let iy = ((screen.1 - top) / zoom).clamp(0.0, image_size.1 as f32);
    (ix, iy)
}

/// 把画布拖拽的锚点与当前点换算为裁剪矩形；自由比例或按宽高比约束。
pub fn selection_from_drag(
    anchor: (f32, f32),
    cursor: (f32, f32),
    image_size: (u32, u32),
    aspect: Option<f32>,
) -> Option<Crop> {
    let max_x = image_size.0 as f32;
    let max_y = image_size.1 as f32;
    let ax = anchor.0.clamp(0.0, max_x);
    let ay = anchor.1.clamp(0.0, max_y);
    let cx = cursor.0.clamp(0.0, max_x);
    let cy = cursor.1.clamp(0.0, max_y);
    match aspect {
        None => {
            let left = ax.min(cx).round();
            let top = ay.min(cy).round();
            let mut width = (cx - ax).abs().round();
            let mut height = (cy - ay).abs().round();
            width = width.min(max_x - left);
            height = height.min(max_y - top);
            let left = left.clamp(0.0, max_x);
            let top = top.clamp(0.0, max_y);
            if width <= 0.0 || height <= 0.0 {
                return None;
            }
            Some(Crop::new(left as u32, top as u32, width as u32, height as u32))
        }
        Some(aspect) => {
            let dx = cx - ax;
            let dy = cy - ay;
            let adx = dx.abs();
            let ady = dy.abs();
            let mut w_f = adx.max(ady * aspect);
            let mut h_f = w_f / aspect;
            if w_f == 0.0 {
                return None;
            }
            let sx = if dx >= 0.0 { 1.0_f32 } else { -1.0_f32 };
            let sy = if dy >= 0.0 { 1.0_f32 } else { -1.0_f32 };
            let avail_x = if sx > 0.0 { max_x - ax } else { ax };
            let avail_y = if sy > 0.0 { max_y - ay } else { ay };
            let scale = (avail_x / w_f).min(avail_y / h_f).min(1.0);
            w_f *= scale;
            h_f *= scale;
            let width = w_f.round() as i64;
            let height = h_f.round() as i64;
            let image_width = i64::from(image_size.0);
            let image_height = i64::from(image_size.1);
            let anchor_x = ax.round() as i64;
            let anchor_y = ay.round() as i64;
            let mut x = if sx > 0.0 { anchor_x } else { anchor_x - width };
            let mut y = if sy > 0.0 { anchor_y } else { anchor_y - height };
            x = x.clamp(0, image_width);
            y = y.clamp(0, image_height);
            let width = width.min(image_width - x);
            let height = height.min(image_height - y);
            if width <= 0 || height <= 0 {
                return None;
            }
            Some(Crop::new(
                x as u32,
                y as u32,
                width as u32,
                height as u32,
            ))
        }
    }
}

/// 渲染裁剪选区：选区外半透明暗化遮罩 + 2px accent 边框，不拦截鼠标事件。
pub fn selection_overlay(
    selection: Crop,
    viewport: (f32, f32),
    pan: (f32, f32),
    zoom: f32,
    image_size: (u32, u32),
    palette: &'static Theme,
) -> impl IntoElement {
    let (view_width, view_height) = viewport;
    let image_width = image_size.0 as f32;
    let image_height = image_size.1 as f32;
    let display_width = image_width * zoom;
    let display_height = image_height * zoom;
    let left_rel = (view_width - display_width) / 2.0 + pan.0 + selection.x as f32 * zoom;
    let top_rel = (view_height - display_height) / 2.0 + pan.1 + selection.y as f32 * zoom;
    let width_rel = selection.width as f32 * zoom;
    let height_rel = selection.height as f32 * zoom;
    let scrim = hsla(0.0, 0.0, 0.0, 0.45);

    let view_width = view_width.max(0.0);
    let view_height = view_height.max(0.0);
    let top_height = top_rel.clamp(0.0, view_height);
    let bottom_top = top_rel + height_rel;
    let bottom_height = (view_height - bottom_top).max(0.0);
    let left_width = left_rel.max(0.0);
    let right_left = left_rel + width_rel;
    let right_width = (view_width - right_left).max(0.0);

    div()
        .absolute()
        .top_0()
        .left_0()
        .w(px(view_width))
        .h(px(view_height))
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .w(px(view_width))
                .h(px(top_height))
                .bg(scrim),
        )
        .child(
            div()
                .absolute()
                .left_0()
                .top(px(bottom_top))
                .w(px(view_width))
                .h(px(bottom_height))
                .bg(scrim),
        )
        .child(
            div()
                .absolute()
                .left_0()
                .top(px(top_rel))
                .w(px(left_width))
                .h(px(height_rel.max(0.0)))
                .bg(scrim),
        )
        .child(
            div()
                .absolute()
                .left(px(right_left))
                .top(px(top_rel))
                .w(px(right_width))
                .h(px(height_rel.max(0.0)))
                .bg(scrim),
        )
        .child(
            div()
                .absolute()
                .left(px(left_rel))
                .top(px(top_rel))
                .w(px(width_rel.max(0.0)))
                .h(px(height_rel.max(0.0)))
                .border_2()
                .border_color(palette.accent),
        )
}
