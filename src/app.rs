use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, Context, Entity, FocusHandle, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseExitEvent, MouseMoveEvent, MouseUpEvent, PathPromptOptions, Point,
    Pixels, Render, RenderImage, ScrollDelta, ScrollEvent, Subscription, WeakEntity, Window,
    actions, div, px,
};

use crate::chat_sessions::{
    self, ChatSessions, chat_messages_from_session, llm_history_from_session,
    session_messages_from_chat,
};
use crate::engine::{
    Crop, Curve, Cutout, Detail, EditParams, EditSession, EraseRegion, FaceShape, FilterPreset,
    ImageDocument, Levels, MAX_REGION_LAYERS, RegionLayer, RegionShape, SkinBeauty, ToneMapping,
};
use crate::llm::{
    ChatController, ExecutedStep, OpenAiClient, SessionToolExecutor, list_models, load_memory,
    load_skills, memory, vision,
};
use crate::mcp::{SharedImage, SharedSession};
use crate::settings::{
    self, LlmConfig, ModelProfile, ModelSettings, Settings, ThemeMode, validate_profile_name,
};
use crate::ui::ai_settings::AiSettingsDraft;
use crate::ui::chat::{self, ChatState};
use crate::ui::crop_tool::{self, CropRatio};
use crate::ui::save as save_helpers;
use crate::ui::settings as settings_ui;
pub use crate::ui::settings::SettingsCategory;
use crate::ui::sidebar::{self, SidebarCategory};
use crate::ui::text_input::TextInput;
use crate::ui::theme::{self, Theme};
use crate::ui::{
    adjust_bar, beauty_bar, curve_bar, cutout_bar, detail_bar, face_shape_bar, levels_bar,
    preview, region_bar, status_bar, title_bar, tone_bar, toolbar, white_balance_bar,
};

actions!(rustps, [OpenImage, SaveImage, Undo, Redo]);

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

/// 后台流式对话任务发回界面线程的事件。
enum ChatStreamEvent {
    Delta(String),
    Done(std::result::Result<(String, Vec<ExecutedStep>), String>),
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
    /// 流式对话的取消标志（后台任务轮询，界面线程置位）。
    cancel_flag: Arc<AtomicBool>,
    /// Single-line chat input.
    pub chat_input: Entity<TextInput>,
    /// 按图片路径索引的会话集合。
    pub chat_sessions: ChatSessions,
    /// 当前会话键（当前图片路径，未打开图片时为空串）。
    pub chat_session_key: String,
    /// 当前模型档案是否开启图片输入（视觉）。
    pub ai_vision_enabled: bool,
    ai_profile_name_input: Entity<TextInput>,
    ai_base_url_input: Entity<TextInput>,
    ai_model_input: Entity<TextInput>,
    ai_api_key_input: Entity<TextInput>,
    /// 长期记忆输入框（每行一条偏好）。
    ai_memory_input: Entity<TextInput>,
    /// 模型档案列表与当前选中档案。
    pub model_settings: ModelSettings,
    /// 对话面板模型菜单是否展开。
    pub model_menu_open: bool,
    /// 设置页拉取到的模型 id 列表。
    pub ai_models: Vec<String>,
    /// 拉取模型列表失败时的错误文本。
    pub ai_models_error: Option<String>,
    /// 模型列表是否正在加载。
    pub ai_models_loading: bool,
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
    levels_black_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    levels_black_dragging: bool,
    levels_white_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    levels_white_dragging: bool,
    levels_gamma_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    levels_gamma_dragging: bool,
    curve_shadows_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    curve_shadows_dragging: bool,
    curve_midtones_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    curve_midtones_dragging: bool,
    curve_highlights_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    curve_highlights_dragging: bool,
    detail_sharpen_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    detail_sharpen_dragging: bool,
    detail_denoise_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    detail_denoise_dragging: bool,
    cutout_tolerance_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    cutout_tolerance_dragging: bool,
    cutout_feather_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    cutout_feather_dragging: bool,
    tone_shadows_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    tone_shadows_dragging: bool,
    tone_highlights_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    tone_highlights_dragging: bool,
    crop_mode: bool,
    crop_selection: Option<Crop>,
    crop_anchor: Option<(f32, f32)>,
    crop_dragging: bool,
    crop_ratio: CropRatio,
    erase_mode: bool,
    erase_selection: Option<Crop>,
    erase_anchor: Option<(f32, f32)>,
    erase_dragging: bool,
    region_mode: bool,
    region_selection: Option<Crop>,
    region_anchor: Option<(f32, f32)>,
    region_dragging: bool,
    region_index: usize,
    region_exposure_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    region_feather_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    region_exposure_dragging: bool,
    region_feather_dragging: bool,
    beauty_smooth_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    beauty_smooth_dragging: bool,
    beauty_whiten_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    beauty_whiten_dragging: bool,
    beauty_tone_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    beauty_tone_dragging: bool,
    beauty_blemish_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    beauty_blemish_dragging: bool,
    face_slim_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    face_slim_dragging: bool,
    face_eyes_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    face_eyes_dragging: bool,
    face_nose_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    face_nose_dragging: bool,
    face_chin_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    face_chin_dragging: bool,
    document_revision: u64,
    status_message: Option<String>,
    window_title: String,
    settings: Settings,
    system_dark: bool,
    settings_open: bool,
    sidebar_category: SidebarCategory,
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
        let model_settings = settings::load_model_settings();
        let ai_vision_enabled = model_settings
            .active()
            .map(|profile| profile.supports_vision)
            .unwrap_or(true);
        let llm_config =
            settings::effective_model_config(&model_settings, |key| std::env::var_os(key));
        let chat_sessions = chat_sessions::load_chat_sessions();
        let initial_memory = load_memory();
        let initial_skills = load_skills();
        let mut chat = ChatState::default();
        let (initial_messages, initial_history) = match chat_sessions.session_for("") {
            Some(active) => (
                chat_messages_from_session(&active.messages),
                llm_history_from_session(&active.messages),
            ),
            None => (Vec::new(), Vec::new()),
        };
        chat.messages = initial_messages;
        let chat_controller = Arc::new(Mutex::new(ChatController::new(
            llm_config,
            Box::new(OpenAiClient::new()),
            Box::new(SessionToolExecutor::new(session.clone())),
        )));
        {
            let mut controller = chat_controller
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            controller.set_skills(initial_skills);
            controller.set_memory(initial_memory.clone());
            controller.set_history(initial_history);
        }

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

        let initial_profile = model_settings.active().cloned().unwrap_or_else(|| {
            ModelProfile::from_llm_config(
                settings::DEFAULT_PROFILE_ID,
                settings::DEFAULT_PROFILE_NAME,
                &LlmConfig::default(),
            )
        });
        let ai_profile_name_input = make_ai_input(
            cx,
            "ai-profile-name-input",
            "档案名称",
            &initial_profile.name,
            false,
            palette,
            app_weak.clone(),
        );
        let ai_base_url_input = make_ai_input(
            cx,
            "ai-base-url-input",
            "https://api.openai.com/v1",
            &initial_profile.base_url,
            false,
            palette,
            app_weak.clone(),
        );
        let ai_model_input = make_ai_input(
            cx,
            "ai-model-input",
            "gpt-4o-mini",
            &initial_profile.model,
            false,
            palette,
            app_weak.clone(),
        );
        let ai_api_key_input = make_ai_input(
            cx,
            "ai-api-key-input",
            "API Key",
            &initial_profile.api_key,
            true,
            palette,
            app_weak.clone(),
        );
        let ai_memory_input = make_ai_input(
            cx,
            "ai-memory-input",
            "每行一条偏好，例如：喜欢明亮通透的风格",
            &initial_memory,
            false,
            palette,
            app_weak,
        );

        Self {
            image,
            session,
            chat,
            chat_controller,
            cancel_flag: Arc::new(AtomicBool::new(false)),
            chat_input,
            chat_sessions,
            chat_session_key: String::new(),
            ai_vision_enabled,
            ai_profile_name_input,
            ai_base_url_input,
            ai_model_input,
            ai_api_key_input,
            ai_memory_input,
            model_settings,
            model_menu_open: false,
            ai_models: Vec::new(),
            ai_models_error: None,
            ai_models_loading: false,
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
            levels_black_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            levels_black_dragging: false,
            levels_white_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            levels_white_dragging: false,
            levels_gamma_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            levels_gamma_dragging: false,
            curve_shadows_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            curve_shadows_dragging: false,
            curve_midtones_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            curve_midtones_dragging: false,
            curve_highlights_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            curve_highlights_dragging: false,
            detail_sharpen_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            detail_sharpen_dragging: false,
            detail_denoise_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            detail_denoise_dragging: false,
            cutout_tolerance_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            cutout_tolerance_dragging: false,
            cutout_feather_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            cutout_feather_dragging: false,
            tone_shadows_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            tone_shadows_dragging: false,
            tone_highlights_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            tone_highlights_dragging: false,
            crop_mode: false,
            crop_selection: None,
            crop_anchor: None,
            crop_dragging: false,
            crop_ratio: CropRatio::Free,
            erase_mode: false,
            erase_selection: None,
            erase_anchor: None,
            erase_dragging: false,
            region_mode: false,
            region_selection: None,
            region_anchor: None,
            region_dragging: false,
            region_index: 0,
            region_exposure_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            region_feather_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            region_exposure_dragging: false,
            region_feather_dragging: false,
            beauty_smooth_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            beauty_smooth_dragging: false,
            beauty_whiten_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            beauty_whiten_dragging: false,
            beauty_tone_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            beauty_tone_dragging: false,
            beauty_blemish_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            beauty_blemish_dragging: false,
            face_slim_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            face_slim_dragging: false,
            face_eyes_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            face_eyes_dragging: false,
            face_nose_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            face_nose_dragging: false,
            face_chin_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            face_chin_dragging: false,
            document_revision: 0,
            status_message: None,
            window_title: APP_NAME.to_string(),
            settings,
            system_dark,
            settings_open: false,
            sidebar_category: SidebarCategory::Basic,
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
        self.ai_profile_name_input
            .update(cx, |input, cx| input.set_palette(palette, cx));
        self.ai_base_url_input
            .update(cx, |input, cx| input.set_palette(palette, cx));
        self.ai_model_input
            .update(cx, |input, cx| input.set_palette(palette, cx));
        self.ai_api_key_input
            .update(cx, |input, cx| input.set_palette(palette, cx));
        self.ai_memory_input
            .update(cx, |input, cx| input.set_palette(palette, cx));
    }

