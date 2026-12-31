use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use gpui::prelude::*;
use gpui::{
    Bounds, Context, Entity, FocusHandle, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseExitEvent, MouseMoveEvent, MouseUpEvent, PathPromptOptions, Point, Pixels, Render,
    RenderImage, ScrollDelta, ScrollEvent, Subscription, WeakEntity, Window, actions, div, px,
};

use crate::engine::{Crop, EditParams, EditSession, ImageDocument};
use crate::llm::{ChatController, ExecutedStep, OpenAiClient, SessionToolExecutor};
use crate::mcp::{SharedImage, SharedSession};
use crate::settings::{self, Settings, ThemeMode};
use crate::ui::ai_settings::AiSettingsDraft;
use crate::ui::chat::{self, ChatState};
use crate::ui::crop_tool::{self, CropRatio};
use crate::ui::settings as settings_ui;
pub use crate::ui::settings::SettingsCategory;
use crate::ui::text_input::TextInput;
use crate::ui::theme::{self, Theme};
use crate::ui::{adjust_bar, preview, status_bar, title_bar, toolbar, white_balance_bar};

actions!(rustps, [OpenImage]);

const APP_NAME: &str = "RustPS";
#[cfg(target_os = "linux")]
const TITLEBAR_DRAG_THRESHOLD: f32 = 4.0;

/// GPU texture cached for the document currently shown in the preview.
struct PreviewTexture {
    name: String,
    width: u32,
    height: u32,
    params: EditParams,
    revision: u64,
    image: Arc<RenderImage>,
}

/// Root application view: owns the image state, shared edit session and chat state.
pub struct App {
    /// Currently opened image document shown in the preview.
    pub image: SharedImage,
    /// Non-destructive edit session shared with the chat tool executor.
    pub session: SharedSession,
    /// Chat history and input state for the AI assistant.
    pub chat: ChatState,
    /// Controller running LLM tool loops in the background.
    pub chat_controller: Arc<Mutex<ChatController>>,
    /// Single-line chat input.
    pub chat_input: Entity<TextInput>,
    ai_base_url_input: Entity<TextInput>,
    ai_model_input: Entity<TextInput>,
    ai_api_key_input: Entity<TextInput>,
    pub settings_category: SettingsCategory,
    ai_save_status: Option<std::result::Result<(), String>>,
    focus_handle: FocusHandle,
    preview: preview::PreviewState,
    preview_texture: Option<PreviewTexture>,
    exposure_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    exposure_dragging: bool,
    angle_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    angle_dragging: bool,
    adjust_tab: adjust_bar::AdjustTab,
    wb_temperature_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    wb_temperature_dragging: bool,
    wb_tint_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    wb_tint_dragging: bool,
    crop_mode: bool,
    crop_selection: Option<Crop>,
    crop_anchor: Option<(f32, f32)>,
    crop_dragging: bool,
    crop_ratio: CropRatio,
    document_revision: u64,
    status_message: Option<String>,
    window_title: String,
    settings: Settings,
    system_dark: bool,
    settings_open: bool,
    titlebar_drag_origin: Option<Point<Pixels>>,
    _appearance_subscription: Option<Subscription>,
}

fn make_ai_input(
    cx: &mut Context<App>,
    id: &'static str,
    placeholder: &'static str,
    initial: &str,
    masked: bool,
    palette: &'static Theme,
    app_weak: WeakEntity<App>,
) -> Entity<TextInput> {
    let initial = initial.to_string();
    cx.new(|cx| {
        let mut input = TextInput::new(cx, id, placeholder, move |window, cx| {
            let weak = app_weak.clone();
            window.defer(cx, move |_window, cx| {
                let _ = weak.update(cx, |app, cx| app.save_ai_settings(cx));
            });
        })
        .with_masked(masked);
        input.set_value(&initial, cx);
        input.set_palette(palette, cx);
        input
    })
}

