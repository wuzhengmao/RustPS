use std::sync::{Arc, Mutex};

use anyhow::Result;
use gpui::prelude::*;
use gpui::{
    Context, FocusHandle, IntoElement, MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent,
    MouseUpEvent, PathPromptOptions, Render, RenderImage, ScrollDelta, ScrollEvent, Window, actions,
    div, px,
};

use crate::engine::ImageDocument;
use crate::mcp::server::{RustPsServer, SharedImage};
use crate::ui::{chat, preview, status_bar, theme};

actions!(rustps, [OpenImage]);

const APP_NAME: &str = "RustPS";
const MENU_BAR_HEIGHT: f32 = 32.0;

/// Who authored a chat message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatRole {
    User,
    Assistant,
}

/// A single message in the conversation with the AI.
#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub role: ChatRole,
    pub content: String,
}

/// Conversation state shown in the chat panel.
#[derive(Debug, Default)]
pub struct ChatState {
    pub messages: Vec<ChatMessage>,
    pub input: String,
    pub is_busy: bool,
}

/// GPU texture cached for the document currently shown in the preview.
struct PreviewTexture {
    name: String,
    width: u32,
    height: u32,
    image: Arc<RenderImage>,
}

/// Root application view: owns the image state and the chat state.
pub struct App {
    /// Currently opened image document, shared with the MCP server so AI tool
    /// calls edit the same document the preview shows.
    pub image: SharedImage,
    /// Chat history and input state for the AI assistant.
    pub chat: ChatState,
    /// MCP server exposing the editing engine to an AI client.
    pub mcp: RustPsServer,
    focus_handle: FocusHandle,
    preview: preview::PreviewState,
    preview_texture: Option<PreviewTexture>,
    file_menu_open: bool,
    status_message: Option<String>,
    window_title: String,
}

impl App {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let image: SharedImage = Arc::new(Mutex::new(None));
        Self {
            mcp: RustPsServer::new(Arc::clone(&image)),
            image,
            chat: ChatState::default(),
            focus_handle: cx.focus_handle(),
            preview: preview::PreviewState::new(),
            preview_texture: None,
            file_menu_open: false,
            status_message: None,
            window_title: APP_NAME.to_string(),
        }
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus_handle
    }

    fn image_size(&self) -> Option<(u32, u32)> {
        let guard = self
            .image
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.as_ref().map(ImageDocument::dimensions)
    }

    fn open_image(&mut self, _: &OpenImage, window: &mut Window, cx: &mut Context<Self>) {
        self.file_menu_open = false;
        self.open_file_dialog(window, cx);
        cx.notify();
    }

    fn open_file_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("打开".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let path = match prompt.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                Ok(Ok(None)) => None,
                Ok(Err(error)) => {
                    let message = format!("Failed to open file dialog: {error:#}");
                    this.update_in(cx, |app, _window, cx| {
                        app.status_message = Some(message);
                        cx.notify();
                    })
                    .ok();
                    return;
                }
                Err(_) => None,
            };
            let Some(path) = path else { return };
            let result = cx
                .background_executor()
                .spawn(async move { ImageDocument::open(&path) })
                .await;
            this.update_in(cx, |app, window, cx| app.finish_open(result, window, cx))
                .ok();
        })
        .detach();
    }

    fn finish_open(&mut self, result: Result<ImageDocument>, window: &mut Window, cx: &mut Context<Self>) {
        match result {
            Ok(document) => {
                self.status_message = None;
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(document);
                self.preview.reset_view();
                if let Some(old) = self.preview_texture.take() {
                    cx.drop_image(old.image, Some(window));
                }
            }
            Err(error) => {
                self.status_message = Some(format!("Failed to open image: {error:#}"));
            }
        }
        cx.notify();
    }

    fn on_canvas_scroll(&mut self, event: &ScrollEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(image_size) = self.image_size() else {
            return;
        };
        let delta_lines = match event.delta {
            ScrollDelta::Lines(delta) => delta.y,
            ScrollDelta::Pixels(delta) => delta.y.as_f32() / 20.0,
        };
        if delta_lines == 0.0 {
            return;
        }
        let factor = (delta_lines * 0.08).exp().clamp(0.5, 2.0);
        self.preview.zoom_at(factor, event.position, image_size);
        cx.notify();
    }

    fn on_canvas_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        if self.image_size().is_none() {
            return;
        }
        self.preview.start_drag(event.position);
    }

    fn on_canvas_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(image_size) = self.image_size() else {
            return;
        };
        if self
            .preview
            .drag_to(event.position, event.dragging(), image_size)
        {
            cx.notify();
        }
    }

    fn on_canvas_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.preview.end_drag();
    }

    fn on_canvas_mouse_exit(
        &mut self,
        _event: &MouseExitEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.preview.end_drag();
    }

    fn on_root_mouse_down(
        &mut self,
        _event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.file_menu_open {
            self.file_menu_open = false;
            cx.notify();
        }
    }

    fn render_menu_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_row()
            .items_center()
            .w_full()
            .h(px(MENU_BAR_HEIGHT))
            .px_2()
            .bg(theme::DARK.panel)
            .border_b_1()
            .border_color(theme::DARK.border)
            .child(
                div()
                    .id("file-menu-button")
                    .flex()
                    .items_center()
                    .h(px(24.0))
                    .px_2()
                    .rounded_md()
                    .cursor_pointer()
                    .text_sm()
                    .text_color(theme::DARK.text)
                    .when(self.file_menu_open, |button| button.bg(theme::DARK.surface))
                    .hover(|style| style.bg(theme::DARK.surface))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _event, _window, cx| {
                            this.file_menu_open = !this.file_menu_open;
                            cx.stop_propagation();
                            cx.notify();
                        }),
                    )
                    .child("文件"),
            )
    }

    fn render_file_dropdown(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("file-menu")
            .occlude()
            .absolute()
            .top(px(MENU_BAR_HEIGHT))
            .left(px(4.0))
            .min_w(px(190.0))
            .py_1()
            .rounded_md()
            .bg(theme::DARK.surface)
            .border_1()
            .border_color(theme::DARK.border)
            .shadow_lg()
            .child(
                div()
                    .id("file-menu-open")
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_6()
                    .mx_1()
                    .px_3()
                    .py_1p5()
                    .rounded_sm()
                    .cursor_pointer()
                    .text_sm()
                    .text_color(theme::DARK.text)
                    .hover(|style| style.bg(theme::DARK.border))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _event, window, cx| {
                            this.file_menu_open = false;
                            cx.stop_propagation();
                            this.open_file_dialog(window, cx);
                            cx.notify();
                        }),
                    )
                    .child("打开…")
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme::DARK.text_muted)
                            .child("Ctrl+O"),
                    ),
            )
    }
}

