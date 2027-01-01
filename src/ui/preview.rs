//! Image preview panel: viewport state, pan/zoom and pixel rendering.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    Bounds, ImageSource, IntoElement, ObjectFit, Pixels, Point, RenderImage, canvas, div, img,
    point, px,
};
use image::Frame;

use crate::engine::ImageDocument;

/// 缩放按钮与快捷键每级缩放的倍率。
pub const ZOOM_STEP: f32 = 1.25;
/// 原图对比角标的元素 id。
pub const COMPARE_BADGE_ID: &str = "preview-compare-badge";
/// 原图对比角标文案。
pub const COMPARE_BADGE_TEXT: &str = "原图";

/// View state of the preview canvas: zoom, pan and the last known viewport bounds.
#[derive(Clone)]
pub struct PreviewState {
    zoom: f32,
    pan: Point<Pixels>,
    fit_to_window: bool,
    dragging: bool,
    drag_last: Option<Point<Pixels>>,
    viewport: Rc<Cell<Bounds<Pixels>>>,
}

impl PreviewState {
    pub const MIN_ZOOM: f32 = 0.01;
    pub const MAX_ZOOM: f32 = 32.0;

    pub fn new() -> Self {
        Self {
            zoom: 1.0,
            pan: point(px(0.0), px(0.0)),
            fit_to_window: true,
            dragging: false,
            drag_last: None,
            viewport: Rc::new(Cell::new(Bounds::default())),
        }
    }

    /// Restore the default view: centered and fitted to the canvas.
    pub fn reset_view(&mut self) {
        self.zoom = 1.0;
        self.pan = point(px(0.0), px(0.0));
        self.fit_to_window = true;
        self.dragging = false;
        self.drag_last = None;
    }

    pub fn viewport(&self) -> Bounds<Pixels> {
        self.viewport.get()
    }

    /// 以视口中心为锚点放大一级。
    pub fn zoom_in(&mut self, image_size: (u32, u32)) {
        self.zoom_about_center(ZOOM_STEP, image_size);
    }

    /// 以视口中心为锚点缩小一级。
    pub fn zoom_out(&mut self, image_size: (u32, u32)) {
        self.zoom_about_center(1.0 / ZOOM_STEP, image_size);
    }

    /// 恢复适应窗口（居中铺满视口）。
    pub fn fit_window(&mut self) {
        self.reset_view();
    }

    /// 切到 100% 实际大小并居中。
    pub fn actual_size(&mut self) {
        self.zoom = 1.0;
        self.fit_to_window = false;
        self.pan = point(px(0.0), px(0.0));
        self.dragging = false;
        self.drag_last = None;
    }

    /// 写入视口 bounds（测试与初始化用；渲染时仍由每帧探针覆盖）。
    pub fn set_viewport_bounds(&mut self, bounds: Bounds<Pixels>) {
        self.viewport.set(bounds);
    }

    fn zoom_about_center(&mut self, factor: f32, image_size: (u32, u32)) {
        let center = self.viewport.get().center();
        self.zoom_at(factor, center, image_size);
    }

    /// Current pan offset applied to the centred image, in screen pixels.
    pub fn pan(&self) -> Point<Pixels> {
        self.pan
    }

    /// Whether the view is currently fitted to the canvas.
    pub fn fit_to_window(&self) -> bool {
        self.fit_to_window
    }

    /// Zoom currently applied to the image, in screen pixels per image pixel.
    pub fn effective_zoom(&self, image_size: (u32, u32)) -> f32 {
        if self.fit_to_window {
            self.fit_zoom(image_size)
        } else {
            self.zoom
        }
    }

    fn fit_zoom(&self, image_size: (u32, u32)) -> f32 {
        let viewport = self.viewport.get().size;
        if image_size.0 == 0 || image_size.1 == 0 {
            return 1.0;
        }
        let width = viewport.width.as_f32();
        let height = viewport.height.as_f32();
        if width <= 0.0 || height <= 0.0 {
            return 1.0;
        }
        let scale_x = width / image_size.0 as f32;
        let scale_y = height / image_size.1 as f32;
        scale_x.min(scale_y).clamp(Self::MIN_ZOOM, Self::MAX_ZOOM)
    }