impl App {
    pub fn new(cx: &mut Context<Self>, system_dark: bool) -> Self {
        let image: SharedImage = Arc::new(Mutex::new(None));
        let session: SharedSession = Arc::new(Mutex::new(None));
        let llm_config = settings::effective_llm_config(|key| std::env::var_os(key));
        let chat_controller = Arc::new(Mutex::new(ChatController::new(
            llm_config,
            Box::new(OpenAiClient::new()),
            Box::new(SessionToolExecutor::new(session.clone())),
        )));

        let settings = settings::load();
        let palette = theme::resolve(settings.theme, system_dark);
        let app_weak = cx.weak_entity();

        let chat_weak = app_weak.clone();
        let chat_input = cx.new(|cx| {
            let mut input = TextInput::new(
                cx,
                "chat-input",
                "描述你想怎么修图…",
                move |window, cx| {
                    let weak = chat_weak.clone();
                    window.defer(cx, move |window, cx| {
                        let _ = weak.update(cx, |app, cx| app.send_chat(window, cx));
                    });
                },
            );
            input.set_palette(palette, cx);
            input
        });

        let initial_llm = settings::load_llm_config();
        let ai_base_url_input = make_ai_input(
            cx,
            "ai-base-url-input",
            "https://api.openai.com/v1",
            &initial_llm.base_url,
            false,
            palette,
            app_weak.clone(),
        );
        let ai_model_input = make_ai_input(
            cx,
            "ai-model-input",
            "gpt-4o-mini",
            &initial_llm.model,
            false,
            palette,
            app_weak.clone(),
        );
        let ai_api_key_input = make_ai_input(
            cx,
            "ai-api-key-input",
            "API Key",
            &initial_llm.api_key,
            true,
            palette,
            app_weak,
        );

        Self {
            image,
            session,
            chat: ChatState::default(),
            chat_controller,
            chat_input,
            ai_base_url_input,
            ai_model_input,
            ai_api_key_input,
            settings_category: SettingsCategory::default(),
            ai_save_status: None,
            focus_handle: cx.focus_handle(),
            preview: preview::PreviewState::new(),
            preview_texture: None,
            exposure_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            exposure_dragging: false,
            angle_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            angle_dragging: false,
            adjust_tab: adjust_bar::AdjustTab::Exposure,
            wb_temperature_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            wb_temperature_dragging: false,
            wb_tint_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            wb_tint_dragging: false,
            crop_mode: false,
            crop_selection: None,
            crop_anchor: None,
            crop_dragging: false,
            crop_ratio: CropRatio::Free,
            document_revision: 0,
            status_message: None,
            window_title: APP_NAME.to_string(),
            settings,
            system_dark,
            settings_open: false,
            titlebar_drag_origin: None,
            _appearance_subscription: None,
        }
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus_handle
    }