impl Render for App {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let document_guard = self
            .image
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let document = document_guard.as_ref();

        let title = match document {
            Some(document) => format!("{} - {APP_NAME}", document.name),
            None => APP_NAME.to_string(),
        };
        if self.window_title != title {
            window.set_window_title(&title);
            self.window_title = title;
        }

        let fingerprint = document.map(|document| {
            (
                document.name.clone(),
                document.width(),
                document.height(),
            )
        });
        let needs_texture = match (&fingerprint, &self.preview_texture) {
            (Some((name, width, height)), Some(cached)) => {
                cached.name != *name || cached.width != *width || cached.height != *height
            }
            (Some(_), None) => true,
            (None, Some(_)) => true,
            (None, None) => false,
        };
        if needs_texture {
            let new_texture = document.map(|document| PreviewTexture {
                name: document.name.clone(),
                width: document.width(),
                height: document.height(),
                image: preview::build_texture(document),
            });
            let old = std::mem::replace(&mut self.preview_texture, new_texture);
            if let Some(old) = old {
                cx.drop_image(old.image, Some(window));
            }
        }

        let zoom = document
            .map(|document| self.preview.effective_zoom(document.dimensions()))
            .unwrap_or(1.0);

        let mut canvas = div()
            .id("preview-canvas")
            .relative()
            .flex()
            .flex_1()
            .h_full()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .bg(theme::DARK.background)
            .on_scroll(cx.listener(Self::on_canvas_scroll))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_canvas_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_canvas_mouse_up))
            .on_mouse_move(cx.listener(Self::on_canvas_mouse_move))
            .on_mouse_exit(cx.listener(Self::on_canvas_mouse_exit))
            .child(preview::viewport_probe(&self.preview));

        match (document, self.preview_texture.as_ref()) {
            (Some(document), Some(cached)) => {
                canvas = canvas.child(preview::image_view(
                    &self.preview,
                    cached.image.clone(),
                    document.dimensions(),
                ));
            }
            (None, _) => {
                canvas = canvas.child(
                    div()
                        .text_sm()
                        .text_color(theme::DARK.text_muted)
                        .child("No image loaded. Press Ctrl+O or choose 文件 → 打开 to open a photo."),
                );
            }
            (Some(_), None) => {}
        }

        let status = status_bar::render(document, zoom, self.status_message.as_deref());

        div()
            .id("rustps-root")
            .key_context("RustPS")
            .track_focus(&self.focus_handle)
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme::DARK.background)
            .text_color(theme::DARK.text)
            .on_action(cx.listener(Self::open_image))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_root_mouse_down))
            .child(self.render_menu_bar(cx))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h(px(0.0))
                    .w_full()
                    .overflow_hidden()
                    .child(canvas)
                    .child(chat::render(&self.chat)),
            )
            .child(status)
            .when(self.file_menu_open, |root| {
                root.child(self.render_file_dropdown(cx))
            })
    }
}