    pub(crate) fn open_settings(&mut self, cx: &mut Context<Self>) {
        self.settings_open = true;
        self.reload_ai_inputs(cx);
        self.ai_save_status = None;
        self.ai_models.clear();
        self.ai_models_error = None;
        self.ai_models_loading = false;
        self.model_menu_open = false;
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

    /// 用当前选中档案（无档案时用默认值）重新填充 AI 设置页四个输入框。
    fn reload_ai_inputs(&mut self, cx: &mut Context<Self>) {
        let profile = self.model_settings.active().cloned().unwrap_or_else(|| {
            ModelProfile::from_llm_config(
                settings::DEFAULT_PROFILE_ID,
                settings::DEFAULT_PROFILE_NAME,
                &LlmConfig::default(),
            )
        });
        self.ai_profile_name_input
            .update(cx, |input, cx| input.set_value(&profile.name, cx));
        self.ai_base_url_input
            .update(cx, |input, cx| input.set_value(&profile.base_url, cx));
        self.ai_model_input
            .update(cx, |input, cx| input.set_value(&profile.model, cx));
        self.ai_api_key_input
            .update(cx, |input, cx| input.set_value(&profile.api_key, cx));
        self.ai_vision_enabled = profile.supports_vision;
    }

    fn current_ai_draft(&self, cx: &Context<Self>) -> AiSettingsDraft {
        AiSettingsDraft {
            base_url: self.ai_base_url_input.read(cx).value().to_string(),
            model: self.ai_model_input.read(cx).value().to_string(),
            api_key: self.ai_api_key_input.read(cx).value().to_string(),
        }
    }

    /// 重新解析生效配置并更新对话控制器。
    fn apply_effective_model_config(&self) {
        let effective = settings::effective_model_config(&self.model_settings, |key| {
            std::env::var_os(key)
        });
        self.chat_controller
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .set_config(effective);
    }

    /// 保存模型档案到 settings.json 并立即应用（切换/新建/删除后调用）。
    fn persist_and_apply_model_settings(&mut self, cx: &mut Context<Self>) {
        match settings::save_model_settings(&self.model_settings) {
            Ok(()) => {
                self.apply_effective_model_config();
                self.ai_save_status = None;
            }
            Err(error) => {
                self.ai_save_status = Some(Err(format!("保存配置失败：{error}")));
            }
        }
        self.reload_ai_inputs(cx);
        self.ai_models.clear();
        self.ai_models_error = None;
        self.ai_models_loading = false;
        cx.notify();
    }

    pub(crate) fn toggle_model_menu(&mut self, cx: &mut Context<Self>) {
        self.model_menu_open = !self.model_menu_open;
        cx.notify();
    }

    /// 切换当前模型档案、持久化并立即更新控制器配置。
    pub(crate) fn select_model_profile(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.model_settings.set_active(id) {
            return;
        }
        self.persist_and_apply_model_settings(cx);
        self.model_menu_open = false;
        cx.notify();
    }

    /// 以当前输入框的值（校验失败时用当前选中档案）复制出新档案并设为选中。
    pub(crate) fn new_model_profile(&mut self, cx: &mut Context<Self>) {
        let draft = self.current_ai_draft(cx);
        let config = draft
            .validate()
            .unwrap_or_else(|_| self.model_settings.active_config());
        let id = self.model_settings.new_profile_id();
        let profile = ModelProfile {
            id: id.clone(),
            name: "新档案".to_string(),
            base_url: config.base_url,
            model: config.model,
            api_key: config.api_key,
            supports_vision: self.ai_vision_enabled,
        };
        self.model_settings.upsert_profile(profile);
        self.model_settings.set_active(&id);
        self.persist_and_apply_model_settings(cx);
    }

    /// 删除当前选中档案；仅剩一个档案时拒绝删除并提示。
    pub(crate) fn delete_model_profile(&mut self, cx: &mut Context<Self>) {
        if self.model_settings.profiles.len() <= 1 {
            self.ai_save_status = Some(Err("至少保留一个模型档案".to_string()));
            cx.notify();
            return;
        }
        let Some(active_id) = self.model_settings.active().map(|profile| profile.id.clone())
        else {
            self.ai_save_status = Some(Err("至少保留一个模型档案".to_string()));
            cx.notify();
            return;
        };
        if !self.model_settings.remove_profile(&active_id) {
            return;
        }
        self.persist_and_apply_model_settings(cx);
    }

    pub(crate) fn choose_model_from_list(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(model) = self.ai_models.get(index).cloned() else {
            return;
        };
        self.ai_model_input
            .update(cx, |input, cx| input.set_value(&model, cx));
        cx.notify();
    }

    /// 用当前输入值校验并解析生效配置，后台拉取模型列表。
    pub(crate) fn fetch_models(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.ai_models_loading {
            return;
        }
        let draft = self.current_ai_draft(cx);
        let config = match draft.validate() {
            Ok(config) => config,
            Err(error) => {
                self.ai_models.clear();
                self.ai_models_error = Some(error);
                cx.notify();
                return;
            }
        };
        let resolved = settings::resolve_llm_config(&config, |key| std::env::var_os(key));
        self.ai_models.clear();
        self.ai_models_error = None;
        self.ai_models_loading = true;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { list_models(&resolved) })
                .await;
            this.update_in(cx, |app, _window, cx| {
                app.finish_fetch_models(result, cx);
            })
            .ok();
        })
        .detach();
    }

    fn finish_fetch_models(
        &mut self,
        result: std::result::Result<Vec<String>, String>,
        cx: &mut Context<Self>,
    ) {
        self.ai_models_loading = false;
        match result {
            Ok(models) => {
                self.ai_models = models;
                self.ai_models_error = None;
            }
            Err(error) => {
                self.ai_models.clear();
                self.ai_models_error = Some(error);
            }
        }
        cx.notify();
    }

    pub(crate) fn save_ai_settings(&mut self, cx: &mut Context<Self>) {
        let draft = self.current_ai_draft(cx);
        let config = match draft.validate() {
            Ok(config) => config,
            Err(message) => {
                self.ai_save_status = Some(Err(message));
                cx.notify();
                return;
            }
        };
        let name = match validate_profile_name(self.ai_profile_name_input.read(cx).value()) {
            Ok(name) => name,
            Err(message) => {
                self.ai_save_status = Some(Err(message));
                cx.notify();
                return;
            }
        };
        let mut profile = match self.model_settings.active().cloned() {
            Some(profile) => profile,
            None => ModelProfile::from_llm_config(
                self.model_settings
                    .active_id
                    .clone()
                    .unwrap_or_else(|| settings::DEFAULT_PROFILE_ID.to_string()),
                settings::DEFAULT_PROFILE_NAME,
                &LlmConfig::default(),
            ),
        };
        profile.name = name;
        profile.base_url = config.base_url;
        profile.model = config.model;
        profile.api_key = config.api_key;
        profile.supports_vision = self.ai_vision_enabled;
        self.model_settings.upsert_profile(profile);
        match settings::save_model_settings(&self.model_settings) {
            Ok(()) => {
                self.apply_effective_model_config();
                self.reload_ai_inputs(cx);
                let notes = self.ai_memory_input.read(cx).value().trim().to_string();
                match memory::save_memory(&notes) {
                    Ok(()) => {
                        self.chat_controller
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner())
                            .set_memory(notes);
                        self.ai_save_status = Some(Ok(()));
                    }
                    Err(error) => {
                        self.ai_save_status = Some(Err(format!("保存记忆失败：{error}")));
                    }
                }
            }
            Err(error) => {
                self.ai_save_status = Some(Err(format!("保存配置失败：{error}")));
            }
        }
        cx.notify();
    }

    /// 切换当前档案的图片输入（视觉）开关；保存设置时随档案写入。
    pub(crate) fn toggle_vision(&mut self, cx: &mut Context<Self>) {
        self.ai_vision_enabled = !self.ai_vision_enabled;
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

    /// 通知会话开始交互（滑块拖拽），期间参数变化合并为一条历史。
    fn begin_session_interaction(&self) {
        let mut guard = self.lock_session();
        if let Some(session) = guard.as_mut() {
            session.begin_interaction();
        }
    }

    /// 通知会话结束交互，参数有变化时记录一条历史。
    fn end_session_interaction(&self) {
        let mut guard = self.lock_session();
        if let Some(session) = guard.as_mut() {
            session.end_interaction();
        }
    }

    /// 当前焦点是否落在任一文本输入框内（用于保护输入框内的撤销/重做）。
    fn input_focused(&self, window: &Window, cx: &gpui::App) -> bool {
        let Some(focused) = window.focused(cx) else {
            return false;
        };
        [
            &self.chat_input,
            &self.ai_profile_name_input,
            &self.ai_base_url_input,
            &self.ai_model_input,
            &self.ai_api_key_input,
            &self.ai_memory_input,
        ]
        .into_iter()
        .any(|input| input.read(cx).handle() == focused)
    }

    /// 撤销/重做成功后的公共收尾：替换共享文档、递增修订号、尺寸变化时重置视图并退出裁剪。
    fn finish_history_step(
        &mut self,
        rendered: ImageDocument,
        message: &str,
        cx: &mut Context<Self>,
    ) {
        let rendered_size = rendered.dimensions();
        let size_changed = {
            let mut guard = self
                .image
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let changed = guard.as_ref().map(ImageDocument::dimensions) != Some(rendered_size);
            *guard = Some(rendered);
            changed
        };
        self.document_revision = self.document_revision.wrapping_add(1);
        if size_changed {
            self.preview.reset_view();
            self.exit_crop_mode();
        }
        self.status_message = Some(message.to_string());
        cx.notify();
    }

    /// 撤销上一步参数修改并刷新预览；对话生成中忽略。
    pub(crate) fn undo(&mut self, cx: &mut Context<Self>) {
        if self.chat.is_busy {
            return;
        }
        let rendered = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            if !session.undo() {
                return;
            }
            session.render()
        };
        self.finish_history_step(rendered, "已撤销", cx);
    }

    /// 重做上一步被撤销的参数修改并刷新预览；对话生成中忽略。
    pub(crate) fn redo(&mut self, cx: &mut Context<Self>) {
        if self.chat.is_busy {
            return;
        }
        let rendered = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            if !session.redo() {
                return;
            }
            session.render()
        };
        self.finish_history_step(rendered, "已重做", cx);
    }

    fn on_undo(&mut self, _: &Undo, window: &mut Window, cx: &mut Context<Self>) {
        if self.input_focused(window, cx) {
            return;
        }
        self.undo(cx);
    }

    fn on_redo(&mut self, _: &Redo, window: &mut Window, cx: &mut Context<Self>) {
        if self.input_focused(window, cx) {
            return;
        }
        self.redo(cx);
    }

    fn on_save_image(&mut self, _: &SaveImage, window: &mut Window, cx: &mut Context<Self>) {
        self.save_image_dialog(window, cx);
    }

    /// 显式另存为：无图时只提示不弹框；有图时询问路径并在后台渲染、保存当前结果。
    pub(crate) fn save_image_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.has_session() {
            self.status_message = Some("尚未打开图片".to_string());
            cx.notify();
            return;
        }
        let original_path = self
            .lock_session()
            .as_ref()
            .and_then(|session| session.original().path.clone());
        let fallback_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let (dir, name) = save_helpers::save_dialog_defaults(original_path.as_deref(), &fallback_dir);
        let prompt = cx.prompt_for_new_path(&dir, Some(&name));
        let session = Arc::clone(&self.session);
        cx.spawn_in(window, async move |this, cx| {
            let path = match prompt.await {
                Ok(Ok(Some(path))) => path,
                Ok(Ok(None)) | Err(_) => return,
                Ok(Err(error)) => {
                    let message = format!("保存失败：{error:#}");
                    this.update_in(cx, |app, _window, cx| {
                        app.status_message = Some(message);
                        cx.notify();
                    })
                    .ok();
                    return;
                }
            };
            let save_path = path.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let rendered = {
                        let guard = session
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner());
                        let Some(session) = guard.as_ref() else {
                            return Err("尚未打开图片".to_string());
                        };
                        session.render()
                    };
                    crate::engine::save_rgba(&rendered.pixels, &save_path)
                })
                .await;
            let message = match result {
                Ok(()) => format!("已保存到 {}", path.display()),
                Err(error) => format!("保存失败：{error}"),
            };
            this.update_in(cx, |app, _window, cx| {
                app.status_message = Some(message);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(crate) fn send_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.chat.is_busy {
            return;
        }
        let text = self.chat_input.read(cx).value().trim().to_string();
        if text.is_empty() {
            return;
        }
        let first_message = self
            .chat_sessions
            .session_for(&self.chat_session_key)
            .is_none_or(|session| session.messages.is_empty());
        self.chat.push_user(text.clone());
        if first_message {
            let title = ChatSessions::auto_title(&text);
            self.chat_sessions.ensure_session(&self.chat_session_key).title = title;
        }
        self.write_chat_to_current_session();
        self.save_chat_sessions_best_effort();
        self.chat.is_busy = true;
        self.cancel_flag.store(false, Ordering::SeqCst);
        self.chat.begin_streaming();
        self.chat_input.update(cx, |input, cx| {
            input.set_value("", cx);
            input.set_disabled(true, cx);
        });
        let handle = self.chat_input.read(cx).handle();
        window.focus(&handle, cx);
        cx.notify();

        let controller = Arc::clone(&self.chat_controller);
        let cancel = Arc::clone(&self.cancel_flag);
        let image = Arc::clone(&self.image);
        let vision_enabled = self.ai_vision_enabled;
        let (tx, rx) = channel::<ChatStreamEvent>();
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .spawn(async move {
                    let image_url = if vision_enabled {
                        let document = {
                            let guard = image
                                .lock()
                                .unwrap_or_else(|poisoned| poisoned.into_inner());
                            guard.clone()
                        };
                        document.and_then(|document| vision::preview_data_url(&document).ok())
                    } else {
                        None
                    };
                    let mut guard = controller
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let sent_image = image_url.is_some();
                    let outcome = guard
                        .send_stream_with_image(
                            &text,
                            image_url.as_deref(),
                            &mut |delta| {
                                let _ = tx.send(ChatStreamEvent::Delta(delta.to_string()));
                            },
                            &|| cancel.load(Ordering::SeqCst),
                        )
                        .map_err(|error| match vision::failure_hint(&error, sent_image) {
                            Some(hint) => format!("{error}{hint}"),
                            None => error,
                        });
                    let steps = guard.steps().to_vec();
                    let _ = tx.send(ChatStreamEvent::Done(outcome.map(|text| (text, steps))));
                })
                .detach();
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(30))
                    .await;
                while let Ok(event) = rx.try_recv() {
                    match event {
                        ChatStreamEvent::Delta(delta) => {
                            if this
                                .update_in(cx, |app, _window, cx| {
                                    app.chat.append_streaming(&delta);
                                    cx.notify();
                                })
                                .is_err()
                            {
                                return;
                            }
                        }
                        ChatStreamEvent::Done(result) => {
                            let _ = this.update_in(cx, |app, window, cx| {
                                app.finish_chat(result, window, cx);
                            });
                            return;
                        }
                    }
                }
            }
        })
        .detach();
    }

    /// 请求取消当前流式生成；后台任务在下一个取消检查点停止。
    pub(crate) fn cancel_chat(&mut self, cx: &mut Context<Self>) {
        self.cancel_flag.store(true, Ordering::SeqCst);
        cx.notify();
    }

    fn finish_chat(
        &mut self,
        result: std::result::Result<(String, Vec<ExecutedStep>), String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.chat.is_busy = false;
        self.chat_input
            .update(cx, |input, cx| input.set_disabled(false, cx));
        let handle = self.chat_input.read(cx).handle();
        window.focus(&handle, cx);
        let _ = self.chat.take_streaming();
        match result {
            Ok((text, steps)) => self.chat.push_assistant(text, steps),
            Err(error) => self.chat.push_system(error),
        }
        self.write_chat_to_current_session();
        self.save_chat_sessions_best_effort();
        self.sync_preview_from_session();
        cx.notify();
    }

    /// 把当前面板消息写回当前键对应的会话（只在消息非空时创建会话记录）。
    fn write_chat_to_current_session(&mut self) {
        if self.chat.messages.is_empty() {
            return;
        }
        let key = self.chat_session_key.clone();
        let messages = session_messages_from_chat(&self.chat.messages);
        self.chat_sessions.ensure_session(&key).messages = messages;
    }

    /// 装载指定键的会话消息到面板并重建控制器历史。
    fn load_session_into_chat(&mut self, key: &str) {
        let (messages, history) = match self.chat_sessions.session_for(key) {
            Some(active) => (
                chat_messages_from_session(&active.messages),
                llm_history_from_session(&active.messages),
            ),
            None => (Vec::new(), Vec::new()),
        };
        self.chat.messages = messages;
        self.chat.streaming.clear();
        self.chat_controller
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .set_history(history);
    }

    /// 保存会话到 sessions.json；失败忽略，不阻塞对话。
    fn save_chat_sessions_best_effort(&self) {
        let _ = chat_sessions::save_chat_sessions(&self.chat_sessions);
    }

    fn exit_crop_mode(&mut self) {
        self.crop_mode = false;
        self.crop_selection = None;
        self.crop_anchor = None;
        self.crop_dragging = false;
        self.crop_ratio = CropRatio::Free;
        self.erase_mode = false;
        self.erase_selection = None;
        self.erase_anchor = None;
        self.erase_dragging = false;
        self.region_mode = false;
        self.region_selection = None;
        self.region_anchor = None;
        self.region_dragging = false;
        self.region_exposure_dragging = false;
        self.region_feather_dragging = false;
        self.angle_dragging = false;
        self.exposure_dragging = false;
        self.wb_temperature_dragging = false;
        self.wb_tint_dragging = false;
        self.levels_black_dragging = false;
        self.levels_white_dragging = false;
        self.levels_gamma_dragging = false;
        self.curve_shadows_dragging = false;
        self.curve_midtones_dragging = false;
        self.curve_highlights_dragging = false;
        self.detail_sharpen_dragging = false;
        self.detail_denoise_dragging = false;
        self.cutout_tolerance_dragging = false;
        self.cutout_feather_dragging = false;
        self.tone_shadows_dragging = false;
        self.tone_highlights_dragging = false;
        self.beauty_smooth_dragging = false;
        self.beauty_whiten_dragging = false;
        self.beauty_tone_dragging = false;
        self.beauty_blemish_dragging = false;
        self.face_slim_dragging = false;
        self.face_eyes_dragging = false;
        self.face_nose_dragging = false;
        self.face_chin_dragging = false;
        self.reset_sidebar_after_mode_exit();
    }

    /// 退出裁剪/修复/区域模式后，若左栏仍停留在模式类别则复位到「基础」。
    fn reset_sidebar_after_mode_exit(&mut self) {
        if matches!(
            self.sidebar_category,
            SidebarCategory::Crop | SidebarCategory::Repair | SidebarCategory::Region
        ) {
            self.sidebar_category = SidebarCategory::Basic;
            if let Some(tab) = SidebarCategory::Basic.default_tab() {
                self.adjust_tab = tab;
            }
        }
    }

    /// 选择左侧栏分类：模式类别进入对应画布模式，其它类别退出模式并切换子页签。
    pub(crate) fn select_sidebar_category(
        &mut self,
        category: SidebarCategory,
        cx: &mut Context<Self>,
    ) {
        match category {
            SidebarCategory::Crop => {
                self.enter_crop_mode(cx);
                if self.crop_mode {
                    self.sidebar_category = SidebarCategory::Crop;
                }
            }
            SidebarCategory::Repair => {
                self.enter_erase_mode(cx);
                if self.erase_mode {
                    self.sidebar_category = SidebarCategory::Repair;
                }
            }
            SidebarCategory::Region => {
                self.enter_region_mode(cx);
                if self.region_mode {
                    self.sidebar_category = SidebarCategory::Region;
                }
            }
            _ => {
                self.exit_crop_mode();
                self.cancel_erase(cx);
                self.exit_region_mode();
                self.sidebar_category = category;
                if !category.tabs().contains(&self.adjust_tab)
                    && let Some(tab) = category.default_tab()
                {
                    self.adjust_tab = tab;
                }
                cx.notify();
            }
        }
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
                let key = document
                    .path
                    .as_ref()
                    .map(|path| path.to_string_lossy().into_owned())
                    .unwrap_or_default();
                self.write_chat_to_current_session();
                self.save_chat_sessions_best_effort();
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
                self.levels_black_dragging = false;
                self.levels_white_dragging = false;
                self.levels_gamma_dragging = false;
                self.curve_shadows_dragging = false;
                self.curve_midtones_dragging = false;
                self.curve_highlights_dragging = false;
                self.detail_sharpen_dragging = false;
                self.detail_denoise_dragging = false;
                self.cutout_tolerance_dragging = false;
                self.cutout_feather_dragging = false;
                self.tone_shadows_dragging = false;
                self.tone_highlights_dragging = false;
                self.beauty_smooth_dragging = false;
                self.beauty_whiten_dragging = false;
                self.beauty_tone_dragging = false;
                self.beauty_blemish_dragging = false;
                self.face_slim_dragging = false;
                self.face_eyes_dragging = false;
                self.face_nose_dragging = false;
                self.face_chin_dragging = false;
                self.crop_mode = false;
                self.crop_selection = None;
                self.crop_anchor = None;
                self.crop_dragging = false;
                self.crop_ratio = CropRatio::Free;
                self.erase_mode = false;
                self.erase_selection = None;
                self.erase_anchor = None;
                self.erase_dragging = false;
                self.region_mode = false;
                self.region_selection = None;
                self.region_anchor = None;
                self.region_dragging = false;
                self.region_index = 0;
                self.region_exposure_dragging = false;
                self.region_feather_dragging = false;
                self.document_revision = self.document_revision.wrapping_add(1);
                self.preview.reset_view();
                if let Some(old) = self.preview_texture.take() {
                    cx.drop_image(old.image, Some(window));
                }
                self.chat_session_key = key.clone();
                self.load_session_into_chat(&key);
                self.save_chat_sessions_best_effort();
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
        self.region_selection = None;
        self.region_anchor = None;
        self.region_dragging = false;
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
        self.begin_session_interaction();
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
            self.end_session_interaction();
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
        self.end_session_interaction();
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
        self.erase_mode = false;
        self.erase_selection = None;
        self.erase_anchor = None;
        self.erase_dragging = false;
        self.exit_region_mode();
        self.angle_dragging = false;
        self.preview.end_drag();
        self.sidebar_category = SidebarCategory::Crop;
        cx.notify();
    }

    pub(crate) fn enter_erase_mode(&mut self, cx: &mut Context<Self>) {
        if !self.has_session() {
            return;
        }
        self.erase_mode = true;
        self.crop_mode = false;
        self.crop_selection = None;
        self.crop_anchor = None;
        self.crop_dragging = false;
        self.exit_region_mode();
        self.erase_selection = None;
        self.erase_anchor = None;
        self.erase_dragging = false;
        self.angle_dragging = false;
        self.preview.end_drag();
        self.sidebar_category = SidebarCategory::Repair;
        cx.notify();
    }

    pub(crate) fn cancel_erase(&mut self, cx: &mut Context<Self>) {
        if !self.erase_mode {
            return;
        }
        self.erase_mode = false;
        self.erase_selection = None;
        self.erase_anchor = None;
        self.erase_dragging = false;
        self.reset_sidebar_after_mode_exit();
        cx.notify();
    }

    pub(crate) fn confirm_erase(&mut self, cx: &mut Context<Self>) {
        if !self.has_session() {
            return;
        }
        let Some(selection) = self.erase_selection else {
            self.status_message = Some("请先在画布上拖拽选择擦除区域".to_string());
            cx.notify();
            return;
        };
        let outcome: std::result::Result<ImageDocument, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            let region = EraseRegion::new(
                selection.x,
                selection.y,
                selection.width,
                selection.height,
            );
            match session.set_erase(Some(region)) {
                Ok(()) => Ok(session.render()),
                Err(error) => Err(format!("擦除失败：{error}")),
            }
        };
        match outcome {
            Ok(rendered) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                self.erase_mode = false;
                self.erase_selection = None;
                self.erase_anchor = None;
                self.erase_dragging = false;
                self.status_message = Some("擦除修复已应用".to_string());
                self.reset_sidebar_after_mode_exit();
            }
            Err(message) => {
                self.status_message = Some(message);
            }
        }
        cx.notify();
    }

    pub(crate) fn enter_region_mode(&mut self, cx: &mut Context<Self>) {
        if !self.has_session() {
            return;
        }
        self.crop_mode = false;
        self.crop_selection = None;
        self.crop_anchor = None;
        self.crop_dragging = false;
        self.crop_ratio = CropRatio::Free;
        self.erase_mode = false;
        self.erase_selection = None;
        self.erase_anchor = None;
        self.erase_dragging = false;
        self.region_mode = true;
        self.region_selection = None;
        self.region_anchor = None;
        self.region_dragging = false;
        self.angle_dragging = false;
        self.preview.end_drag();
        self.sidebar_category = SidebarCategory::Region;
        cx.notify();
    }

    pub(crate) fn cancel_region(&mut self, cx: &mut Context<Self>) {
        if !self.region_mode {
            return;
        }
        self.exit_region_mode();
        cx.notify();
    }

    /// 退出区域选区模式：清模式标志、选区与拖动，保留当前图层索引。
    pub(crate) fn exit_region_mode(&mut self) {
        let was_active = self.region_mode;
        self.region_mode = false;
        self.region_selection = None;
        self.region_anchor = None;
        self.region_dragging = false;
        if was_active {
            self.reset_sidebar_after_mode_exit();
        }
    }

    pub(crate) fn confirm_region(&mut self, cx: &mut Context<Self>) {
        if !self.has_session() {
            return;
        }
        let Some(selection) = self.region_selection else {
            self.status_message = Some("请先在画布上拖拽选择区域".to_string());
            cx.notify();
            return;
        };
        let index = self.region_index.min(MAX_REGION_LAYERS - 1);
        let outcome: std::result::Result<ImageDocument, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            let current = session.params().regions[index];
            let layer = RegionLayer {
                enabled: true,
                x: selection.x,
                y: selection.y,
                width: selection.width,
                height: selection.height,
                ..current
            };
            match session.set_region_layer(index, layer) {
                Ok(()) => Ok(session.render()),
                Err(error) => Err(format!("区域设置失败：{error}")),
            }
        };
        match outcome {
            Ok(rendered) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                self.exit_region_mode();
                self.status_message = Some("区域已应用".to_string());
            }
            Err(message) => {
                self.status_message = Some(message);
            }
        }
        cx.notify();
    }

    /// 切换当前编辑区域图层（仅界面状态，不修改参数）。
    pub(crate) fn set_region_index(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= MAX_REGION_LAYERS || self.region_index == index {
            return;
        }
        self.region_index = index;
        cx.notify();
    }

    /// 把当前区域图层写入编辑会话并重渲染共享文档。
    pub(crate) fn set_region_layer(&mut self, layer: RegionLayer, cx: &mut Context<Self>) {
        let index = self.region_index.min(MAX_REGION_LAYERS - 1);
        let outcome: std::result::Result<ImageDocument, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            if session.params().regions[index] == layer {
                return;
            }
            match session.set_region_layer(index, layer) {
                Ok(()) => Ok(session.render()),
                Err(error) => Err(format!("区域设置失败：{error}")),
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

    pub(crate) fn toggle_region_enabled(&mut self, cx: &mut Context<Self>) {
        let Some(current) = self.session_params() else {
            return;
        };
        let index = self.region_index.min(MAX_REGION_LAYERS - 1);
        let layer = current.regions[index];
        self.set_region_layer(
            RegionLayer {
                enabled: !layer.enabled,
                ..layer
            },
            cx,
        );
    }

    pub(crate) fn toggle_region_invert(&mut self, cx: &mut Context<Self>) {
        let Some(current) = self.session_params() else {
            return;
        };
        let index = self.region_index.min(MAX_REGION_LAYERS - 1);
        let layer = current.regions[index];
        self.set_region_layer(
            RegionLayer {
                invert: !layer.invert,
                ..layer
            },
            cx,
        );
    }

    pub(crate) fn set_region_shape(&mut self, shape: RegionShape, cx: &mut Context<Self>) {
        let Some(current) = self.session_params() else {
            return;
        };
        let index = self.region_index.min(MAX_REGION_LAYERS - 1);
        let layer = current.regions[index];
        self.set_region_layer(RegionLayer { shape, ..layer }, cx);
    }

    pub(crate) fn clear_regions(&mut self, cx: &mut Context<Self>) {
        let rendered = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            if session.params().regions == [RegionLayer::default(); MAX_REGION_LAYERS] {
                return;
            }
            session.clear_regions();
            session.render()
        };
        *self
            .image
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
        self.document_revision = self.document_revision.wrapping_add(1);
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
        self.reset_sidebar_after_mode_exit();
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
                self.region_selection = None;
                self.region_anchor = None;
                self.region_dragging = false;
                self.status_message = Some("裁剪已应用".to_string());
                self.reset_sidebar_after_mode_exit();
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
        self.begin_session_interaction();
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
            self.end_session_interaction();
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
        self.end_session_interaction();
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

    /// 把滤镜预设写入编辑会话并重渲染共享文档（重复点击当前预设不记历史）。
    pub(crate) fn set_filter(&mut self, preset: FilterPreset, cx: &mut Context<Self>) {
        let outcome: std::result::Result<ImageDocument, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            if session.params().filter == preset {
                return;
            }
            match session.set_filter(preset) {
                Ok(()) => Ok(session.render()),
                Err(error) => Err(format!("滤镜设置失败：{error}")),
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
        self.begin_session_interaction();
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
            self.end_session_interaction();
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
        self.end_session_interaction();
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
        self.begin_session_interaction();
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
            self.end_session_interaction();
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
        self.end_session_interaction();
    }

    /// 把色阶参数写入编辑会话并重渲染共享文档（绝对参数，失败不改图）。
    pub(crate) fn set_levels(&mut self, levels: Levels, cx: &mut Context<Self>) {
        let outcome: std::result::Result<ImageDocument, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            if session.params().levels == levels {
                return;
            }
            match session.set_levels(levels) {
                Ok(()) => Ok(session.render()),
                Err(error) => Err(format!("色阶设置失败：{error}")),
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

    /// 重置色阶为默认参数并刷新预览；无变化时也刷新界面。
    pub(crate) fn reset_levels(&mut self, cx: &mut Context<Self>) {
        self.levels_black_dragging = false;
        self.levels_white_dragging = false;
        self.levels_gamma_dragging = false;
        let outcome: std::result::Result<Option<ImageDocument>, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            let changed = session.params().levels != Levels::default();
            match session.set_levels(Levels::default()) {
                Ok(()) if changed => Ok(Some(session.render())),
                Ok(()) => Ok(None),
                Err(error) => Err(format!("色阶设置失败：{error}")),
            }
        };
        match outcome {
            Ok(Some(rendered)) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                cx.notify();
            }
            Ok(None) => cx.notify(),
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
    }

    /// 基于原图自动计算色阶黑场/白场并应用；失败时在状态栏提示且不改参数。
    pub(crate) fn auto_levels(&mut self, cx: &mut Context<Self>) {
        let outcome: std::result::Result<ImageDocument, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            match session.auto_levels() {
                Ok(()) => Ok(session.render()),
                Err(error) => Err(error),
            }
        };
        match outcome {
            Ok(rendered) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                self.status_message = Some("已自动计算色阶".to_string());
                cx.notify();
            }
            Err(error) => {
                self.status_message = Some(error);
                cx.notify();
            }
        }
    }

    pub(crate) fn on_levels_black_slider_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.session_params() else {
            return;
        };
        self.levels_black_dragging = true;
        self.begin_session_interaction();
        let black_point = levels_bar::black_at_position(
            self.levels_black_slider_bounds.get(),
            event.position.x,
        );
        self.set_levels(
            Levels {
                black_point,
                ..current.levels
            },
            cx,
        );
    }

    pub(crate) fn on_levels_black_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.levels_black_dragging {
            return;
        }
        if !event.dragging() {
            self.levels_black_dragging = false;
            self.end_session_interaction();
            return;
        }
        let Some(current) = self.session_params() else {
            return;
        };
        let black_point = levels_bar::black_at_position(
            self.levels_black_slider_bounds.get(),
            event.position.x,
        );
        self.set_levels(
            Levels {
                black_point,
                ..current.levels
            },
            cx,
        );
    }

    pub(crate) fn on_levels_black_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.levels_black_dragging = false;
        self.end_session_interaction();
    }

    pub(crate) fn on_levels_white_slider_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.session_params() else {
            return;
        };
        self.levels_white_dragging = true;
        self.begin_session_interaction();
        let white_point = levels_bar::white_at_position(
            self.levels_white_slider_bounds.get(),
            event.position.x,
        );
        self.set_levels(
            Levels {
                white_point,
                ..current.levels
            },
            cx,
        );
    }

    pub(crate) fn on_levels_white_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.levels_white_dragging {
            return;
        }
        if !event.dragging() {
            self.levels_white_dragging = false;
            self.end_session_interaction();
            return;
        }
        let Some(current) = self.session_params() else {
            return;
        };
        let white_point = levels_bar::white_at_position(
            self.levels_white_slider_bounds.get(),
            event.position.x,
        );
        self.set_levels(
            Levels {
                white_point,
                ..current.levels
            },
            cx,
        );
    }

    pub(crate) fn on_levels_white_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.levels_white_dragging = false;
        self.end_session_interaction();
    }

    pub(crate) fn on_levels_gamma_slider_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.session_params() else {
            return;
        };
        self.levels_gamma_dragging = true;
        self.begin_session_interaction();
        let gamma = levels_bar::gamma_at_position(
            self.levels_gamma_slider_bounds.get(),
            event.position.x,
        );
        self.set_levels(
            Levels {
                gamma,
                ..current.levels
            },
            cx,
        );
    }

    pub(crate) fn on_levels_gamma_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.levels_gamma_dragging {
            return;
        }
        if !event.dragging() {
            self.levels_gamma_dragging = false;
            self.end_session_interaction();
            return;
        }
        let Some(current) = self.session_params() else {
            return;
        };
        let gamma = levels_bar::gamma_at_position(
            self.levels_gamma_slider_bounds.get(),
            event.position.x,
        );
        self.set_levels(
            Levels {
                gamma,
                ..current.levels
            },
            cx,
        );
    }

    pub(crate) fn on_levels_gamma_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.levels_gamma_dragging = false;
        self.end_session_interaction();
    }

    /// 把细节参数写入编辑会话并重渲染共享文档（绝对参数，失败不改图）。
    pub(crate) fn set_detail(&mut self, detail: Detail, cx: &mut Context<Self>) {
        let outcome: std::result::Result<ImageDocument, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            if session.params().detail == detail {
                return;
            }
            match session.set_detail(detail) {
                Ok(()) => Ok(session.render()),
                Err(error) => Err(format!("细节设置失败：{error}")),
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

    /// 重置细节为默认参数并刷新预览；无变化时也刷新界面。
    pub(crate) fn reset_detail(&mut self, cx: &mut Context<Self>) {
        self.detail_sharpen_dragging = false;
        self.detail_denoise_dragging = false;
        let outcome: std::result::Result<Option<ImageDocument>, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            let changed = session.params().detail != Detail::default();
            match session.set_detail(Detail::default()) {
                Ok(()) if changed => Ok(Some(session.render())),
                Ok(()) => Ok(None),
                Err(error) => Err(format!("细节设置失败：{error}")),
            }
        };
        match outcome {
            Ok(Some(rendered)) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                cx.notify();
            }
            Ok(None) => cx.notify(),
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
    }

    pub(crate) fn on_detail_sharpen_slider_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.session_params() else {
            return;
        };
        self.detail_sharpen_dragging = true;
        self.begin_session_interaction();
        let sharpen_amount = detail_bar::sharpen_at_position(
            self.detail_sharpen_slider_bounds.get(),
            event.position.x,
        );
        self.set_detail(
            Detail {
                sharpen_amount,
                ..current.detail
            },
            cx,
        );
    }

    pub(crate) fn on_detail_sharpen_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.detail_sharpen_dragging {
            return;
        }
        if !event.dragging() {
            self.detail_sharpen_dragging = false;
            self.end_session_interaction();
            return;
        }
        let Some(current) = self.session_params() else {
            return;
        };
        let sharpen_amount = detail_bar::sharpen_at_position(
            self.detail_sharpen_slider_bounds.get(),
            event.position.x,
        );
        self.set_detail(
            Detail {
                sharpen_amount,
                ..current.detail
            },
            cx,
        );
    }

    pub(crate) fn on_detail_sharpen_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.detail_sharpen_dragging = false;
        self.end_session_interaction();
    }

    pub(crate) fn on_detail_denoise_slider_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.session_params() else {
            return;
        };
        self.detail_denoise_dragging = true;
        self.begin_session_interaction();
        let denoise_strength = detail_bar::denoise_at_position(
            self.detail_denoise_slider_bounds.get(),
            event.position.x,
        );
        self.set_detail(
            Detail {
                denoise_strength,
                ..current.detail
            },
            cx,
        );
    }

    pub(crate) fn on_detail_denoise_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.detail_denoise_dragging {
            return;
        }
        if !event.dragging() {
            self.detail_denoise_dragging = false;
            self.end_session_interaction();
            return;
        }
        let Some(current) = self.session_params() else {
            return;
        };
        let denoise_strength = detail_bar::denoise_at_position(
            self.detail_denoise_slider_bounds.get(),
            event.position.x,
        );
        self.set_detail(
            Detail {
                denoise_strength,
                ..current.detail
            },
            cx,
        );
    }

    pub(crate) fn on_detail_denoise_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.detail_denoise_dragging = false;
        self.end_session_interaction();
    }

    /// 把抠图参数写入编辑会话并重渲染共享文档（绝对参数，失败不改图）。
    pub(crate) fn set_cutout(&mut self, cutout: Cutout, cx: &mut Context<Self>) {
        let outcome: std::result::Result<ImageDocument, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            if session.params().cutout == cutout {
                return;
            }
            match session.set_cutout(cutout) {
                Ok(()) => Ok(session.render()),
                Err(error) => Err(format!("抠图设置失败：{error}")),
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

    /// 翻转抠图的启用状态并刷新预览。
    pub(crate) fn toggle_cutout(&mut self, cx: &mut Context<Self>) {
        let Some(current) = self.session_params() else {
            return;
        };
        self.set_cutout(
            Cutout {
                enabled: !current.cutout.enabled,
                ..current.cutout
            },
            cx,
        );
    }

    /// 重置抠图为默认参数并刷新预览；无变化时也刷新界面。
    pub(crate) fn reset_cutout(&mut self, cx: &mut Context<Self>) {
        self.cutout_tolerance_dragging = false;
        self.cutout_feather_dragging = false;
        let outcome: std::result::Result<Option<ImageDocument>, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            let changed = session.params().cutout != Cutout::default();
            match session.set_cutout(Cutout::default()) {
                Ok(()) if changed => Ok(Some(session.render())),
                Ok(()) => Ok(None),
                Err(error) => Err(format!("抠图设置失败：{error}")),
            }
        };
        match outcome {
            Ok(Some(rendered)) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                cx.notify();
            }
            Ok(None) => cx.notify(),
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
    }

    pub(crate) fn on_cutout_tolerance_slider_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.session_params() else {
            return;
        };
        self.cutout_tolerance_dragging = true;
        self.begin_session_interaction();
        let tolerance = cutout_bar::tolerance_at_position(
            self.cutout_tolerance_slider_bounds.get(),
            event.position.x,
        );
        self.set_cutout(
            Cutout {
                tolerance,
                ..current.cutout
            },
            cx,
        );
    }

    pub(crate) fn on_cutout_tolerance_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.cutout_tolerance_dragging {
            return;
        }
        if !event.dragging() {
            self.cutout_tolerance_dragging = false;
            self.end_session_interaction();
            return;
        }
        let Some(current) = self.session_params() else {
            return;
        };
        let tolerance = cutout_bar::tolerance_at_position(
            self.cutout_tolerance_slider_bounds.get(),
            event.position.x,
        );
        self.set_cutout(
            Cutout {
                tolerance,
                ..current.cutout
            },
            cx,
        );
    }

    pub(crate) fn on_cutout_tolerance_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.cutout_tolerance_dragging = false;
        self.end_session_interaction();
    }

    pub(crate) fn on_cutout_feather_slider_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.session_params() else {
            return;
        };
        self.cutout_feather_dragging = true;
        self.begin_session_interaction();
        let feather = cutout_bar::feather_at_position(
            self.cutout_feather_slider_bounds.get(),
            event.position.x,
        );
        self.set_cutout(
            Cutout {
                feather,
                ..current.cutout
            },
            cx,
        );
    }

    pub(crate) fn on_cutout_feather_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.cutout_feather_dragging {
            return;
        }
        if !event.dragging() {
            self.cutout_feather_dragging = false;
            self.end_session_interaction();
            return;
        }
        let Some(current) = self.session_params() else {
            return;
        };
        let feather = cutout_bar::feather_at_position(
            self.cutout_feather_slider_bounds.get(),
            event.position.x,
        );
        self.set_cutout(
            Cutout {
                feather,
                ..current.cutout
            },
            cx,
        );
    }

    pub(crate) fn on_cutout_feather_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.cutout_feather_dragging = false;
        self.end_session_interaction();
    }

    /// 把影调参数写入编辑会话并重渲染共享文档（绝对参数，失败不改图）。
    pub(crate) fn set_tone_mapping(&mut self, tone: ToneMapping, cx: &mut Context<Self>) {
        let outcome: std::result::Result<ImageDocument, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            if session.params().tone == tone {
                return;
            }
            match session.set_tone_mapping(tone) {
                Ok(()) => Ok(session.render()),
                Err(error) => Err(format!("影调调整失败：{error}")),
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

    /// 重置影调为默认参数并刷新预览；无变化时也刷新界面。
    pub(crate) fn reset_tone_mapping(&mut self, cx: &mut Context<Self>) {
        self.tone_shadows_dragging = false;
        self.tone_highlights_dragging = false;
        let outcome: std::result::Result<Option<ImageDocument>, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            let changed = session.params().tone != ToneMapping::default();
            match session.set_tone_mapping(ToneMapping::default()) {
                Ok(()) if changed => Ok(Some(session.render())),
                Ok(()) => Ok(None),
                Err(error) => Err(format!("影调调整失败：{error}")),
            }
        };
        match outcome {
            Ok(Some(rendered)) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                cx.notify();
            }
            Ok(None) => cx.notify(),
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
    }

    pub(crate) fn on_tone_shadows_slider_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.session_params() else {
            return;
        };
        self.tone_shadows_dragging = true;
        self.begin_session_interaction();
        let shadows = tone_bar::tone_at_position(
            self.tone_shadows_slider_bounds.get(),
            event.position.x,
        );
        self.set_tone_mapping(
            ToneMapping {
                shadows,
                ..current.tone
            },
            cx,
        );
    }

    pub(crate) fn on_tone_shadows_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.tone_shadows_dragging {
            return;
        }
        if !event.dragging() {
            self.tone_shadows_dragging = false;
            self.end_session_interaction();
            return;
        }
        let Some(current) = self.session_params() else {
            return;
        };
        let shadows = tone_bar::tone_at_position(
            self.tone_shadows_slider_bounds.get(),
            event.position.x,
        );
        self.set_tone_mapping(
            ToneMapping {
                shadows,
                ..current.tone
            },
            cx,
        );
    }

    pub(crate) fn on_tone_shadows_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.tone_shadows_dragging = false;
        self.end_session_interaction();
    }

    pub(crate) fn on_tone_highlights_slider_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.session_params() else {
            return;
        };
        self.tone_highlights_dragging = true;
        self.begin_session_interaction();
        let highlights = tone_bar::tone_at_position(
            self.tone_highlights_slider_bounds.get(),
            event.position.x,
        );
        self.set_tone_mapping(
            ToneMapping {
                highlights,
                ..current.tone
            },
            cx,
        );
    }

    pub(crate) fn on_tone_highlights_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.tone_highlights_dragging {
            return;
        }
        if !event.dragging() {
            self.tone_highlights_dragging = false;
            self.end_session_interaction();
            return;
        }
        let Some(current) = self.session_params() else {
            return;
        };
        let highlights = tone_bar::tone_at_position(
            self.tone_highlights_slider_bounds.get(),
            event.position.x,
        );
        self.set_tone_mapping(
            ToneMapping {
                highlights,
                ..current.tone
            },
            cx,
        );
    }

    pub(crate) fn on_tone_highlights_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.tone_highlights_dragging = false;
        self.end_session_interaction();
    }

    pub(crate) fn on_region_exposure_slider_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.session_params() else {
            return;
        };
        let index = self.region_index.min(MAX_REGION_LAYERS - 1);
        let layer = current.regions[index];
        self.region_exposure_dragging = true;
        self.begin_session_interaction();
        let exposure_ev = region_bar::region_exposure_at_position(
            self.region_exposure_slider_bounds.get(),
            event.position.x,
        );
        self.set_region_layer(RegionLayer { exposure_ev, ..layer }, cx);
    }

    pub(crate) fn on_region_exposure_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.region_exposure_dragging {
            return;
        }
        if !event.dragging() {
            self.region_exposure_dragging = false;
            self.end_session_interaction();
            return;
        }
        let Some(current) = self.session_params() else {
            return;
        };
        let index = self.region_index.min(MAX_REGION_LAYERS - 1);
        let layer = current.regions[index];
        let exposure_ev = region_bar::region_exposure_at_position(
            self.region_exposure_slider_bounds.get(),
            event.position.x,
        );
        self.set_region_layer(RegionLayer { exposure_ev, ..layer }, cx);
    }

    pub(crate) fn on_region_exposure_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.region_exposure_dragging = false;
        self.end_session_interaction();
    }

    pub(crate) fn on_region_feather_slider_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.session_params() else {
            return;
        };
        let index = self.region_index.min(MAX_REGION_LAYERS - 1);
        let layer = current.regions[index];
        self.region_feather_dragging = true;
        self.begin_session_interaction();
        let feather = region_bar::region_feather_at_position(
            self.region_feather_slider_bounds.get(),
            event.position.x,
        );
        self.set_region_layer(RegionLayer { feather, ..layer }, cx);
    }

    pub(crate) fn on_region_feather_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.region_feather_dragging {
            return;
        }
        if !event.dragging() {
            self.region_feather_dragging = false;
            self.end_session_interaction();
            return;
        }
        let Some(current) = self.session_params() else {
            return;
        };
        let index = self.region_index.min(MAX_REGION_LAYERS - 1);
        let layer = current.regions[index];
        let feather = region_bar::region_feather_at_position(
            self.region_feather_slider_bounds.get(),
            event.position.x,
        );
        self.set_region_layer(RegionLayer { feather, ..layer }, cx);
    }

    pub(crate) fn on_region_feather_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.region_feather_dragging = false;
        self.end_session_interaction();
    }

    /// 把美颜参数写入编辑会话并重渲染共享文档（绝对参数，失败不改图）。
    pub(crate) fn set_beauty(&mut self, beauty: SkinBeauty, cx: &mut Context<Self>) {
        let outcome: std::result::Result<ImageDocument, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            if session.params().beauty == beauty {
                return;
            }
            match session.set_beauty(beauty) {
                Ok(()) => Ok(session.render()),
                Err(error) => Err(format!("美颜设置失败：{error}")),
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

    /// 重置美颜参数为默认值并刷新预览；无变化时也刷新界面。
    pub(crate) fn reset_beauty(&mut self, cx: &mut Context<Self>) {
        self.beauty_smooth_dragging = false;
        self.beauty_whiten_dragging = false;
        self.beauty_tone_dragging = false;
        self.beauty_blemish_dragging = false;
        let outcome: std::result::Result<Option<ImageDocument>, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            let changed = session.params().beauty != SkinBeauty::default();
            match session.set_beauty(SkinBeauty::default()) {
                Ok(()) if changed => Ok(Some(session.render())),
                Ok(()) => Ok(None),
                Err(error) => Err(format!("美颜设置失败：{error}")),
            }
        };
        match outcome {
            Ok(Some(rendered)) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                self.status_message = Some("已重置美颜".to_string());
                cx.notify();
            }
            Ok(None) => {
                self.status_message = Some("已重置美颜".to_string());
                cx.notify();
            }
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
    }

    /// 套用一键美颜预设并刷新预览；无变化时也刷新界面。
    pub(crate) fn apply_beauty_preset(&mut self, cx: &mut Context<Self>) {
        let outcome: std::result::Result<Option<ImageDocument>, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            let preset = SkinBeauty::preset();
            let changed = session.params().beauty != preset;
            match session.set_beauty(preset) {
                Ok(()) if changed => Ok(Some(session.render())),
                Ok(()) => Ok(None),
                Err(error) => Err(format!("美颜设置失败：{error}")),
            }
        };
        match outcome {
            Ok(Some(rendered)) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                self.status_message = Some("已套用一键美颜".to_string());
                cx.notify();
            }
            Ok(None) => {
                self.status_message = Some("已套用一键美颜".to_string());
                cx.notify();
            }
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
    }

    pub(crate) fn on_beauty_smooth_slider_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.session_params() else {
            return;
        };
        self.beauty_smooth_dragging = true;
        self.begin_session_interaction();
        let smooth = beauty_bar::beauty_at_position(
            self.beauty_smooth_slider_bounds.get(),
            event.position.x,
        );
        self.set_beauty(
            SkinBeauty {
                smooth,
                ..current.beauty
            },
            cx,
        );
    }

    pub(crate) fn on_beauty_smooth_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.beauty_smooth_dragging {
            return;
        }
        if !event.dragging() {
            self.beauty_smooth_dragging = false;
            self.end_session_interaction();
            return;
        }
        let Some(current) = self.session_params() else {
            return;
        };
        let smooth = beauty_bar::beauty_at_position(
            self.beauty_smooth_slider_bounds.get(),
            event.position.x,
        );
        self.set_beauty(
            SkinBeauty {
                smooth,
                ..current.beauty
            },
            cx,
        );
    }

    pub(crate) fn on_beauty_smooth_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.beauty_smooth_dragging = false;
        self.end_session_interaction();
    }

    pub(crate) fn on_beauty_whiten_slider_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.session_params() else {
            return;
        };
        self.beauty_whiten_dragging = true;
        self.begin_session_interaction();
        let whiten = beauty_bar::beauty_at_position(
            self.beauty_whiten_slider_bounds.get(),
            event.position.x,
        );
        self.set_beauty(
            SkinBeauty {
                whiten,
                ..current.beauty
            },
            cx,
        );
    }

    pub(crate) fn on_beauty_whiten_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.beauty_whiten_dragging {
            return;
        }
        if !event.dragging() {
            self.beauty_whiten_dragging = false;
            self.end_session_interaction();
            return;
        }
        let Some(current) = self.session_params() else {
            return;
        };
        let whiten = beauty_bar::beauty_at_position(
            self.beauty_whiten_slider_bounds.get(),
            event.position.x,
        );
        self.set_beauty(
            SkinBeauty {
                whiten,
                ..current.beauty
            },
            cx,
        );
    }

    pub(crate) fn on_beauty_whiten_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.beauty_whiten_dragging = false;
        self.end_session_interaction();
    }

    pub(crate) fn on_beauty_tone_slider_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.session_params() else {
            return;
        };
        self.beauty_tone_dragging = true;
        self.begin_session_interaction();
        let tone = beauty_bar::tone_at_position(
            self.beauty_tone_slider_bounds.get(),
            event.position.x,
        );
        self.set_beauty(
            SkinBeauty {
                tone,
                ..current.beauty
            },
            cx,
        );
    }

    pub(crate) fn on_beauty_tone_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.beauty_tone_dragging {
            return;
        }
        if !event.dragging() {
            self.beauty_tone_dragging = false;
            self.end_session_interaction();
            return;
        }
        let Some(current) = self.session_params() else {
            return;
        };
        let tone = beauty_bar::tone_at_position(
            self.beauty_tone_slider_bounds.get(),
            event.position.x,
        );
        self.set_beauty(
            SkinBeauty {
                tone,
                ..current.beauty
            },
            cx,
        );
    }

    pub(crate) fn on_beauty_tone_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.beauty_tone_dragging = false;
        self.end_session_interaction();
    }

    pub(crate) fn on_beauty_blemish_slider_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.session_params() else {
            return;
        };
        self.beauty_blemish_dragging = true;
        self.begin_session_interaction();
        let blemish = beauty_bar::beauty_at_position(
            self.beauty_blemish_slider_bounds.get(),
            event.position.x,
        );
        self.set_beauty(
            SkinBeauty {
                blemish,
                ..current.beauty
            },
            cx,
        );
    }

    pub(crate) fn on_beauty_blemish_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.beauty_blemish_dragging {
            return;
        }
        if !event.dragging() {
            self.beauty_blemish_dragging = false;
            self.end_session_interaction();
            return;
        }
        let Some(current) = self.session_params() else {
            return;
        };
        let blemish = beauty_bar::beauty_at_position(
            self.beauty_blemish_slider_bounds.get(),
            event.position.x,
        );
        self.set_beauty(
            SkinBeauty {
                blemish,
                ..current.beauty
            },
            cx,
        );
    }

    pub(crate) fn on_beauty_blemish_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.beauty_blemish_dragging = false;
        self.end_session_interaction();
    }

    /// 把脸型参数写入编辑会话并重渲染共享文档（绝对参数，失败不改图）。
    pub(crate) fn set_face_shape(&mut self, shape: FaceShape, cx: &mut Context<Self>) {
        let outcome: std::result::Result<ImageDocument, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            if session.params().face_shape == shape {
                return;
            }
            match session.set_face_shape(shape) {
                Ok(()) => Ok(session.render()),
                Err(error) => Err(format!("脸型设置失败：{error}")),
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

    /// 重置脸型参数为默认值并刷新预览；无变化时也刷新界面。
    pub(crate) fn reset_face_shape(&mut self, cx: &mut Context<Self>) {
        self.face_slim_dragging = false;
        self.face_eyes_dragging = false;
        self.face_nose_dragging = false;
        self.face_chin_dragging = false;
        let outcome: std::result::Result<Option<ImageDocument>, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            let changed = session.params().face_shape != FaceShape::default();
            match session.set_face_shape(FaceShape::default()) {
                Ok(()) if changed => Ok(Some(session.render())),
                Ok(()) => Ok(None),
                Err(error) => Err(format!("脸型设置失败：{error}")),
            }
        };
        match outcome {
            Ok(Some(rendered)) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                self.status_message = Some("已重置脸型".to_string());
                cx.notify();
            }
            Ok(None) => {
                self.status_message = Some("已重置脸型".to_string());
                cx.notify();
            }
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
    }

    pub(crate) fn on_face_slim_slider_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.session_params() else {
            return;
        };
        self.face_slim_dragging = true;
        self.begin_session_interaction();
        let slim_face = face_shape_bar::unit_at_position(
            self.face_slim_slider_bounds.get(),
            event.position.x,
        );
        self.set_face_shape(
            FaceShape {
                slim_face,
                ..current.face_shape
            },
            cx,
        );
    }

    pub(crate) fn on_face_slim_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.face_slim_dragging {
            return;
        }
        if !event.dragging() {
            self.face_slim_dragging = false;
            self.end_session_interaction();
            return;
        }
        let Some(current) = self.session_params() else {
            return;
        };
        let slim_face = face_shape_bar::unit_at_position(
            self.face_slim_slider_bounds.get(),
            event.position.x,
        );
        self.set_face_shape(
            FaceShape {
                slim_face,
                ..current.face_shape
            },
            cx,
        );
    }

    pub(crate) fn on_face_slim_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.face_slim_dragging = false;
        self.end_session_interaction();
    }

    pub(crate) fn on_face_eyes_slider_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.session_params() else {
            return;
        };
        self.face_eyes_dragging = true;
        self.begin_session_interaction();
        let big_eyes = face_shape_bar::unit_at_position(
            self.face_eyes_slider_bounds.get(),
            event.position.x,
        );
        self.set_face_shape(
            FaceShape {
                big_eyes,
                ..current.face_shape
            },
            cx,
        );
    }

    pub(crate) fn on_face_eyes_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.face_eyes_dragging {
            return;
        }
        if !event.dragging() {
            self.face_eyes_dragging = false;
            self.end_session_interaction();
            return;
        }
        let Some(current) = self.session_params() else {
            return;
        };
        let big_eyes = face_shape_bar::unit_at_position(
            self.face_eyes_slider_bounds.get(),
            event.position.x,
        );
        self.set_face_shape(
            FaceShape {
                big_eyes,
                ..current.face_shape
            },
            cx,
        );
    }

    pub(crate) fn on_face_eyes_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.face_eyes_dragging = false;
        self.end_session_interaction();
    }

    pub(crate) fn on_face_nose_slider_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.session_params() else {
            return;
        };
        self.face_nose_dragging = true;
        self.begin_session_interaction();
        let slim_nose = face_shape_bar::unit_at_position(
            self.face_nose_slider_bounds.get(),
            event.position.x,
        );
        self.set_face_shape(
            FaceShape {
                slim_nose,
                ..current.face_shape
            },
            cx,
        );
    }

    pub(crate) fn on_face_nose_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.face_nose_dragging {
            return;
        }
        if !event.dragging() {
            self.face_nose_dragging = false;
            self.end_session_interaction();
            return;
        }
        let Some(current) = self.session_params() else {
            return;
        };
        let slim_nose = face_shape_bar::unit_at_position(
            self.face_nose_slider_bounds.get(),
            event.position.x,
        );
        self.set_face_shape(
            FaceShape {
                slim_nose,
                ..current.face_shape
            },
            cx,
        );
    }

    pub(crate) fn on_face_nose_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.face_nose_dragging = false;
        self.end_session_interaction();
    }

    pub(crate) fn on_face_chin_slider_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.session_params() else {
            return;
        };
        self.face_chin_dragging = true;
        self.begin_session_interaction();
        let chin = face_shape_bar::chin_at_position(
            self.face_chin_slider_bounds.get(),
            event.position.x,
        );
        self.set_face_shape(
            FaceShape {
                chin,
                ..current.face_shape
            },
            cx,
        );
    }

    pub(crate) fn on_face_chin_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.face_chin_dragging {
            return;
        }
        if !event.dragging() {
            self.face_chin_dragging = false;
            self.end_session_interaction();
            return;
        }
        let Some(current) = self.session_params() else {
            return;
        };
        let chin = face_shape_bar::chin_at_position(
            self.face_chin_slider_bounds.get(),
            event.position.x,
        );
        self.set_face_shape(
            FaceShape {
                chin,
                ..current.face_shape
            },
            cx,
        );
    }

    pub(crate) fn on_face_chin_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.face_chin_dragging = false;
        self.end_session_interaction();
    }

    /// 把曲线参数写入编辑会话并重渲染共享文档（绝对参数，失败不改图）。
    pub(crate) fn set_curve(&mut self, curve: Curve, cx: &mut Context<Self>) {
        let outcome: std::result::Result<ImageDocument, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            if session.params().curve == curve {
                return;
            }
            match session.set_curve(curve) {
                Ok(()) => Ok(session.render()),
                Err(error) => Err(format!("曲线设置失败：{error}")),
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

    /// 重置曲线为默认参数并刷新预览；无变化时也刷新界面。
    pub(crate) fn reset_curve(&mut self, cx: &mut Context<Self>) {
        self.curve_shadows_dragging = false;
        self.curve_midtones_dragging = false;
        self.curve_highlights_dragging = false;
        let outcome: std::result::Result<Option<ImageDocument>, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            let changed = session.params().curve != Curve::default();
            match session.set_curve(Curve::default()) {
                Ok(()) if changed => Ok(Some(session.render())),
                Ok(()) => Ok(None),
                Err(error) => Err(format!("曲线设置失败：{error}")),
            }
        };
        match outcome {
            Ok(Some(rendered)) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                cx.notify();
            }
            Ok(None) => cx.notify(),
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
    }

    pub(crate) fn on_curve_shadows_slider_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.session_params() else {
            return;
        };
        self.curve_shadows_dragging = true;
        self.begin_session_interaction();
        let shadows = curve_bar::value_at_position(
            self.curve_shadows_slider_bounds.get(),
            event.position.x,
        );
        self.set_curve(
            Curve {
                shadows,
                ..current.curve
            },
            cx,
        );
    }

    pub(crate) fn on_curve_shadows_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.curve_shadows_dragging {
            return;
        }
        if !event.dragging() {
            self.curve_shadows_dragging = false;
            self.end_session_interaction();
            return;
        }
        let Some(current) = self.session_params() else {
            return;
        };
        let shadows = curve_bar::value_at_position(
            self.curve_shadows_slider_bounds.get(),
            event.position.x,
        );
        self.set_curve(
            Curve {
                shadows,
                ..current.curve
            },
            cx,
        );
    }

    pub(crate) fn on_curve_shadows_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.curve_shadows_dragging = false;
        self.end_session_interaction();
    }

    pub(crate) fn on_curve_midtones_slider_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.session_params() else {
            return;
        };
        self.curve_midtones_dragging = true;
        self.begin_session_interaction();
        let midtones = curve_bar::value_at_position(
            self.curve_midtones_slider_bounds.get(),
            event.position.x,
        );
        self.set_curve(
            Curve {
                midtones,
                ..current.curve
            },
            cx,
        );
    }

    pub(crate) fn on_curve_midtones_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.curve_midtones_dragging {
            return;
        }
        if !event.dragging() {
            self.curve_midtones_dragging = false;
            self.end_session_interaction();
            return;
        }
        let Some(current) = self.session_params() else {
            return;
        };
        let midtones = curve_bar::value_at_position(
            self.curve_midtones_slider_bounds.get(),
            event.position.x,
        );
        self.set_curve(
            Curve {
                midtones,
                ..current.curve
            },
            cx,
        );
    }

    pub(crate) fn on_curve_midtones_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.curve_midtones_dragging = false;
        self.end_session_interaction();
    }

    pub(crate) fn on_curve_highlights_slider_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.session_params() else {
            return;
        };
        self.curve_highlights_dragging = true;
        self.begin_session_interaction();
        let highlights = curve_bar::value_at_position(
            self.curve_highlights_slider_bounds.get(),
            event.position.x,
        );
        self.set_curve(
            Curve {
                highlights,
                ..current.curve
            },
            cx,
        );
    }

    pub(crate) fn on_curve_highlights_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.curve_highlights_dragging {
            return;
        }
        if !event.dragging() {
            self.curve_highlights_dragging = false;
            self.end_session_interaction();
            return;
        }
        let Some(current) = self.session_params() else {
            return;
        };
        let highlights = curve_bar::value_at_position(
            self.curve_highlights_slider_bounds.get(),
            event.position.x,
        );
        self.set_curve(
            Curve {
                highlights,
                ..current.curve
            },
            cx,
        );
    }

    pub(crate) fn on_curve_highlights_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.curve_highlights_dragging = false;
        self.end_session_interaction();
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
        if self.erase_mode {
            self.preview.end_drag();
            self.erase_dragging = true;
            self.erase_selection = None;
            let rect = self.current_image_rect(image_size);
            self.erase_anchor = Some(crop_tool::screen_to_image(
                (event.position.x.as_f32(), event.position.y.as_f32()),
                rect,
                image_size,
            ));
            cx.notify();
            return;
        }
        if self.region_mode {
            self.preview.end_drag();
            self.region_dragging = true;
            self.region_selection = None;
            let rect = self.current_image_rect(image_size);
            self.region_anchor = Some(crop_tool::screen_to_image(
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
        if self.erase_mode {
            if !self.erase_dragging {
                return;
            }
            if !event.dragging() {
                self.erase_dragging = false;
                return;
            }
            let Some(anchor) = self.erase_anchor else {
                return;
            };
            let rect = self.current_image_rect(image_size);
            let cursor = crop_tool::screen_to_image(
                (event.position.x.as_f32(), event.position.y.as_f32()),
                rect,
                image_size,
            );
            self.erase_selection = crop_tool::selection_from_drag(anchor, cursor, image_size, None);
            cx.notify();
            return;
        }
        if self.region_mode {
            if !self.region_dragging {
                return;
            }
            if !event.dragging() {
                self.region_dragging = false;
                return;
            }
            let Some(anchor) = self.region_anchor else {
                return;
            };
            let rect = self.current_image_rect(image_size);
            let cursor = crop_tool::screen_to_image(
                (event.position.x.as_f32(), event.position.y.as_f32()),
                rect,
                image_size,
            );
            self.region_selection = crop_tool::selection_from_drag(anchor, cursor, image_size, None);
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
        if self.erase_mode {
            self.erase_dragging = false;
            return;
        }
        if self.region_mode {
            self.region_dragging = false;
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
        if self.erase_mode {
            self.erase_dragging = false;
            return;
        }
        if self.region_mode {
            self.region_dragging = false;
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
        } else if self.erase_mode {
            cx.stop_propagation();
            self.cancel_erase(cx);
        } else if self.region_mode {
            cx.stop_propagation();
            self.cancel_region(cx);
        }
    }
}

impl Render for App {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (can_undo, can_redo) = {
            let guard = self.lock_session();
            match guard.as_ref() {
                Some(session) => (session.can_undo(), session.can_redo()),
                None => (false, false),
            }
        };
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
                if self.crop_mode || self.erase_mode || self.region_mode {
                    let selection = if self.crop_mode {
                        self.crop_selection
                    } else if self.erase_mode {
                        self.erase_selection
                    } else {
                        self.region_selection
                    };
                    if let Some(selection) = selection {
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

        let chat_panel = chat::render(
            &self.chat,
            &self.chat_input,
            &self.model_settings,
            self.model_menu_open,
            palette,
            cx,
        );
        let status = status_bar::render(document, zoom, self.status_message.as_deref(), palette);

        let active_category = if self.crop_mode {
            SidebarCategory::Crop
        } else if self.erase_mode {
            SidebarCategory::Repair
        } else if self.region_mode {
            SidebarCategory::Region
        } else {
            self.sidebar_category
        };

        let panel_content: Option<AnyElement> = if document.is_some() {
            let content: AnyElement = if self.crop_mode {
                toolbar::render_panel(
                    toolbar::ToolbarMode::Crop {
                        ratio: self.crop_ratio,
                    },
                    params.rotation_degrees,
                    palette,
                    self.angle_slider_bounds.clone(),
                    cx,
                )
                .into_any_element()
            } else if self.erase_mode {
                toolbar::render_panel(
                    toolbar::ToolbarMode::Erase,
                    params.rotation_degrees,
                    palette,
                    self.angle_slider_bounds.clone(),
                    cx,
                )
                .into_any_element()
            } else if self.region_mode {
                let safe_index = self.region_index.min(MAX_REGION_LAYERS - 1);
                div()
                    .id("region-panel")
                    .flex()
                    .flex_col()
                    .w_full()
                    .gap_2()
                    .child(region_bar::render(
                        params.regions[safe_index],
                        safe_index,
                        palette,
                        self.region_exposure_slider_bounds.clone(),
                        self.region_feather_slider_bounds.clone(),
                        cx,
                    ))
                    .child(toolbar::render_panel(
                        toolbar::ToolbarMode::Region,
                        params.rotation_degrees,
                        palette,
                        self.angle_slider_bounds.clone(),
                        cx,
                    ))
                    .into_any_element()
            } else {
                adjust_bar::render_panel(
                    self.sidebar_category,
                    self.adjust_tab,
                    params.exposure_ev,
                    params.temperature_k,
                    params.tint,
                    params.filter,
                    params.levels,
                    params.curve,
                    params.detail,
                    params.cutout,
                    params.tone,
                    params.regions,
                    self.region_index,
                    params.beauty,
                    self.beauty_smooth_slider_bounds.clone(),
                    self.beauty_whiten_slider_bounds.clone(),
                    self.beauty_tone_slider_bounds.clone(),
                    self.beauty_blemish_slider_bounds.clone(),
                    params.face_shape,
                    self.face_slim_slider_bounds.clone(),
                    self.face_eyes_slider_bounds.clone(),
                    self.face_nose_slider_bounds.clone(),
                    self.face_chin_slider_bounds.clone(),
                    palette,
                    self.exposure_slider_bounds.clone(),
                    self.wb_temperature_slider_bounds.clone(),
                    self.wb_tint_slider_bounds.clone(),
                    self.levels_black_slider_bounds.clone(),
                    self.levels_white_slider_bounds.clone(),
                    self.levels_gamma_slider_bounds.clone(),
                    self.curve_shadows_slider_bounds.clone(),
                    self.curve_midtones_slider_bounds.clone(),
                    self.curve_highlights_slider_bounds.clone(),
                    self.detail_sharpen_slider_bounds.clone(),
                    self.detail_denoise_slider_bounds.clone(),
                    self.cutout_tolerance_slider_bounds.clone(),
                    self.cutout_feather_slider_bounds.clone(),
                    self.tone_shadows_slider_bounds.clone(),
                    self.tone_highlights_slider_bounds.clone(),
                    self.region_exposure_slider_bounds.clone(),
                    self.region_feather_slider_bounds.clone(),
                    cx,
                )
                .into_any_element()
            };
            Some(sidebar::panel(content, palette).into_any_element())
        } else {
            None
        };

        let preview_column = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .overflow_hidden()
            .child(canvas);

        let root = div()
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
            .on_action(cx.listener(Self::on_save_image))
            .on_action(cx.listener(Self::on_undo))
            .on_action(cx.listener(Self::on_redo))
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_move(cx.listener(Self::on_root_mouse_move))
            .on_mouse_move(cx.listener(Self::on_exposure_mouse_move))
            .on_mouse_move(cx.listener(Self::on_angle_mouse_move))
            .on_mouse_move(cx.listener(Self::on_wb_temperature_mouse_move))
            .on_mouse_move(cx.listener(Self::on_wb_tint_mouse_move))
            .on_mouse_move(cx.listener(Self::on_levels_black_mouse_move))
            .on_mouse_move(cx.listener(Self::on_levels_white_mouse_move))
            .on_mouse_move(cx.listener(Self::on_levels_gamma_mouse_move))
            .on_mouse_move(cx.listener(Self::on_curve_shadows_mouse_move))
            .on_mouse_move(cx.listener(Self::on_curve_midtones_mouse_move))
            .on_mouse_move(cx.listener(Self::on_curve_highlights_mouse_move))
            .on_mouse_move(cx.listener(Self::on_detail_sharpen_mouse_move))
            .on_mouse_move(cx.listener(Self::on_detail_denoise_mouse_move))
            .on_mouse_move(cx.listener(Self::on_cutout_tolerance_mouse_move))
            .on_mouse_move(cx.listener(Self::on_cutout_feather_mouse_move))
            .on_mouse_move(cx.listener(Self::on_tone_shadows_mouse_move))
            .on_mouse_move(cx.listener(Self::on_tone_highlights_mouse_move))
            .on_mouse_move(cx.listener(Self::on_region_exposure_mouse_move))
            .on_mouse_move(cx.listener(Self::on_region_feather_mouse_move))
            .on_mouse_move(cx.listener(Self::on_beauty_smooth_mouse_move))
            .on_mouse_move(cx.listener(Self::on_beauty_whiten_mouse_move))
            .on_mouse_move(cx.listener(Self::on_beauty_tone_mouse_move))
            .on_mouse_move(cx.listener(Self::on_beauty_blemish_mouse_move))
            .on_mouse_move(cx.listener(Self::on_face_slim_mouse_move))
            .on_mouse_move(cx.listener(Self::on_face_eyes_mouse_move))
            .on_mouse_move(cx.listener(Self::on_face_nose_mouse_move))
            .on_mouse_move(cx.listener(Self::on_face_chin_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_titlebar_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_exposure_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_angle_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_wb_temperature_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_wb_tint_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_levels_black_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_levels_white_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_levels_gamma_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_curve_shadows_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_curve_midtones_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_curve_highlights_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_detail_sharpen_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_detail_denoise_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_cutout_tolerance_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_cutout_feather_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_tone_shadows_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_tone_highlights_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_region_exposure_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_region_feather_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_beauty_smooth_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_beauty_whiten_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_beauty_tone_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_beauty_blemish_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_face_slim_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_face_eyes_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_face_nose_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_face_chin_mouse_up))
            .child(title_bar::render(
                &title,
                palette,
                is_maximized,
                document.is_some(),
                can_undo,
                can_redo,
                cx,
            ));
        let mut body = div()
            .flex()
            .flex_row()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .overflow_hidden();
        if let Some(panel_content) = panel_content {
            body = body
                .child(sidebar::render_rail(active_category, palette, cx))
                .child(panel_content);
        }
        let root = root
            .child(body.child(preview_column).child(chat_panel))
            .child(status);

        if self.settings_open {
            root.child(settings_ui::render(
                self.settings.theme,
                self.settings_category,
                &self.ai_profile_name_input,
                &self.ai_base_url_input,
                &self.ai_model_input,
                &self.ai_api_key_input,
                &self.ai_memory_input,
                self.ai_vision_enabled,
                &self.model_settings,
                &self.ai_models,
                self.ai_models_error.as_deref(),
                self.ai_models_loading,
                self.ai_save_status.as_ref(),
                palette,
                cx,
            ))
        } else {
            root
        }
    }
}