    /// Zoom by `factor`, keeping the image point under `cursor` fixed on screen.
    pub fn zoom_at(&mut self, factor: f32, cursor: Point<Pixels>, image_size: (u32, u32)) {
        let viewport = self.viewport.get();
        if image_size.0 == 0
            || image_size.1 == 0
            || viewport.size.width.as_f32() <= 0.0
            || viewport.size.height.as_f32() <= 0.0
        {
            return;
        }
        let old_zoom = self.effective_zoom(image_size);
        let new_zoom = (old_zoom * factor).clamp(Self::MIN_ZOOM, Self::MAX_ZOOM);
        if (new_zoom - old_zoom).abs() < f32::EPSILON {
            return;
        }
        let center = viewport.center();
        let ratio = new_zoom / old_zoom;
        let rel_x = cursor.x.as_f32() - center.x.as_f32() - self.pan.x.as_f32();
        let rel_y = cursor.y.as_f32() - center.y.as_f32() - self.pan.y.as_f32();
        self.zoom = new_zoom;
        self.fit_to_window = false;
        self.pan = point(
            px(cursor.x.as_f32() - center.x.as_f32() - rel_x * ratio),
            px(cursor.y.as_f32() - center.y.as_f32() - rel_y * ratio),
        );
        self.clamp_pan(image_size);
    }

    /// Pan the image by a screen-space delta, clamped so it cannot leave the viewport.
    pub fn pan_by(&mut self, delta: Point<Pixels>, image_size: (u32, u32)) {
        if self.fit_to_window {
            return;
        }
        self.pan = point(self.pan.x + delta.x, self.pan.y + delta.y);
        self.clamp_pan(image_size);
    }

    fn clamp_pan(&mut self, image_size: (u32, u32)) {
        let viewport = self.viewport.get().size;
        let zoom = self.effective_zoom(image_size);
        let display_width = image_size.0 as f32 * zoom;
        let display_height = image_size.1 as f32 * zoom;
        let max_x = ((display_width - viewport.width.as_f32()) / 2.0).max(0.0);
        let max_y = ((display_height - viewport.height.as_f32()) / 2.0).max(0.0);
        self.pan = point(
            px(self.pan.x.as_f32().clamp(-max_x, max_x)),
            px(self.pan.y.as_f32().clamp(-max_y, max_y)),
        );
    }

    pub fn start_drag(&mut self, position: Point<Pixels>) {
        if self.fit_to_window {
            self.dragging = false;
            self.drag_last = None;
            return;
        }
        self.dragging = true;
        self.drag_last = Some(position);
    }

    /// Apply a drag move; returns whether the pan changed.
    pub fn drag_to(
        &mut self,
        position: Point<Pixels>,
        left_pressed: bool,
        image_size: (u32, u32),
    ) -> bool {
        if !self.dragging {
            return false;
        }
        if !left_pressed {
            self.end_drag();
            return false;
        }
        let Some(last) = self.drag_last.replace(position) else {
            return false;
        };
        let delta = point(position.x - last.x, position.y - last.y);
        if delta.x.as_f32() == 0.0 && delta.y.as_f32() == 0.0 {
            return false;
        }
        self.pan_by(delta, image_size);
        true
    }

    pub fn end_drag(&mut self) {
        self.dragging = false;
        self.drag_last = None;
    }
}

/// Convert the document's RGBA8 pixels into a GPUI texture (BGRA byte order).
pub fn build_texture(document: &ImageDocument) -> Arc<RenderImage> {
    let mut pixels = document.pixels.clone();
    for pixel in pixels.as_mut().chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    Arc::new(RenderImage::new(vec![Frame::new(pixels)]))
}

/// Zero-size element that records the preview canvas bounds every frame.
pub fn viewport_probe(state: &PreviewState) -> impl IntoElement {
    let viewport = state.viewport.clone();
    canvas(
        move |bounds, _window, _app| viewport.set(bounds),
        |_bounds, _state, _window, _app| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// Positioned pixel view of the current document.
pub fn image_view(
    state: &PreviewState,
    texture: Arc<RenderImage>,
    image_size: (u32, u32),
) -> impl IntoElement {
    let zoom = state.effective_zoom(image_size);
    let display_width = (image_size.0 as f32 * zoom).max(0.0);
    let display_height = (image_size.1 as f32 * zoom).max(0.0);
    let viewport = state.viewport().size;
    let left = (viewport.width.as_f32() - display_width) / 2.0 + state.pan.x.as_f32();
    let top = (viewport.height.as_f32() - display_height) / 2.0 + state.pan.y.as_f32();

    div()
        .absolute()
        .left(px(left))
        .top(px(top))
        .w(px(display_width))
        .h(px(display_height))
        .child(
            img(ImageSource::Render(texture))
                .w(px(display_width))
                .h(px(display_height))
                .object_fit(ObjectFit::Fill),
        )
}