    /// Subscribe to system appearance changes so the "follow system" theme updates live.
    pub fn watch_window_appearance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let subscription = cx.observe_window_appearance(window, |this, window, cx| {
            let system_dark = theme::is_dark_appearance(window.appearance());
            if this.system_dark == system_dark {
                return;
            }
            this.system_dark = system_dark;
            if this.settings.theme == ThemeMode::System {
                this.sync_input_palettes(cx);
                cx.notify();
            }
        });
        self._appearance_subscription = Some(subscription);
    }

    fn effective_theme(&self) -> &'static Theme {
        theme::resolve(self.settings.theme, self.system_dark)
    }

    fn sync_input_palettes(&self, cx: &mut Context<Self>) {
        let palette = self.effective_theme();
        self.chat_input
            .update(cx, |input, cx| input.set_palette(palette, cx));
        self.ai_base_url_input
            .update(cx, |input, cx| input.set_palette(palette, cx));
        self.ai_model_input
            .update(cx, |input, cx| input.set_palette(palette, cx));
        self.ai_api_key_input
            .update(cx, |input, cx| input.set_palette(palette, cx));
    }

    pub(crate) fn open_settings(&mut self, cx: &mut Context<Self>) {
        self.settings_open = true;
        let config = settings::load_llm_config();
        self.ai_base_url_input
            .update(cx, |input, cx| input.set_value(&config.base_url, cx));
        self.ai_model_input
            .update(cx, |input, cx| input.set_value(&config.model, cx));
        self.ai_api_key_input
            .update(cx, |input, cx| input.set_value(&config.api_key, cx));
        self.ai_save_status = None;
        cx.notify();
    }

    pub(crate) fn close_settings(&mut self, cx: &mut Context<Self>) {
        self.settings_open = false;
        cx.notify();
    }

    pub(crate) fn set_settings_category(
        &mut self,
        category: SettingsCategory,
        cx: &mut Context<Self>,
    ) {
        if self.settings_category == category {
            return;
        }
        self.settings_category = category;
        cx.notify();
    }

    pub(crate) fn save_ai_settings(&mut self, cx: &mut Context<Self>) {
        let draft = AiSettingsDraft {
            base_url: self.ai_base_url_input.read(cx).value().to_string(),
            model: self.ai_model_input.read(cx).value().to_string(),
            api_key: self.ai_api_key_input.read(cx).value().to_string(),
        };
        match draft.validate() {
            Ok(config) => match settings::save_llm_config(&config) {
                Ok(()) => {
                    let effective = settings::effective_llm_config(|key| std::env::var_os(key));
                    self.chat_controller
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner())
                        .set_config(effective);
                    self.ai_save_status = Some(Ok(()));
                }
                Err(error) => {
                    self.ai_save_status = Some(Err(format!("保存配置失败：{error}")));
                }
            },
            Err(message) => {
                self.ai_save_status = Some(Err(message));
            }
        }
        cx.notify();
    }

    pub(crate) fn set_theme_mode(&mut self, mode: ThemeMode, cx: &mut Context<Self>) {
        self.settings.theme = mode;
        if let Err(error) = settings::save(&self.settings) {
            self.status_message = Some(format!("保存设置失败：{error}"));
        }
        self.sync_input_palettes(cx);
        cx.notify();
    }

    fn image_size(&self) -> Option<(u32, u32)> {
        let guard = self
            .image
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.as_ref().map(ImageDocument::dimensions)
    }

    fn lock_session(&self) -> std::sync::MutexGuard<'_, Option<EditSession>> {
        self.session
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn session_params(&self) -> Option<EditParams> {
        let guard = self.lock_session();
        guard.as_ref().map(EditSession::params)
    }

    fn has_session(&self) -> bool {
        self.lock_session().as_ref().is_some()
    }

    pub(crate) fn send_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.chat.is_busy {
            return;
        }
        let text = self.chat_input.read(cx).value().trim().to_string();
        if text.is_empty() {
            return;
        }
        self.chat.push_user(text.clone());
        self.chat.is_busy = true;
        self.chat_input.update(cx, |input, cx| {
            input.set_value("", cx);
            input.set_disabled(true, cx);
        });
        let handle = self.chat_input.read(cx).handle();
        window.focus(&handle, cx);
        cx.notify();

        let controller = Arc::clone(&self.chat_controller);
        cx.spawn_in(window, async move |this, cx| {
            let (outcome, steps) = cx
                .background_executor()
                .spawn(async move {
                    let mut guard = controller
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let outcome = guard.send(&text);
                    let steps = guard.steps().to_vec();
                    (outcome, steps)
                })
                .await;
            this.update_in(cx, |app, window, cx| {
                app.finish_chat((outcome, steps), window, cx);
            })
            .ok();
        })
        .detach();
    }

    fn finish_chat(
        &mut self,
        result: (std::result::Result<String, String>, Vec<ExecutedStep>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.chat.is_busy = false;
        self.chat_input
            .update(cx, |input, cx| input.set_disabled(false, cx));
        let handle = self.chat_input.read(cx).handle();
        window.focus(&handle, cx);
        let (outcome, steps) = result;
        match outcome {
            Ok(text) => self.chat.push_assistant(text, steps),
            Err(error) => self.chat.push_system(error),
        }
        self.sync_preview_from_session();
        cx.notify();
    }

    fn exit_crop_mode(&mut self) {
        self.crop_mode = false;
        self.crop_selection = None;
        self.crop_anchor = None;
        self.crop_dragging = false;
        self.crop_ratio = CropRatio::Free;
        self.angle_dragging = false;
        self.exposure_dragging = false;
        self.wb_temperature_dragging = false;
        self.wb_tint_dragging = false;
    }

    fn sync_preview_from_session(&mut self) {
        let (params, rendered) = {
            let guard = self.lock_session();
            match guard.as_ref() {
                Some(session) => (session.params(), session.render()),
                None => return,
            }
        };
        let rendered_size = rendered.dimensions();
        let params_changed = self
            .preview_texture
            .as_ref()
            .is_none_or(|cached| cached.params != params);
        let (replace, reset_view) = {
            let mut guard = self
                .image
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let (replace, reset_view) = match guard.as_ref() {
                None => (true, true),
                Some(existing) if existing.dimensions() != rendered_size => (true, true),
                Some(existing)
                    if params_changed
                        || existing.name != rendered.name
                        || existing.pixels.as_raw() != rendered.pixels.as_raw() =>
                {
                    (true, false)
                }
                Some(_) => (false, false),
            };
            if replace {
                *guard = Some(rendered);
            }
            (replace, reset_view)
        };
        if replace {
            self.document_revision = self.document_revision.wrapping_add(1);
            if reset_view {
                self.preview.reset_view();
                self.exit_crop_mode();
            }
        }
    }

    fn open_image(&mut self, _: &OpenImage, window: &mut Window, cx: &mut Context<Self>) {
        self.open_file_dialog(window, cx);
        cx.notify();
    }

    pub(crate) fn open_file_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
                let session = EditSession::new(document);
                let rendered = session.render();
                {
                    let mut guard = self.lock_session();
                    *guard = Some(session);
                }
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.exposure_dragging = false;
                self.angle_dragging = false;
                self.adjust_tab = adjust_bar::AdjustTab::Exposure;
                self.wb_temperature_dragging = false;
                self.wb_tint_dragging = false;
                self.crop_mode = false;
                self.crop_selection = None;
                self.crop_anchor = None;
                self.crop_dragging = false;
                self.crop_ratio = CropRatio::Free;
                self.document_revision = self.document_revision.wrapping_add(1);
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

    /// 把新的曝光值写入编辑会话并重渲染共享文档（绝对参数，失败不改图）。
    pub(crate) fn set_exposure(&mut self, ev: f32, cx: &mut Context<Self>) {
        let rendered = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            if session.params().exposure_ev == ev {
                return;
            }
            if session.set_exposure(ev).is_err() {
                return;
            }
            session.render()
        };
        *self
            .image
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
        self.document_revision = self.document_revision.wrapping_add(1);
        cx.notify();
    }

    pub(crate) fn reset_exposure(&mut self, cx: &mut Context<Self>) {
        self.exposure_dragging = false;
        self.set_exposure(0.0, cx);
    }

    fn current_image_rect(&self, image_size: (u32, u32)) -> (f32, f32, f32, f32) {
        let viewport = self.preview.viewport();
        let zoom = self.preview.effective_zoom(image_size);
        let pan = self.preview.pan();
        crop_tool::image_rect(
            (
                viewport.origin.x.as_f32(),
                viewport.origin.y.as_f32(),
                viewport.size.width.as_f32(),
                viewport.size.height.as_f32(),
            ),
            (pan.x.as_f32(), pan.y.as_f32()),
            zoom,
            image_size,
        )
    }

    /// 设置旋转角度并重渲染：替换共享文档、递增修订号并重置视图。
    pub(crate) fn set_rotation_degrees(&mut self, degrees: f32, cx: &mut Context<Self>) {
        let rendered = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            let before = session.params();
            if session.set_rotation(degrees).is_err() || session.params() == before {
                return;
            }
            session.render()
        };
        *self
            .image
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
        self.document_revision = self.document_revision.wrapping_add(1);
        self.preview.reset_view();
        cx.notify();
    }

    pub(crate) fn rotate_by(&mut self, delta: f32, cx: &mut Context<Self>) {
        let Some(current) = self
            .session_params()
            .map(|params| params.rotation_degrees)
        else {
            return;
        };
        self.set_rotation_degrees(current + delta, cx);
    }

    pub(crate) fn on_angle_slider_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        cx: &mut Context<Self>,
    ) {
        if !self.has_session() {
            return;
        }
        self.angle_dragging = true;
        let angle = toolbar::angle_at_position(self.angle_slider_bounds.get(), event.position.x);
        self.set_rotation_degrees(angle, cx);
    }

    pub(crate) fn on_angle_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.angle_dragging {
            return;
        }
        if !event.dragging() {
            self.angle_dragging = false;
            return;
        }
        let angle = toolbar::angle_at_position(self.angle_slider_bounds.get(), event.position.x);
        self.set_rotation_degrees(angle, cx);
    }

    pub(crate) fn on_angle_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.angle_dragging = false;
    }

    pub(crate) fn enter_crop_mode(&mut self, cx: &mut Context<Self>) {
        if !self.has_session() {
            return;
        }
        self.crop_mode = true;
        self.crop_selection = None;
        self.crop_anchor = None;
        self.crop_dragging = false;
        self.crop_ratio = CropRatio::Free;
        self.angle_dragging = false;
        self.preview.end_drag();
        cx.notify();
    }

    pub(crate) fn set_crop_ratio(&mut self, ratio: CropRatio, cx: &mut Context<Self>) {
        self.crop_ratio = ratio;
        self.crop_selection = None;
        cx.notify();
    }

    pub(crate) fn cancel_crop(&mut self, cx: &mut Context<Self>) {
        if !self.crop_mode {
            return;
        }
        self.crop_mode = false;
        self.crop_selection = None;
        self.crop_anchor = None;
        self.crop_dragging = false;
        cx.notify();
    }

    pub(crate) fn confirm_crop(&mut self, cx: &mut Context<Self>) {
        if !self.has_session() {
            return;
        }
        let Some(selection) = self.crop_selection else {
            self.status_message = Some("请先在画布上拖拽选择裁剪区域".to_string());
            cx.notify();
            return;
        };
        let outcome: std::result::Result<ImageDocument, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            let params = session.params();
            let (original_width, original_height) = session.original().dimensions();
            let (rotated_width, rotated_height) = crate::engine::crop::rotated_dimensions(
                original_width,
                original_height,
                params.rotation_degrees,
            );
            let base = params
                .crop
                .unwrap_or_else(|| Crop::new(0, 0, rotated_width, rotated_height));
            match (
                base.x.checked_add(selection.x),
                base.y.checked_add(selection.y),
            ) {
                (Some(x), Some(y)) => {
                    let new_crop = Crop::new(x, y, selection.width, selection.height);
                    match session.set_crop(Some(new_crop)) {
                        Ok(()) => Ok(session.render()),
                        Err(error) => Err(format!("裁剪失败：{error}")),
                    }
                }
                _ => Err("裁剪失败：裁剪区域超出图像范围".to_string()),
            }
        };
        match outcome {
            Ok(rendered) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                self.crop_mode = false;
                self.crop_selection = None;
                self.crop_dragging = false;
                self.crop_anchor = None;
                self.preview.reset_view();
                self.status_message = Some("裁剪已应用".to_string());
                cx.notify();
            }
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
    }

    pub(crate) fn on_exposure_slider_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        cx: &mut Context<Self>,
    ) {
        if !self.has_session() {
            return;
        }
        if event.click_count >= 2 {
            self.reset_exposure(cx);
            return;
        }
        self.exposure_dragging = true;
        let ev = adjust_bar::ev_at_position(self.exposure_slider_bounds.get(), event.position.x);
        self.set_exposure(ev, cx);
    }

    pub(crate) fn on_exposure_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.exposure_dragging {
            return;
        }
        if !event.dragging() {
            self.exposure_dragging = false;
            return;
        }
        let ev = adjust_bar::ev_at_position(self.exposure_slider_bounds.get(), event.position.x);
        self.set_exposure(ev, cx);
    }

    pub(crate) fn on_exposure_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.exposure_dragging = false;
    }

    /// 切换调整栏页签（不修改任何编辑参数）。
    pub(crate) fn set_adjust_tab(&mut self, tab: adjust_bar::AdjustTab, cx: &mut Context<Self>) {
        if self.adjust_tab == tab {
            return;
        }
        self.adjust_tab = tab;
        cx.notify();
    }

    /// 把白平衡参数写入编辑会话并重渲染共享文档（绝对参数，失败不改图）。
    pub(crate) fn set_white_balance(
        &mut self,
        temperature_k: f32,
        tint: f32,
        cx: &mut Context<Self>,
    ) {
        let outcome: std::result::Result<ImageDocument, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            let current = session.params();
            if current.temperature_k == temperature_k && current.tint == tint {
                return;
            }
            match session.set_white_balance(temperature_k, tint) {
                Ok(()) => Ok(session.render()),
                Err(error) => Err(format!("白平衡设置失败：{error}")),
            }
        };
        match outcome {
            Ok(rendered) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                cx.notify();
            }
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
    }

    pub(crate) fn reset_white_balance(&mut self, cx: &mut Context<Self>) {
        self.wb_temperature_dragging = false;
        self.wb_tint_dragging = false;
        self.set_white_balance(6500.0, 0.0, cx);
    }

    /// 基于原图自动估算白平衡并应用；失败时在状态栏提示且不改参数。
    pub(crate) fn auto_white_balance(&mut self, cx: &mut Context<Self>) {
        let outcome: std::result::Result<ImageDocument, ()> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            match session.auto_white_balance() {
                Ok(()) => Ok(session.render()),
                Err(_) => Err(()),
            }
        };
        match outcome {
            Ok(rendered) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                self.status_message = Some("已自动校正白平衡".to_string());
                cx.notify();
            }
            Err(()) => {
                self.status_message = Some("无法自动校正白平衡：图像过暗".to_string());
                cx.notify();
            }
        }
    }

    pub(crate) fn on_temperature_slider_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.session_params() else {
            return;
        };
        if event.click_count >= 2 {
            self.wb_temperature_dragging = false;
            self.set_white_balance(6500.0, current.tint, cx);
            return;
        }
        self.wb_temperature_dragging = true;
        let temperature = white_balance_bar::temperature_at_position(
            self.wb_temperature_slider_bounds.get(),
            event.position.x,
        );
        self.set_white_balance(temperature, current.tint, cx);
    }

    pub(crate) fn on_wb_temperature_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.wb_temperature_dragging {
            return;
        }
        if !event.dragging() {
            self.wb_temperature_dragging = false;
            return;
        }
        let Some(current) = self.session_params() else {
            return;
        };
        let temperature = white_balance_bar::temperature_at_position(
            self.wb_temperature_slider_bounds.get(),
            event.position.x,
        );
        self.set_white_balance(temperature, current.tint, cx);
    }

    pub(crate) fn on_wb_temperature_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.wb_temperature_dragging = false;
    }

    pub(crate) fn on_tint_slider_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.session_params() else {
            return;
        };
        if event.click_count >= 2 {
            self.wb_tint_dragging = false;
            self.set_white_balance(current.temperature_k, 0.0, cx);
            return;
        }
        self.wb_tint_dragging = true;
        let tint = white_balance_bar::tint_at_position(
            self.wb_tint_slider_bounds.get(),
            event.position.x,
        );
        self.set_white_balance(current.temperature_k, tint, cx);
    }

    pub(crate) fn on_wb_tint_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.wb_tint_dragging {
            return;
        }
        if !event.dragging() {
            self.wb_tint_dragging = false;
            return;
        }
        let Some(current) = self.session_params() else {
            return;
        };
        let tint = white_balance_bar::tint_at_position(
            self.wb_tint_slider_bounds.get(),
            event.position.x,
        );
        self.set_white_balance(current.temperature_k, tint, cx);
    }

    pub(crate) fn on_wb_tint_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.wb_tint_dragging = false;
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
        cx: &mut Context<Self>,
    ) {
        let Some(image_size) = self.image_size() else {
            return;
        };
        if self.crop_mode {
            self.preview.end_drag();
            self.crop_dragging = true;
            self.crop_selection = None;
            let rect = self.current_image_rect(image_size);
            self.crop_anchor = Some(crop_tool::screen_to_image(
                (event.position.x.as_f32(), event.position.y.as_f32()),
                rect,
                image_size,
            ));
            cx.notify();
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
        if self.crop_mode {
            if !self.crop_dragging {
                return;
            }
            if !event.dragging() {
                self.crop_dragging = false;
                return;
            }
            let Some(anchor) = self.crop_anchor else {
                return;
            };
            let rect = self.current_image_rect(image_size);
            let cursor = crop_tool::screen_to_image(
                (event.position.x.as_f32(), event.position.y.as_f32()),
                rect,
                image_size,
            );
            self.crop_selection = crop_tool::selection_from_drag(
                anchor,
                cursor,
                image_size,
                self.crop_ratio.aspect(),
            );
            cx.notify();
            return;
        }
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
        if self.crop_mode {
            self.crop_dragging = false;
            return;
        }
        self.preview.end_drag();
    }

    fn on_canvas_mouse_exit(
        &mut self,
        _event: &MouseExitEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        if self.crop_mode {
            self.crop_dragging = false;
            return;
        }
        self.preview.end_drag();
    }

    #[cfg(not(target_os = "windows"))]
    pub(crate) fn on_titlebar_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        if event.click_count >= 2 {
            self.titlebar_drag_origin = None;
            window.zoom_window();
        } else {
            self.titlebar_drag_origin = Some(event.position);
        }
    }

    pub(crate) fn on_titlebar_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.titlebar_drag_origin = None;
    }

    fn on_root_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        #[cfg_attr(not(target_os = "linux"), allow(unused_variables))] window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        #[cfg(target_os = "linux")]
        {
            let Some(origin) = self.titlebar_drag_origin else {
                return;
            };
            if event.pressed_button != Some(MouseButton::Left) {
                self.titlebar_drag_origin = None;
                return;
            }
            let dx = f32::from(event.position.x - origin.x);
            let dy = f32::from(event.position.y - origin.y);
            if dx * dx + dy * dy < TITLEBAR_DRAG_THRESHOLD * TITLEBAR_DRAG_THRESHOLD {
                return;
            }
            self.titlebar_drag_origin = None;
            if !window.is_maximized() {
                window.start_window_move();
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = event;
            self.titlebar_drag_origin.take();
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key != "escape" {
            return;
        }
        if self.settings_open {
            self.settings_open = false;
            cx.stop_propagation();
            cx.notify();
        } else if self.crop_mode {
            cx.stop_propagation();
            self.cancel_crop(cx);
        }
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
            self.window_title = title.clone();
        }

        let params = self.session_params().unwrap_or_default();
        let revision = self.document_revision;
        let fingerprint = document.map(|document| {
            (
                document.name.clone(),
                document.width(),
                document.height(),
                params,
                revision,
            )
        });
        let needs_texture = match (&fingerprint, &self.preview_texture) {
            (Some((name, width, height, params, revision)), Some(cached)) => {
                cached.name != *name
                    || cached.width != *width
                    || cached.height != *height
                    || cached.params != *params
                    || cached.revision != *revision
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
                params,
                revision,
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

        let palette = self.effective_theme();
        let is_maximized = window.is_maximized();

        let mut canvas = div()
            .id("preview-canvas")
            .relative()
            .flex()
            .flex_1()
            .min_h(px(0.0))
            .items_center()
            .justify_center()
            .overflow_hidden()
            .bg(palette.background)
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
                if self.crop_mode {
                    if let Some(selection) = self.crop_selection {
                        let viewport = self.preview.viewport().size;
                        let zoom = self.preview.effective_zoom(document.dimensions());
                        let pan = self.preview.pan();
                        canvas = canvas.child(crop_tool::selection_overlay(
                            selection,
                            (viewport.width.as_f32(), viewport.height.as_f32()),
                            (pan.x.as_f32(), pan.y.as_f32()),
                            zoom,
                            document.dimensions(),
                            palette,
                        ));
                    }
                }
            }
            (None, _) => {
                canvas = canvas.child(
                    div()
                        .text_sm()
                        .text_color(palette.text_muted)
                        .child("未加载图片。按 Ctrl+O 或点击标题栏的「打开」按钮选择图片。"),
                );
            }
            (Some(_), None) => {}
        }

        let chat_panel =
            chat::render(&self.chat, &self.chat_input, palette, cx);
        let status = status_bar::render(document, zoom, self.status_message.as_deref(), palette);

        let mut preview_column = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .overflow_hidden()
            .child(canvas);
        if document.is_some() {
            preview_column = preview_column.child(adjust_bar::render(
                params.exposure_ev,
                self.adjust_tab,
                params.temperature_k,
                params.tint,
                palette,
                self.exposure_slider_bounds.clone(),
                self.wb_temperature_slider_bounds.clone(),
                self.wb_tint_slider_bounds.clone(),
                cx,
            ));
        }

        let mut root = div()
            .id("rustps-root")
            .key_context("RustPS")
            .track_focus(&self.focus_handle)
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(palette.background)
            .text_color(palette.text)
            .on_action(cx.listener(Self::open_image))
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_move(cx.listener(Self::on_root_mouse_move))
            .on_mouse_move(cx.listener(Self::on_exposure_mouse_move))
            .on_mouse_move(cx.listener(Self::on_angle_mouse_move))
            .on_mouse_move(cx.listener(Self::on_wb_temperature_mouse_move))
            .on_mouse_move(cx.listener(Self::on_wb_tint_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_titlebar_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_exposure_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_angle_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_wb_temperature_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_wb_tint_mouse_up))
            .child(title_bar::render(&title, palette, is_maximized, cx));
        if document.is_some() {
            let toolbar_mode = if self.crop_mode {
                toolbar::ToolbarMode::Crop {
                    ratio: self.crop_ratio,
                }
            } else {
                toolbar::ToolbarMode::Normal {
                    rotation_degrees: params.rotation_degrees,
                }
            };
            root = root.child(toolbar::render(
                toolbar_mode,
                palette,
                self.angle_slider_bounds.clone(),
                cx,
            ));
        }
        let root = root
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h(px(0.0))
                    .w_full()
                    .overflow_hidden()
                    .child(preview_column)
                    .child(chat_panel),
            )
            .child(status);

        if self.settings_open {
            root.child(settings_ui::render(
                self.settings.theme,
                self.settings_category,
                &self.ai_base_url_input,
                &self.ai_model_input,
                &self.ai_api_key_input,
                self.ai_save_status.as_ref(),
                palette,
                cx,
            ))
        } else {
            root
        }
    }
}
