use std::cell::Cell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, ClipboardItem, Context, Entity, ExternalPaths, FocusHandle, IntoElement,
    KeyDownEvent, MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent, MouseUpEvent,
    PathPromptOptions, Pixels, Point, Render, RenderImage, ScrollDelta, ScrollEvent, ScrollHandle,
    Subscription, WeakEntity, Window, actions, div, px,
};

use crate::batch::{self, BatchReport, BatchSource};
use crate::chat_sessions::{
    self, ChatSessions, chat_messages_from_session, llm_history_from_session,
    session_messages_from_chat,
};
use crate::drafts::{self, Draft, DraftStore};
use crate::engine::recommend::{merge_recommendation, recommend_face_shape};
use crate::engine::{
    BackgroundBlur, BodyShape, Crop, Curve, Cutout, Detail, EditCheckpoint, EditParams,
    EditSession, EraseRegion, FaceShape, FilterPreset, ImageDocument, Levels, MAX_REGION_LAYERS,
    Makeup, MeshPoints, MeshWarp, Recipe, RecipeId, RegionLayer, RegionShape, SkinBeauty,
    ToneMapping,
};
use crate::llm::{
    ChatController, ExecutedStep, OpenAiClient, SessionToolExecutor, list_models, load_memory,
    load_skills, memory, vision,
};
use crate::mcp::{SharedImage, SharedSession};
use crate::recipe_store::{self, CustomRecipe, CustomRecipeStore};
use crate::settings::{
    self, LlmConfig, ModelProfile, ModelSettings, Settings, ThemeMode, validate_profile_name,
};
use crate::ui::ai_settings::AiSettingsDraft;
use crate::ui::chat::{self, ChatState};
use crate::ui::control_row::{self, RowContext, SliderSlots, ValueField};
use crate::ui::crop_tool::{self, CropRatio};
use crate::ui::save as save_helpers;
use crate::ui::settings as settings_ui;
pub use crate::ui::settings::SettingsCategory;
use crate::ui::sidebar::{self, SidebarCategory};
use crate::ui::text_input::TextInput;
use crate::ui::theme::{self, Theme};
use crate::ui::{
    adjust_bar, background_blur_bar, batch_ui, beauty_bar, body_bar, curve_bar, cutout_bar,
    detail_bar, drafts_ui, face_shape_bar, levels_bar, makeup_bar, preview, recipe_bar, region_bar,
    status_bar, title_bar, tone_bar, toolbar, white_balance_bar,
};

actions!(
    rustps,
    [
        OpenImage, SaveImage, Undo, Redo, ZoomIn, ZoomOut, ZoomFit, ZoomActual
    ]
);

const APP_NAME: &str = "RustPS";
/// 撤回快照上限：超过时丢弃最旧的一轮。
const MAX_TURN_CHECKPOINTS: usize = 16;
#[cfg(target_os = "linux")]
const TITLEBAR_DRAG_THRESHOLD: f32 = 4.0;

/// GPU texture cached for the document currently shown in the preview.
struct PreviewTexture {
    name: String,
    width: u32,
    height: u32,
    params: EditParams,
    revision: u64,
    compare: bool,
    image: Arc<RenderImage>,
}

/// 后台流式对话任务发回界面线程的事件。
enum ChatStreamEvent {
    Delta(String),
    Reasoning(String),
    Done(std::result::Result<(String, Vec<ExecutedStep>), String>),
}

/// 后台批量处理任务发回界面线程的事件。
enum BatchEvent {
    Progress(usize, usize),
    Done(BatchReport),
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
    /// 单次用户消息的模型请求上限输入框。
    ai_max_requests_input: Entity<TextInput>,
    /// 当前生效的模型请求上限。
    max_model_requests: usize,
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
    angle_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    angle_dragging: bool,
    adjust_tab: adjust_bar::AdjustTab,
    /// 各参数滑块轨道的 bounds 采集槽（按 `ValueField` 索引）。
    slider_slots: SliderSlots,
    /// 当前正在拖动的滑块字段（同一时刻最多一个）。
    dragging_field: Option<ValueField>,
    /// 正在手动输入数值的字段（同一时刻最多一个）。
    value_edit_field: Option<ValueField>,
    /// 数值编辑输入框（id `value-edit-input`）。
    value_edit_input: Entity<TextInput>,
    /// 左侧栏是否收折。
    sidebar_collapsed: bool,
    /// 右侧 AI 面板是否收折。
    chat_collapsed: bool,
    /// 对话消息区滚动句柄。
    chat_scroll: ScrollHandle,
    /// 已展开工具调用/思考过程的助手消息下标。
    chat_steps_open: HashSet<usize>,
    /// 每轮用户消息对应的编辑状态快照（下标, 快照）。
    turn_checkpoints: Vec<(usize, EditCheckpoint)>,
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
    document_revision: u64,
    /// 是否处于原图对比状态（显示编辑前原图）。
    compare_original: bool,
    status_message: Option<String>,
    window_title: String,
    settings: Settings,
    system_dark: bool,
    settings_open: bool,
    /// 草稿存储与当前草稿状态。
    pub draft_store: DraftStore,
    pub active_draft_id: Option<String>,
    pub drafts_open: bool,
    /// 上次自动保存的（参数, 消息数）快照。
    draft_snapshot: Option<(EditParams, usize)>,
    /// 批量对话框是否打开。
    pub batch_open: bool,
    /// 批量处理的输入目录。
    pub batch_input_dir: Option<PathBuf>,
    /// 批量处理的输出目录。
    pub batch_output_dir: Option<PathBuf>,
    /// 批量参数来源（当前编辑参数或内置配方）。
    pub batch_source: BatchSource,
    /// 批量文件名后缀输入框。
    pub batch_suffix_input: Entity<TextInput>,
    /// 自定义配方存储。
    pub custom_recipes: CustomRecipeStore,
    /// 配方名称输入框。
    pub recipe_name_input: Entity<TextInput>,
    /// 批量处理是否正在运行。
    pub batch_running: bool,
    /// 批量处理进度（已完成张数, 总张数）。
    pub batch_progress: (usize, usize),
    /// 最近一次批量处理结果。
    pub batch_report: Option<BatchReport>,
    /// 批量处理取消标志（后台任务轮询，界面线程置位）。
    batch_cancel_flag: Arc<AtomicBool>,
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

/// 判断路径扩展名是否属于受支持的图片格式。
pub fn is_image_path(path: &Path) -> bool {
    let Some(extension) = path.extension().and_then(|extension| extension.to_str()) else {
        return false;
    };
    matches!(
        extension.to_lowercase().as_str(),
        "png"
            | "jpg"
            | "jpeg"
            | "bmp"
            | "gif"
            | "hdr"
            | "ico"
            | "pnm"
            | "qoi"
            | "tif"
            | "tiff"
            | "webp"
    )
}

/// 返回路径列表中首个受支持的图片路径。
pub fn first_image_path(paths: &[PathBuf]) -> Option<&Path> {
    paths
        .iter()
        .find(|path| is_image_path(path))
        .map(|path| path.as_path())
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
        let max_model_requests = settings::load_max_model_requests();
        {
            let mut controller = chat_controller
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            controller.set_skills(initial_skills);
            controller.set_memory(initial_memory.clone());
            controller.set_history(initial_history);
            controller.set_max_requests(max_model_requests);
        }

        let settings = settings::load();
        let palette = theme::resolve(settings.theme, system_dark);
        let app_weak = cx.weak_entity();
        let draft_store = drafts::drafts_path()
            .map(|path| drafts::load_from(&path))
            .unwrap_or_default();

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

        let value_weak = app_weak.clone();
        let value_edit_input = cx.new(|cx| {
            let mut input = TextInput::new(
                cx,
                control_row::VALUE_INPUT_ID,
                "数值",
                move |window, cx| {
                    let weak = value_weak.clone();
                    window.defer(cx, move |_window, cx| {
                        let _ = weak.update(cx, |app, cx| app.commit_value_edit(cx));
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
            app_weak.clone(),
        );
        let ai_max_requests_input = make_ai_input(
            cx,
            "ai-max-requests-input",
            "8",
            &max_model_requests.to_string(),
            false,
            palette,
            app_weak,
        );

        let batch_suffix_input = cx.new(|cx| {
            let mut input = TextInput::new(
                cx,
                batch_ui::BATCH_SUFFIX_INPUT_ID,
                batch_ui::BATCH_SUFFIX_PLACEHOLDER,
                |_window, _cx| {},
            );
            input.set_value(batch::DEFAULT_SUFFIX, cx);
            input.set_palette(palette, cx);
            input
        });

        let recipe_name_input = cx.new(|cx| {
            let mut input = TextInput::new(
                cx,
                recipe_bar::RECIPE_NAME_INPUT_ID,
                "配方名称（留空自动命名）",
                |_window, _cx| {},
            );
            input.set_palette(palette, cx);
            input
        });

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
            ai_max_requests_input,
            max_model_requests,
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
            angle_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            angle_dragging: false,
            adjust_tab: adjust_bar::AdjustTab::Exposure,
            slider_slots: SliderSlots::new(),
            dragging_field: None,
            value_edit_field: None,
            value_edit_input,
            sidebar_collapsed: false,
            chat_collapsed: false,
            chat_scroll: ScrollHandle::new(),
            chat_steps_open: HashSet::new(),
            turn_checkpoints: Vec::new(),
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
            document_revision: 0,
            compare_original: false,
            status_message: None,
            window_title: APP_NAME.to_string(),
            settings,
            system_dark,
            settings_open: false,
            draft_store,
            active_draft_id: None,
            drafts_open: false,
            draft_snapshot: None,
            batch_open: false,
            batch_input_dir: None,
            batch_output_dir: None,
            batch_source: BatchSource::Current,
            batch_suffix_input,
            custom_recipes: recipe_store::recipes_path()
                .map(|path| recipe_store::load_from(&path))
                .unwrap_or_default(),
            recipe_name_input,
            batch_running: false,
            batch_progress: (0, 0),
            batch_report: None,
            batch_cancel_flag: Arc::new(AtomicBool::new(false)),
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
        self.value_edit_input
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
        self.ai_max_requests_input
            .update(cx, |input, cx| input.set_palette(palette, cx));
        self.batch_suffix_input
            .update(cx, |input, cx| input.set_palette(palette, cx));
        self.recipe_name_input
            .update(cx, |input, cx| input.set_palette(palette, cx));
    }

    pub(crate) fn open_settings(&mut self, cx: &mut Context<Self>) {
        self.settings_open = true;
        self.batch_open = false;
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
        self.ai_max_requests_input.update(cx, |input, cx| {
            input.set_value(&self.max_model_requests.to_string(), cx)
        });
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
        let effective =
            settings::effective_model_config(&self.model_settings, |key| std::env::var_os(key));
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
        let Some(active_id) = self
            .model_settings
            .active()
            .map(|profile| profile.id.clone())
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
        let max_requests_text = self
            .ai_max_requests_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let max_requests = match max_requests_text.parse::<usize>() {
            Ok(value)
                if (settings::MIN_MAX_MODEL_REQUESTS..=settings::MAX_MAX_MODEL_REQUESTS)
                    .contains(&value) =>
            {
                value
            }
            _ => {
                self.status_message = Some("模型请求上限需为 1–100 的整数".to_string());
                cx.notify();
                return;
            }
        };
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
                self.max_model_requests = max_requests;
                self.reload_ai_inputs(cx);
                self.chat_controller
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .set_max_requests(max_requests);
                let notes = self.ai_memory_input.read(cx).value().trim().to_string();
                match settings::save_max_model_requests(max_requests) {
                    Ok(()) => match memory::save_memory(&notes) {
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
                    },
                    Err(error) => {
                        self.ai_save_status = Some(Err(format!("保存模型请求上限失败：{error}")));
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
            &self.value_edit_input,
            &self.ai_profile_name_input,
            &self.ai_base_url_input,
            &self.ai_model_input,
            &self.ai_api_key_input,
            &self.ai_memory_input,
            &self.ai_max_requests_input,
            &self.batch_suffix_input,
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
        self.autosave_draft();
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

    /// 以视口中心放大一级；无图时忽略。
    pub(crate) fn zoom_in(&mut self, cx: &mut Context<Self>) {
        let Some(size) = self.image_size() else {
            return;
        };
        self.preview.zoom_in(size);
        cx.notify();
    }

    /// 以视口中心缩小一级；无图时忽略。
    pub(crate) fn zoom_out(&mut self, cx: &mut Context<Self>) {
        let Some(size) = self.image_size() else {
            return;
        };
        self.preview.zoom_out(size);
        cx.notify();
    }

    /// 恢复适应窗口。
    pub(crate) fn zoom_fit(&mut self, cx: &mut Context<Self>) {
        self.preview.fit_window();
        cx.notify();
    }

    /// 切到 100% 实际大小。
    pub(crate) fn zoom_actual(&mut self, cx: &mut Context<Self>) {
        self.preview.actual_size();
        cx.notify();
    }

    fn on_zoom_in(&mut self, _: &ZoomIn, _window: &mut Window, cx: &mut Context<Self>) {
        self.zoom_in(cx);
    }

    fn on_zoom_out(&mut self, _: &ZoomOut, _window: &mut Window, cx: &mut Context<Self>) {
        self.zoom_out(cx);
    }

    fn on_zoom_fit(&mut self, _: &ZoomFit, _window: &mut Window, cx: &mut Context<Self>) {
        self.zoom_fit(cx);
    }

    fn on_zoom_actual(&mut self, _: &ZoomActual, _window: &mut Window, cx: &mut Context<Self>) {
        self.zoom_actual(cx);
    }

    /// 切换原图对比；无会话时忽略。
    pub(crate) fn toggle_compare_original(&mut self, cx: &mut Context<Self>) {
        if self.has_session() {
            self.compare_original = !self.compare_original;
            cx.notify();
        }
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
        let (dir, name) =
            save_helpers::save_dialog_defaults(original_path.as_deref(), &fallback_dir);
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
        if self.value_edit_field.is_some() {
            self.commit_value_edit(cx);
        }
        // 在追加用户消息之前记录编辑状态快照，用于撤回该轮对话时回退图片修改。
        let turn_index = self.chat.messages.len();
        let checkpoint = self.lock_session().as_ref().map(EditSession::checkpoint);
        if let Some(checkpoint) = checkpoint {
            self.turn_checkpoints.push((turn_index, checkpoint));
            if self.turn_checkpoints.len() > MAX_TURN_CHECKPOINTS {
                let excess = self.turn_checkpoints.len() - MAX_TURN_CHECKPOINTS;
                self.turn_checkpoints.drain(0..excess);
            }
        }
        self.chat.push_user(text.clone());
        self.follow_chat_scroll();
        if first_message {
            let title = ChatSessions::auto_title(&text);
            self.chat_sessions
                .ensure_session(&self.chat_session_key)
                .title = title;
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
                        .send_stream_with_image_events(
                            &text,
                            image_url.as_deref(),
                            &mut |delta| {
                                let _ = tx.send(ChatStreamEvent::Delta(delta.to_string()));
                            },
                            &mut |delta| {
                                let _ = tx.send(ChatStreamEvent::Reasoning(delta.to_string()));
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
                let _ = this.update_in(cx, |app, _window, _cx| {
                    app.autosave_draft();
                });
                while let Ok(event) = rx.try_recv() {
                    match event {
                        ChatStreamEvent::Delta(delta) => {
                            if this
                                .update_in(cx, |app, _window, cx| {
                                    app.chat.append_streaming(&delta);
                                    app.follow_chat_scroll();
                                    cx.notify();
                                })
                                .is_err()
                            {
                                return;
                            }
                        }
                        ChatStreamEvent::Reasoning(delta) => {
                            if this
                                .update_in(cx, |app, _window, cx| {
                                    app.chat.append_reasoning(&delta);
                                    app.follow_chat_scroll();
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
        let reasoning = self.chat.take_reasoning();
        let reasoning = if reasoning.trim().is_empty() {
            None
        } else {
            Some(reasoning)
        };
        match result {
            Ok((text, steps)) => self
                .chat
                .push_assistant_with_reasoning(text, steps, reasoning),
            Err(error) => self.chat.push_system(error),
        }
        self.write_chat_to_current_session();
        self.save_chat_sessions_best_effort();
        self.sync_preview_from_session();
        self.autosave_draft();
        self.follow_chat_scroll();
        cx.notify();
    }

    /// 新消息到达时，若滚动位置本就靠近底部则自动滚到底部。
    fn follow_chat_scroll(&self) {
        let offset_y = -f32::from(self.chat_scroll.offset().y);
        let viewport_height = f32::from(self.chat_scroll.bounds().size.height);
        let content_height = f32::from(self.chat_scroll.max_offset().y) + viewport_height;
        if chat::should_follow_scroll(offset_y, content_height, viewport_height) {
            self.chat_scroll.scroll_to_bottom();
        }
    }

    /// 复制指定消息的正文到系统剪贴板并提示状态栏。
    pub(crate) fn copy_message(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(message) = self.chat.messages.get(index) else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(message.content.clone()));
        self.status_message = Some("已复制消息内容".to_string());
        cx.notify();
    }

    /// 展开/收起指定助手消息的工具调用与思考过程。
    pub(crate) fn toggle_chat_steps(&mut self, index: usize, cx: &mut Context<Self>) {
        if !self.chat_steps_open.remove(&index) {
            self.chat_steps_open.insert(index);
        }
        cx.notify();
    }

    /// 撤回指定用户消息及其后的对话，并回退该轮期间的图片修改与撤销栈。
    pub(crate) fn retract_turn(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.chat.is_busy {
            return;
        }
        if self.chat.retract_at(index).is_none() {
            return;
        }
        let checkpoint = self
            .turn_checkpoints
            .iter()
            .position(|(turn, _)| *turn == index)
            .map(|position| self.turn_checkpoints.remove(position));
        self.turn_checkpoints.retain(|(turn, _)| *turn < index);
        self.chat_steps_open.clear();
        if let Some((_, checkpoint)) = checkpoint {
            let mut guard = self.lock_session();
            if let Some(session) = guard.as_mut() {
                session.restore_checkpoint(checkpoint);
            }
        }
        self.write_chat_to_current_session();
        self.save_chat_sessions_best_effort();
        let history = self
            .chat_sessions
            .session_for(&self.chat_session_key)
            .map(|session| llm_history_from_session(&session.messages))
            .unwrap_or_default();
        self.chat_controller
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .set_history(history);
        self.sync_preview_from_session();
        self.status_message = Some("已撤回该轮对话与相关修改".to_string());
        self.autosave_draft();
        cx.notify();
    }

    /// 收折/展开左侧栏（收折前提交正在进行的数值编辑）。
    pub(crate) fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        if self.value_edit_field.is_some() {
            self.commit_value_edit(cx);
        }
        self.sidebar_collapsed = !self.sidebar_collapsed;
        cx.notify();
    }

    /// 收折/展开右侧 AI 面板（收折前提交正在进行的数值编辑）。
    pub(crate) fn toggle_chat(&mut self, cx: &mut Context<Self>) {
        if self.value_edit_field.is_some() {
            self.commit_value_edit(cx);
        }
        self.chat_collapsed = !self.chat_collapsed;
        cx.notify();
    }

    /// 切换草稿面板的显示状态。
    pub(crate) fn toggle_drafts(&mut self, cx: &mut Context<Self>) {
        self.drafts_open = !self.drafts_open;
        self.model_menu_open = false;
        cx.notify();
    }

    /// 切换批量处理对话框的显示状态（运行中忽略）。
    pub(crate) fn toggle_batch(&mut self, cx: &mut Context<Self>) {
        if self.batch_running {
            return;
        }
        if self.batch_open {
            self.close_batch(cx);
            return;
        }
        self.batch_open = true;
        self.settings_open = false;
        self.drafts_open = false;
        self.model_menu_open = false;
        cx.notify();
    }

    /// 关闭批量处理对话框（运行中忽略）。
    pub(crate) fn close_batch(&mut self, cx: &mut Context<Self>) {
        if self.batch_running || !self.batch_open {
            return;
        }
        self.batch_open = false;
        cx.notify();
    }

    /// 选择批量处理的输入目录；输出目录未选择时默认设为 `<输入目录>/edited`。
    pub(crate) fn pick_batch_input_dir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.batch_running {
            return;
        }
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("选择输入目录".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let path = match prompt.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                Ok(Ok(None)) | Err(_) => None,
                Ok(Err(error)) => {
                    let message = format!("选择输入目录失败：{error:#}");
                    this.update_in(cx, |app, _window, cx| {
                        app.status_message = Some(message);
                        cx.notify();
                    })
                    .ok();
                    return;
                }
            };
            let Some(path) = path else { return };
            this.update_in(cx, |app, _window, cx| {
                if app.batch_output_dir.is_none() {
                    app.batch_output_dir = Some(path.join("edited"));
                }
                app.batch_input_dir = Some(path);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 选择批量处理的输出目录。
    pub(crate) fn pick_batch_output_dir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.batch_running {
            return;
        }
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("选择输出目录".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let path = match prompt.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                Ok(Ok(None)) | Err(_) => None,
                Ok(Err(error)) => {
                    let message = format!("选择输出目录失败：{error:#}");
                    this.update_in(cx, |app, _window, cx| {
                        app.status_message = Some(message);
                        cx.notify();
                    })
                    .ok();
                    return;
                }
            };
            let Some(path) = path else { return };
            this.update_in(cx, |app, _window, cx| {
                app.batch_output_dir = Some(path);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 切换批量处理的参数来源（运行中忽略）。
    pub(crate) fn set_batch_source(&mut self, source: BatchSource, cx: &mut Context<Self>) {
        if self.batch_running || self.batch_source == source {
            return;
        }
        self.batch_source = source;
        cx.notify();
    }

    /// 开始批量处理：校验目录与参数来源后在后台逐张执行。
    pub(crate) fn start_batch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.batch_running {
            return;
        }
        let Some(input_dir) = self.batch_input_dir.clone() else {
            self.status_message = Some("请先选择输入目录".to_string());
            cx.notify();
            return;
        };
        let inputs = batch::collect_batch_inputs(&input_dir);
        if inputs.is_empty() {
            self.status_message = Some("输入目录中没有可处理的图片".to_string());
            cx.notify();
            return;
        }
        let Some(output_dir) = self.batch_output_dir.clone() else {
            self.status_message = Some("请先选择输出目录".to_string());
            cx.notify();
            return;
        };
        let current_params = if self.batch_source == BatchSource::Current {
            match self.session_params() {
                Some(params) => params,
                None => {
                    self.status_message =
                        Some("当前没有打开的图片，无法使用当前编辑参数".to_string());
                    cx.notify();
                    return;
                }
            }
        } else {
            EditParams::default()
        };
        let params = self.batch_source.params(current_params);
        let suffix = batch::normalize_suffix(self.batch_suffix_input.read(cx).value());
        self.batch_running = true;
        self.batch_progress = (0, inputs.len());
        self.batch_report = None;
        self.batch_cancel_flag.store(false, Ordering::SeqCst);
        self.batch_suffix_input
            .update(cx, |input, cx| input.set_disabled(true, cx));
        cx.notify();

        let cancel = Arc::clone(&self.batch_cancel_flag);
        let (tx, rx) = channel::<BatchEvent>();
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .spawn(async move {
                    let progress_tx = tx.clone();
                    let report = batch::run_batch(
                        &inputs,
                        &output_dir,
                        &suffix,
                        &params,
                        move |done, total| {
                            let _ = progress_tx.send(BatchEvent::Progress(done, total));
                        },
                        || cancel.load(Ordering::SeqCst),
                    );
                    let _ = tx.send(BatchEvent::Done(report));
                })
                .detach();
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(50))
                    .await;
                while let Ok(event) = rx.try_recv() {
                    match event {
                        BatchEvent::Progress(done, total) => {
                            if this
                                .update_in(cx, |app, _window, cx| {
                                    app.batch_progress = (done, total);
                                    cx.notify();
                                })
                                .is_err()
                            {
                                return;
                            }
                        }
                        BatchEvent::Done(report) => {
                            let _ = this.update_in(cx, |app, _window, cx| {
                                app.finish_batch(report, cx);
                            });
                            return;
                        }
                    }
                }
            }
        })
        .detach();
    }

    /// 批量处理完成后的收尾：复位状态、写入结果与状态栏汇总。
    pub(crate) fn finish_batch(&mut self, report: BatchReport, cx: &mut Context<Self>) {
        self.batch_running = false;
        self.batch_progress = (report.items.len(), report.total);
        self.status_message = Some(batch_ui::report_text(&report));
        self.batch_report = Some(report);
        self.batch_suffix_input
            .update(cx, |input, cx| input.set_disabled(false, cx));
        cx.notify();
    }

    /// 请求取消批量处理；后台在下一张图片开始前停止。
    pub(crate) fn cancel_batch(&mut self, cx: &mut Context<Self>) {
        if self.batch_running {
            self.batch_cancel_flag.store(true, Ordering::SeqCst);
            cx.notify();
        }
    }

    /// 把当前面板消息写回当前键对应的会话（消息为空且尚无会话记录时不创建空会话）。
    fn write_chat_to_current_session(&mut self) {
        let key = self.chat_session_key.clone();
        let messages = session_messages_from_chat(&self.chat.messages);
        if messages.is_empty() && self.chat_sessions.session_for(&key).is_none() {
            return;
        }
        self.chat_sessions.ensure_session(&key).messages = messages;
    }

    /// 自动保存当前草稿：参数与消息数均未变化时跳过；失败静默。
    fn autosave_draft(&mut self) {
        let image_path = {
            let guard = self.lock_session();
            let Some(session) = guard.as_ref() else {
                return;
            };
            session
                .original()
                .path
                .as_ref()
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        let Some(params) = self.session_params() else {
            return;
        };
        let messages = session_messages_from_chat(&self.chat.messages);
        let snapshot = (params, messages.len());
        if self.draft_snapshot.as_ref() == Some(&snapshot) {
            return;
        }
        let id = match &self.active_draft_id {
            Some(id) => id.clone(),
            None => self.draft_store.next_id(),
        };
        let updated_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or(0);
        let draft = Draft {
            id: id.clone(),
            title: drafts::draft_title(&image_path),
            image_path,
            params,
            messages,
            updated_at,
        };
        self.draft_store.upsert(draft);
        self.save_drafts_best_effort();
        self.active_draft_id = Some(id);
        self.draft_snapshot = Some(snapshot);
    }

    /// 保存草稿到默认配置文件；失败忽略，不阻塞修图。
    fn save_drafts_best_effort(&self) {
        if let Some(path) = drafts::drafts_path() {
            let _ = drafts::save_to(&path, &self.draft_store);
        }
    }

    /// 删除指定草稿；若为当前草稿则解除当前草稿绑定。
    pub(crate) fn delete_draft(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.draft_store.remove(id) {
            return;
        }
        if self.active_draft_id.as_deref() == Some(id) {
            self.active_draft_id = None;
            self.draft_snapshot = None;
        }
        self.save_drafts_best_effort();
        cx.notify();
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
        self.angle_dragging = false;
        self.dragging_field = None;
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
        if self.value_edit_field.is_some() {
            self.commit_value_edit(cx);
        }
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
        self.autosave_draft();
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
                    let message = format!("打开文件对话框失败：{error:#}");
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
            this.update_in(cx, |app, window, cx| {
                app.open_image_from_path(path, window, cx);
            })
            .ok();
        })
        .detach();
    }

    /// 后台读取并打开指定路径的图片，完成后走统一的打开收尾。
    pub(crate) fn open_image_from_path(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { ImageDocument::open(&path) })
                .await;
            this.update_in(cx, |app, window, cx| app.finish_open(result, window, cx))
                .ok();
        })
        .detach();
    }

    fn on_external_paths_drop(
        &mut self,
        paths: &ExternalPaths,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match first_image_path(paths.paths()) {
            Some(path) => {
                let path = path.to_path_buf();
                self.open_image_from_path(path, window, cx);
            }
            None => {
                self.status_message = Some("拖入的文件不是支持的图片格式".to_string());
                cx.notify();
            }
        }
    }

    fn finish_open(
        &mut self,
        result: Result<ImageDocument>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(document) => {
                let key = document
                    .path
                    .as_ref()
                    .map(|path| path.to_string_lossy().into_owned())
                    .unwrap_or_default();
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
                self.angle_dragging = false;
                self.adjust_tab = adjust_bar::AdjustTab::Exposure;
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
                self.document_revision = self.document_revision.wrapping_add(1);
                self.compare_original = false;
                self.preview.reset_view();
                if let Some(old) = self.preview_texture.take() {
                    cx.drop_image(old.image, Some(window));
                }
                // 对话跟随草稿：直接打开图片得到空白对话，不再按图片路径恢复 sessions.json。
                self.chat_session_key = key;
                self.chat.messages.clear();
                self.chat.streaming.clear();
                self.chat.streaming_reasoning.clear();
                self.turn_checkpoints.clear();
                self.chat_steps_open.clear();
                self.chat_controller
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .set_history(Vec::new());
                self.active_draft_id = None;
                self.draft_snapshot = None;
            }
            Err(error) => {
                self.status_message = Some(format!("打开图片失败：{error:#}"));
            }
        }
        cx.notify();
    }

    /// 打开草稿：恢复图片、参数与原对话，并绑定当前草稿 id。
    pub(crate) fn open_draft(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.draft_store.get(id).cloned() else {
            self.status_message = Some("打开草稿失败：草稿不存在".to_string());
            cx.notify();
            return;
        };
        let document = match ImageDocument::open(&draft.image_path) {
            Ok(document) => document,
            Err(error) => {
                self.status_message = Some(format!("打开草稿失败：{error}"));
                cx.notify();
                return;
            }
        };
        let mut session = EditSession::new(document);
        if let Err(error) = session.restore_params(draft.params) {
            self.status_message = Some(format!("打开草稿失败：{error}"));
            cx.notify();
            return;
        }
        let rendered = session.render();
        {
            let mut guard = self.lock_session();
            *guard = Some(session);
        }
        *self
            .image
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
        self.angle_dragging = false;
        self.adjust_tab = adjust_bar::AdjustTab::Exposure;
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
        self.document_revision = self.document_revision.wrapping_add(1);
        self.compare_original = false;
        self.preview.reset_view();
        if let Some(old) = self.preview_texture.take() {
            cx.drop_image(old.image, Some(window));
        }
        self.chat.messages = chat_messages_from_session(&draft.messages);
        self.chat.streaming.clear();
        self.chat.streaming_reasoning.clear();
        self.turn_checkpoints.clear();
        self.chat_steps_open.clear();
        self.chat_session_key = draft.image_path.clone();
        self.chat_controller
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .set_history(llm_history_from_session(&draft.messages));
        self.active_draft_id = Some(draft.id.clone());
        self.draft_snapshot = Some((draft.params, draft.messages.len()));
        self.drafts_open = false;
        self.model_menu_open = false;
        self.status_message = Some(format!("已打开草稿 {}", draft.title));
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
        self.autosave_draft();
        cx.notify();
    }

    pub(crate) fn reset_exposure(&mut self, cx: &mut Context<Self>) {
        self.dragging_field = None;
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
        self.autosave_draft();
        self.preview.reset_view();
        self.region_selection = None;
        self.region_anchor = None;
        self.region_dragging = false;
        cx.notify();
    }

    pub(crate) fn rotate_by(&mut self, delta: f32, cx: &mut Context<Self>) {
        let Some(current) = self.session_params().map(|params| params.rotation_degrees) else {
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
            let region =
                EraseRegion::new(selection.x, selection.y, selection.width, selection.height);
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
                self.autosave_draft();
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
                self.autosave_draft();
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
                self.autosave_draft();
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
        self.autosave_draft();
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
                self.autosave_draft();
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

    /// 读取指定参数字段的当前值（无会话时为默认值）。
    fn field_value(&self, field: ValueField) -> f32 {
        let Some(params) = self.session_params() else {
            return 0.0;
        };
        let layer = params.regions[self.region_index.min(MAX_REGION_LAYERS - 1)];
        match field {
            ValueField::Exposure => params.exposure_ev,
            ValueField::Temperature => params.temperature_k,
            ValueField::Tint => params.tint,
            ValueField::LevelsBlack => params.levels.black_point,
            ValueField::LevelsWhite => params.levels.white_point,
            ValueField::LevelsGamma => params.levels.gamma,
            ValueField::CurveShadows => params.curve.shadows,
            ValueField::CurveMidtones => params.curve.midtones,
            ValueField::CurveHighlights => params.curve.highlights,
            ValueField::DetailSharpen => params.detail.sharpen_amount,
            ValueField::DetailDenoise => params.detail.denoise_strength,
            ValueField::CutoutTolerance => params.cutout.tolerance,
            ValueField::CutoutFeather => params.cutout.feather,
            ValueField::ToneShadows => params.tone.shadows,
            ValueField::ToneHighlights => params.tone.highlights,
            ValueField::RegionExposure => layer.exposure_ev,
            ValueField::RegionFeather => layer.feather,
            ValueField::BeautySmooth => params.beauty.smooth,
            ValueField::BeautyWhiten => params.beauty.whiten,
            ValueField::BeautyTone => params.beauty.tone,
            ValueField::BeautyBlemish => params.beauty.blemish,
            ValueField::BeautyDarkCircles => params.beauty.dark_circles,
            ValueField::BeautyNasolabial => params.beauty.nasolabial,
            ValueField::BeautyNeckLines => params.beauty.neck_lines,
            ValueField::BeautyEvenTone => params.beauty.even_tone,
            ValueField::BeautyOilControl => params.beauty.oil_control,
            ValueField::FaceSlim => params.face_shape.slim_face,
            ValueField::FaceEyes => params.face_shape.big_eyes,
            ValueField::FaceNose => params.face_shape.slim_nose,
            ValueField::FaceChin => params.face_shape.chin,
            ValueField::FaceCheekbones => params.face_shape.cheekbones,
            ValueField::FacePhiltrum => params.face_shape.philtrum,
            ValueField::FaceJawline => params.face_shape.jawline,
            ValueField::FaceBrows => params.face_shape.brows,
            ValueField::FaceEyeSpacing => params.face_shape.eye_spacing,
            ValueField::FaceInnerCorner => params.face_shape.inner_corner,
            ValueField::FaceOuterCorner => params.face_shape.outer_corner,
            ValueField::FaceLowerLid => params.face_shape.lower_lid,
            ValueField::FaceAegyoSal => params.face_shape.aegyo_sal,
            ValueField::FaceEyeBags => params.face_shape.eye_bags,
            ValueField::FaceNoseWidth => params.face_shape.nose_width,
            ValueField::FaceNoseLength => params.face_shape.nose_length,
            ValueField::FaceMouthCorner => params.face_shape.mouth_corner,
            ValueField::FaceLips => params.face_shape.lips,
            ValueField::FaceForeheadHeight => params.face_shape.forehead_height,
            ValueField::FaceHairline => params.face_shape.hairline,
            ValueField::FaceTemples => params.face_shape.temples,
            ValueField::FaceCrown => params.face_shape.crown,
            ValueField::BodySlim => params.body.slim_body,
            ValueField::BodyWaist => params.body.slim_waist,
            ValueField::BodyLegs => params.body.slim_legs,
            ValueField::BodyLongLegs => params.body.long_legs,
            ValueField::BodyNeck => params.body.neck,
            ValueField::BodyShoulders => params.body.shoulders,
            ValueField::BodyTrapezius => params.body.trapezius,
            ValueField::BodyArms => params.body.arms,
            ValueField::MakeupLipstick => params.makeup.lipstick,
            ValueField::MakeupBlush => params.makeup.blush,
            ValueField::MakeupEyeshadow => params.makeup.eyeshadow,
            ValueField::MakeupContour => params.makeup.contour,
            ValueField::MakeupHighlight => params.makeup.highlight,
            ValueField::MakeupDoubleEyelid => params.makeup.double_eyelid,
            ValueField::MakeupBrows => params.makeup.brows,
            ValueField::MakeupNoseShadow => params.makeup.nose_shadow,
            ValueField::MakeupHairlineShadow => params.makeup.hairline_shadow,
            ValueField::MakeupContacts => params.makeup.contacts,
            ValueField::BackgroundBlur => params.background_blur.strength,
            ValueField::MeshWarpStrength => params.mesh_warp.strength,
        }
    }

    /// 把滑块位置比例换算为该字段的实际参数值（与各 bar 的纯函数一致）。
    fn value_from_fraction(field: ValueField, fraction: f32) -> f32 {
        match field {
            ValueField::Exposure => adjust_bar::ev_from_fraction(fraction),
            ValueField::Temperature => white_balance_bar::temperature_from_fraction(fraction),
            ValueField::Tint => white_balance_bar::tint_from_fraction(fraction),
            ValueField::LevelsBlack => levels_bar::black_from_fraction(fraction),
            ValueField::LevelsWhite => levels_bar::white_from_fraction(fraction),
            ValueField::LevelsGamma => levels_bar::gamma_from_fraction(fraction),
            ValueField::CurveShadows | ValueField::CurveMidtones | ValueField::CurveHighlights => {
                curve_bar::curve_value_from_fraction(fraction)
            }
            ValueField::DetailSharpen => detail_bar::sharpen_from_fraction(fraction),
            ValueField::DetailDenoise => detail_bar::denoise_from_fraction(fraction),
            ValueField::CutoutTolerance => cutout_bar::tolerance_from_fraction(fraction),
            ValueField::CutoutFeather => cutout_bar::feather_from_fraction(fraction),
            ValueField::ToneShadows | ValueField::ToneHighlights => {
                tone_bar::tone_from_fraction(fraction)
            }
            ValueField::RegionExposure => region_bar::region_exposure_from_fraction(fraction),
            ValueField::RegionFeather => region_bar::region_feather_from_fraction(fraction),
            ValueField::BeautySmooth
            | ValueField::BeautyWhiten
            | ValueField::BeautyBlemish
            | ValueField::BeautyDarkCircles
            | ValueField::BeautyNasolabial
            | ValueField::BeautyNeckLines
            | ValueField::BeautyEvenTone
            | ValueField::BeautyOilControl => {
                beauty_bar::beauty_from_fraction(fraction)
            }
            ValueField::BeautyTone => beauty_bar::tone_from_fraction(fraction),
            ValueField::FaceSlim | ValueField::FaceEyes | ValueField::FaceNose => {
                face_shape_bar::unit_from_fraction(fraction)
            }
            ValueField::FaceChin => face_shape_bar::chin_from_fraction(fraction),
            ValueField::FaceCheekbones
            | ValueField::FacePhiltrum
            | ValueField::FaceJawline
            | ValueField::FaceBrows
            | ValueField::FaceEyeSpacing
            | ValueField::FaceInnerCorner
            | ValueField::FaceOuterCorner
            | ValueField::FaceLowerLid
            | ValueField::FaceAegyoSal
            | ValueField::FaceEyeBags
            | ValueField::FaceNoseWidth
            | ValueField::FaceNoseLength
            | ValueField::FaceMouthCorner
            | ValueField::FaceLips
            | ValueField::FaceForeheadHeight
            | ValueField::FaceHairline
            | ValueField::FaceTemples
            | ValueField::FaceCrown
            | ValueField::BodyNeck
            | ValueField::BodyShoulders
            | ValueField::BodyTrapezius
            | ValueField::BodyArms => face_shape_bar::signed_from_fraction(fraction),
            ValueField::BodySlim
            | ValueField::BodyWaist
            | ValueField::BodyLegs
            | ValueField::BodyLongLegs => body_bar::unit_from_fraction(fraction),
            ValueField::MakeupLipstick
            | ValueField::MakeupBlush
            | ValueField::MakeupEyeshadow
            | ValueField::MakeupContour
            | ValueField::MakeupHighlight
            | ValueField::MakeupDoubleEyelid
            | ValueField::MakeupBrows
            | ValueField::MakeupNoseShadow
            | ValueField::MakeupHairlineShadow
            | ValueField::MakeupContacts => makeup_bar::unit_from_fraction(fraction),
            ValueField::BackgroundBlur => background_blur_bar::strength_from_fraction(fraction),
            ValueField::MeshWarpStrength => face_shape_bar::unit_from_fraction(fraction),
        }
    }

    /// 把参数值写入编辑会话：复用各页签既有的 `set_*` 入口（历史与预览刷新一致）。
    pub(crate) fn apply_field(&mut self, field: ValueField, value: f32, cx: &mut Context<Self>) {
        let Some(params) = self.session_params() else {
            return;
        };
        let layer = params.regions[self.region_index.min(MAX_REGION_LAYERS - 1)];
        match field {
            ValueField::Exposure => self.set_exposure(value, cx),
            ValueField::Temperature => self.set_white_balance(value, params.tint, cx),
            ValueField::Tint => self.set_white_balance(params.temperature_k, value, cx),
            ValueField::LevelsBlack => self.set_levels(
                Levels {
                    black_point: value,
                    ..params.levels
                },
                cx,
            ),
            ValueField::LevelsWhite => self.set_levels(
                Levels {
                    white_point: value,
                    ..params.levels
                },
                cx,
            ),
            ValueField::LevelsGamma => self.set_levels(
                Levels {
                    gamma: value,
                    ..params.levels
                },
                cx,
            ),
            ValueField::CurveShadows => self.set_curve(
                Curve {
                    shadows: value,
                    ..params.curve
                },
                cx,
            ),
            ValueField::CurveMidtones => self.set_curve(
                Curve {
                    midtones: value,
                    ..params.curve
                },
                cx,
            ),
            ValueField::CurveHighlights => self.set_curve(
                Curve {
                    highlights: value,
                    ..params.curve
                },
                cx,
            ),
            ValueField::DetailSharpen => self.set_detail(
                Detail {
                    sharpen_amount: value,
                    ..params.detail
                },
                cx,
            ),
            ValueField::DetailDenoise => self.set_detail(
                Detail {
                    denoise_strength: value,
                    ..params.detail
                },
                cx,
            ),
            ValueField::CutoutTolerance => self.set_cutout(
                Cutout {
                    tolerance: value,
                    ..params.cutout
                },
                cx,
            ),
            ValueField::CutoutFeather => self.set_cutout(
                Cutout {
                    feather: value,
                    ..params.cutout
                },
                cx,
            ),
            ValueField::ToneShadows => self.set_tone_mapping(
                ToneMapping {
                    shadows: value,
                    ..params.tone
                },
                cx,
            ),
            ValueField::ToneHighlights => self.set_tone_mapping(
                ToneMapping {
                    highlights: value,
                    ..params.tone
                },
                cx,
            ),
            ValueField::RegionExposure => self.set_region_layer(
                RegionLayer {
                    exposure_ev: value,
                    ..layer
                },
                cx,
            ),
            ValueField::RegionFeather => self.set_region_layer(
                RegionLayer {
                    feather: value,
                    ..layer
                },
                cx,
            ),
            ValueField::BeautySmooth => self.set_beauty(
                SkinBeauty {
                    smooth: value,
                    ..params.beauty
                },
                cx,
            ),
            ValueField::BeautyWhiten => self.set_beauty(
                SkinBeauty {
                    whiten: value,
                    ..params.beauty
                },
                cx,
            ),
            ValueField::BeautyTone => self.set_beauty(
                SkinBeauty {
                    tone: value,
                    ..params.beauty
                },
                cx,
            ),
            ValueField::BeautyBlemish => self.set_beauty(
                SkinBeauty {
                    blemish: value,
                    ..params.beauty
                },
                cx,
            ),
            ValueField::BeautyDarkCircles => self.set_beauty(
                SkinBeauty {
                    dark_circles: value,
                    ..params.beauty
                },
                cx,
            ),
            ValueField::BeautyNasolabial => self.set_beauty(
                SkinBeauty {
                    nasolabial: value,
                    ..params.beauty
                },
                cx,
            ),
            ValueField::BeautyNeckLines => self.set_beauty(
                SkinBeauty {
                    neck_lines: value,
                    ..params.beauty
                },
                cx,
            ),
            ValueField::BeautyEvenTone => self.set_beauty(
                SkinBeauty {
                    even_tone: value,
                    ..params.beauty
                },
                cx,
            ),
            ValueField::BeautyOilControl => self.set_beauty(
                SkinBeauty {
                    oil_control: value,
                    ..params.beauty
                },
                cx,
            ),
            ValueField::FaceSlim => self.set_face_shape(
                FaceShape {
                    slim_face: value,
                    ..params.face_shape
                },
                cx,
            ),
            ValueField::FaceEyes => self.set_face_shape(
                FaceShape {
                    big_eyes: value,
                    ..params.face_shape
                },
                cx,
            ),
            ValueField::FaceNose => self.set_face_shape(
                FaceShape {
                    slim_nose: value,
                    ..params.face_shape
                },
                cx,
            ),
            ValueField::FaceChin => self.set_face_shape(
                FaceShape {
                    chin: value,
                    ..params.face_shape
                },
                cx,
            ),
            ValueField::FaceCheekbones => self.set_face_shape(
                FaceShape {
                    cheekbones: value,
                    ..params.face_shape
                },
                cx,
            ),
            ValueField::FacePhiltrum => self.set_face_shape(
                FaceShape {
                    philtrum: value,
                    ..params.face_shape
                },
                cx,
            ),
            ValueField::FaceJawline => self.set_face_shape(
                FaceShape {
                    jawline: value,
                    ..params.face_shape
                },
                cx,
            ),
            ValueField::FaceBrows => self.set_face_shape(
                FaceShape {
                    brows: value,
                    ..params.face_shape
                },
                cx,
            ),
            ValueField::FaceEyeSpacing => self.set_face_shape(
                FaceShape {
                    eye_spacing: value,
                    ..params.face_shape
                },
                cx,
            ),
            ValueField::FaceInnerCorner => self.set_face_shape(
                FaceShape {
                    inner_corner: value,
                    ..params.face_shape
                },
                cx,
            ),
            ValueField::FaceOuterCorner => self.set_face_shape(
                FaceShape {
                    outer_corner: value,
                    ..params.face_shape
                },
                cx,
            ),
            ValueField::FaceLowerLid => self.set_face_shape(
                FaceShape {
                    lower_lid: value,
                    ..params.face_shape
                },
                cx,
            ),
            ValueField::FaceAegyoSal => self.set_face_shape(
                FaceShape {
                    aegyo_sal: value,
                    ..params.face_shape
                },
                cx,
            ),
            ValueField::FaceEyeBags => self.set_face_shape(
                FaceShape {
                    eye_bags: value,
                    ..params.face_shape
                },
                cx,
            ),
            ValueField::FaceNoseWidth => self.set_face_shape(
                FaceShape {
                    nose_width: value,
                    ..params.face_shape
                },
                cx,
            ),
            ValueField::FaceNoseLength => self.set_face_shape(
                FaceShape {
                    nose_length: value,
                    ..params.face_shape
                },
                cx,
            ),
            ValueField::FaceMouthCorner => self.set_face_shape(
                FaceShape {
                    mouth_corner: value,
                    ..params.face_shape
                },
                cx,
            ),
            ValueField::FaceLips => self.set_face_shape(
                FaceShape {
                    lips: value,
                    ..params.face_shape
                },
                cx,
            ),
            ValueField::FaceForeheadHeight => self.set_face_shape(
                FaceShape {
                    forehead_height: value,
                    ..params.face_shape
                },
                cx,
            ),
            ValueField::FaceHairline => self.set_face_shape(
                FaceShape {
                    hairline: value,
                    ..params.face_shape
                },
                cx,
            ),
            ValueField::FaceTemples => self.set_face_shape(
                FaceShape {
                    temples: value,
                    ..params.face_shape
                },
                cx,
            ),
            ValueField::FaceCrown => self.set_face_shape(
                FaceShape {
                    crown: value,
                    ..params.face_shape
                },
                cx,
            ),
            ValueField::BodySlim => self.set_body(
                BodyShape {
                    slim_body: value,
                    ..params.body
                },
                cx,
            ),
            ValueField::BodyWaist => self.set_body(
                BodyShape {
                    slim_waist: value,
                    ..params.body
                },
                cx,
            ),
            ValueField::BodyLegs => self.set_body(
                BodyShape {
                    slim_legs: value,
                    ..params.body
                },
                cx,
            ),
            ValueField::BodyLongLegs => self.set_body(
                BodyShape {
                    long_legs: value,
                    ..params.body
                },
                cx,
            ),
            ValueField::BodyNeck => self.set_body(
                BodyShape {
                    neck: value,
                    ..params.body
                },
                cx,
            ),
            ValueField::BodyShoulders => self.set_body(
                BodyShape {
                    shoulders: value,
                    ..params.body
                },
                cx,
            ),
            ValueField::BodyTrapezius => self.set_body(
                BodyShape {
                    trapezius: value,
                    ..params.body
                },
                cx,
            ),
            ValueField::BodyArms => self.set_body(
                BodyShape {
                    arms: value,
                    ..params.body
                },
                cx,
            ),
            ValueField::MakeupLipstick => self.set_makeup(
                Makeup {
                    lipstick: value,
                    ..params.makeup
                },
                cx,
            ),
            ValueField::MakeupBlush => self.set_makeup(
                Makeup {
                    blush: value,
                    ..params.makeup
                },
                cx,
            ),
            ValueField::MakeupEyeshadow => self.set_makeup(
                Makeup {
                    eyeshadow: value,
                    ..params.makeup
                },
                cx,
            ),
            ValueField::MakeupContour => self.set_makeup(
                Makeup {
                    contour: value,
                    ..params.makeup
                },
                cx,
            ),
            ValueField::MakeupHighlight => self.set_makeup(
                Makeup {
                    highlight: value,
                    ..params.makeup
                },
                cx,
            ),
            ValueField::MakeupDoubleEyelid => self.set_makeup(
                Makeup {
                    double_eyelid: value,
                    ..params.makeup
                },
                cx,
            ),
            ValueField::MakeupBrows => self.set_makeup(
                Makeup {
                    brows: value,
                    ..params.makeup
                },
                cx,
            ),
            ValueField::MakeupNoseShadow => self.set_makeup(
                Makeup {
                    nose_shadow: value,
                    ..params.makeup
                },
                cx,
            ),
            ValueField::MakeupHairlineShadow => self.set_makeup(
                Makeup {
                    hairline_shadow: value,
                    ..params.makeup
                },
                cx,
            ),
            ValueField::MakeupContacts => self.set_makeup(
                Makeup {
                    contacts: value,
                    ..params.makeup
                },
                cx,
            ),
            ValueField::BackgroundBlur => self.set_background_blur(
                BackgroundBlur {
                    strength: value,
                    ..params.background_blur
                },
                cx,
            ),
            ValueField::MeshWarpStrength => self.set_mesh_warp_params(
                MeshWarp {
                    strength: value,
                    ..params.mesh_warp
                },
                cx,
            ),
        }
    }

    /// 点击/拖动某字段的滑块：先提交进行中的数值编辑，再按轨道 bounds 换算并应用。
    pub(crate) fn on_field_slider_mouse_down(
        &mut self,
        field: ValueField,
        event: &MouseDownEvent,
        cx: &mut Context<Self>,
    ) {
        if !self.has_session() {
            return;
        }
        if self.value_edit_field.is_some() {
            self.commit_value_edit(cx);
        }
        // 双击滑块轨道复位（与旧行为一致：曝光归零、色温回中性、色调回零）。
        if event.click_count >= 2 {
            let reset = match field {
                ValueField::Exposure => Some(0.0),
                ValueField::Temperature => Some(white_balance_bar::TEMPERATURE_NEUTRAL_K),
                ValueField::Tint => Some(0.0),
                _ => None,
            };
            if let Some(value) = reset {
                self.dragging_field = None;
                self.apply_field(field, value, cx);
                return;
            }
        }
        self.dragging_field = Some(field);
        self.begin_session_interaction();
        let bounds = self.slider_slots.get(field).get();
        let fraction = control_row::fraction_in_bounds(bounds, event.position.x);
        let value = Self::value_from_fraction(field, fraction);
        self.apply_field(field, value, cx);
    }

    /// 滑块拖动中的鼠标移动：保持字段不变，按轨道 bounds 更新参数。
    pub(crate) fn on_field_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(field) = self.dragging_field else {
            return;
        };
        if !event.dragging() {
            self.dragging_field = None;
            self.end_session_interaction();
            return;
        }
        let bounds = self.slider_slots.get(field).get();
        let fraction = control_row::fraction_in_bounds(bounds, event.position.x);
        let value = Self::value_from_fraction(field, fraction);
        self.apply_field(field, value, cx);
    }

    /// 松开鼠标：结束滑块拖动并提交一条交互历史。
    pub(crate) fn on_field_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        if self.dragging_field.take().is_some() {
            self.end_session_interaction();
        }
    }

    /// 进入某字段的手动数值编辑态：预填纯数字并全选聚焦。
    pub(crate) fn begin_value_edit(
        &mut self,
        field: ValueField,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.value_edit_field == Some(field) {
            let handle = self.value_edit_input.read(cx).handle();
            window.focus(&handle, cx);
            return;
        }
        if self.value_edit_field.is_some() {
            self.commit_value_edit(cx);
        }
        let text = control_row::number_input_text(field, self.field_value(field));
        self.value_edit_input.update(cx, |input, cx| {
            input.set_value(&text, cx);
            input.select_all(cx);
        });
        self.value_edit_field = Some(field);
        let handle = self.value_edit_input.read(cx).handle();
        window.focus(&handle, cx);
        cx.notify();
    }

    /// 提交手动输入的数值：合法则走对应 setter 并进历史，非法时在状态栏提示。
    pub(crate) fn commit_value_edit(&mut self, cx: &mut Context<Self>) {
        let Some(field) = self.value_edit_field.take() else {
            return;
        };
        let text = self.value_edit_input.read(cx).value().to_string();
        let (min, max, step) = control_row::value_range(field);
        match control_row::parse_number(&text, min, max, step) {
            Some(value) => self.apply_field(field, value, cx),
            None => {
                self.status_message = Some(control_row::value_hint_text(field));
                cx.notify();
            }
        }
    }

    /// 取消手动输入，不改变当前参数值。
    pub(crate) fn cancel_value_edit(&mut self, cx: &mut Context<Self>) {
        if self.value_edit_field.take().is_some() {
            cx.notify();
        }
    }

    /// 切换调整栏页签（不修改任何编辑参数）。
    pub(crate) fn set_adjust_tab(&mut self, tab: adjust_bar::AdjustTab, cx: &mut Context<Self>) {
        if self.value_edit_field.is_some() {
            self.commit_value_edit(cx);
        }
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
                self.autosave_draft();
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
                self.autosave_draft();
                cx.notify();
            }
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
    }

    pub(crate) fn reset_white_balance(&mut self, cx: &mut Context<Self>) {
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
                self.autosave_draft();
                self.status_message = Some("已自动校正白平衡".to_string());
                cx.notify();
            }
            Err(()) => {
                self.status_message = Some("无法自动校正白平衡：图像过暗".to_string());
                cx.notify();
            }
        }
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
                self.autosave_draft();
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
                self.autosave_draft();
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
                self.autosave_draft();
                self.status_message = Some("已自动计算色阶".to_string());
                cx.notify();
            }
            Err(error) => {
                self.status_message = Some(error);
                cx.notify();
            }
        }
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
                self.autosave_draft();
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
                self.autosave_draft();
                cx.notify();
            }
            Ok(None) => cx.notify(),
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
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
                self.autosave_draft();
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
                self.autosave_draft();
                cx.notify();
            }
            Ok(None) => cx.notify(),
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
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
                self.autosave_draft();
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
                self.autosave_draft();
                cx.notify();
            }
            Ok(None) => cx.notify(),
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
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
                self.autosave_draft();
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
                self.autosave_draft();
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
                self.autosave_draft();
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
                self.autosave_draft();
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
                self.autosave_draft();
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

    /// 把美体参数写入编辑会话并重渲染共享文档（绝对参数，失败不改图）。
    pub(crate) fn set_body(&mut self, body: BodyShape, cx: &mut Context<Self>) {
        let outcome: std::result::Result<ImageDocument, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            if session.params().body == body {
                return;
            }
            match session.set_body(body) {
                Ok(()) => Ok(session.render()),
                Err(error) => Err(format!("美体设置失败：{error}")),
            }
        };
        match outcome {
            Ok(rendered) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                self.autosave_draft();
                cx.notify();
            }
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
    }

    /// 重置美体参数为默认值并刷新预览；无变化时也刷新界面。
    pub(crate) fn reset_body(&mut self, cx: &mut Context<Self>) {
        let outcome: std::result::Result<Option<ImageDocument>, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            let changed = session.params().body != BodyShape::default();
            match session.set_body(BodyShape::default()) {
                Ok(()) if changed => Ok(Some(session.render())),
                Ok(()) => Ok(None),
                Err(error) => Err(format!("美体设置失败：{error}")),
            }
        };
        match outcome {
            Ok(Some(rendered)) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                self.autosave_draft();
                self.status_message = Some("已重置美体".to_string());
                cx.notify();
            }
            Ok(None) => {
                self.status_message = Some("已重置美体".to_string());
                cx.notify();
            }
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
    }

    /// 把妆容参数写入编辑会话并重渲染共享文档（绝对参数，失败不改图）。
    pub(crate) fn set_makeup(&mut self, makeup: Makeup, cx: &mut Context<Self>) {
        let outcome: std::result::Result<ImageDocument, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            if session.params().makeup == makeup {
                return;
            }
            match session.set_makeup(makeup) {
                Ok(()) => Ok(session.render()),
                Err(error) => Err(format!("妆容设置失败：{error}")),
            }
        };
        match outcome {
            Ok(rendered) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                self.autosave_draft();
                cx.notify();
            }
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
    }

    /// 重置妆容参数为默认值并刷新预览；无变化时也刷新界面。
    pub(crate) fn reset_makeup(&mut self, cx: &mut Context<Self>) {
        let outcome: std::result::Result<Option<ImageDocument>, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            let changed = session.params().makeup != Makeup::default();
            match session.set_makeup(Makeup::default()) {
                Ok(()) if changed => Ok(Some(session.render())),
                Ok(()) => Ok(None),
                Err(error) => Err(format!("妆容设置失败：{error}")),
            }
        };
        match outcome {
            Ok(Some(rendered)) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                self.autosave_draft();
                self.status_message = Some("已重置妆容".to_string());
                cx.notify();
            }
            Ok(None) => {
                self.status_message = Some("已重置妆容".to_string());
                cx.notify();
            }
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
    }

    /// 套用一键妆容预设并刷新预览；无变化时也刷新界面。
    pub(crate) fn apply_makeup_preset(&mut self, cx: &mut Context<Self>) {
        let outcome: std::result::Result<Option<ImageDocument>, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            let preset = Makeup::preset();
            let changed = session.params().makeup != preset;
            match session.set_makeup(preset) {
                Ok(()) if changed => Ok(Some(session.render())),
                Ok(()) => Ok(None),
                Err(error) => Err(format!("妆容设置失败：{error}")),
            }
        };
        match outcome {
            Ok(Some(rendered)) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                self.autosave_draft();
                self.status_message = Some("已套用一键妆容".to_string());
                cx.notify();
            }
            Ok(None) => {
                self.status_message = Some("已套用一键妆容".to_string());
                cx.notify();
            }
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
    }

    /// 把背景虚化参数写入编辑会话并重渲染共享文档（绝对参数，失败不改图）。
    pub(crate) fn set_background_blur(&mut self, blur: BackgroundBlur, cx: &mut Context<Self>) {
        let outcome: std::result::Result<ImageDocument, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            if session.params().background_blur == blur {
                return;
            }
            match session.set_background_blur(blur) {
                Ok(()) => Ok(session.render()),
                Err(error) => Err(format!("背景虚化设置失败：{error}")),
            }
        };
        match outcome {
            Ok(rendered) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                self.autosave_draft();
                cx.notify();
            }
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
    }

    /// 重置背景虚化参数为默认值并刷新预览；无变化时也刷新界面。
    pub(crate) fn reset_background_blur(&mut self, cx: &mut Context<Self>) {
        let outcome: std::result::Result<Option<ImageDocument>, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            let changed = session.params().background_blur != BackgroundBlur::default();
            match session.set_background_blur(BackgroundBlur::default()) {
                Ok(()) if changed => Ok(Some(session.render())),
                Ok(()) => Ok(None),
                Err(error) => Err(format!("背景虚化设置失败：{error}")),
            }
        };
        match outcome {
            Ok(Some(rendered)) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                self.autosave_draft();
                self.status_message = Some("已重置背景虚化".to_string());
                cx.notify();
            }
            Ok(None) => {
                self.status_message = Some("已重置背景虚化".to_string());
                cx.notify();
            }
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
    }

    /// 把参考图网格变形参数写入编辑会话并重渲染共享文档（绝对参数，失败不改图）。
    pub(crate) fn set_mesh_warp_params(&mut self, warp: MeshWarp, cx: &mut Context<Self>) {
        let outcome: std::result::Result<ImageDocument, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            if session.params().mesh_warp == warp {
                return;
            }
            match session.set_mesh_warp(warp) {
                Ok(()) => Ok(session.render()),
                Err(error) => Err(format!("参考变形设置失败：{error}")),
            }
        };
        match outcome {
            Ok(rendered) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                self.autosave_draft();
                cx.notify();
            }
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
    }

    /// 打开参考照片选择对话框，后台提取归一化关键点并写入会话。
    pub(crate) fn open_reference_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("选择参考照片".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let path = match prompt.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                Ok(Ok(None)) => None,
                Ok(Err(error)) => {
                    let message = format!("选择参考照片失败：{error:#}");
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
                .spawn(async move { crate::engine::mesh::extract_reference_from_file(&path) })
                .await;
            this.update_in(cx, |app, _window, cx| app.apply_reference_result(result, cx))
                .ok();
        })
        .detach();
    }

    /// 处理参考照片提取结果：成功写入会话并刷新预览，无脸或失败写入状态栏。
    fn apply_reference_result(
        &mut self,
        result: std::result::Result<Option<MeshPoints>, String>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(Some(reference)) => {
                let outcome: std::result::Result<ImageDocument, String> = {
                    let mut guard = self.lock_session();
                    let Some(session) = guard.as_mut() else {
                        return;
                    };
                    let current = session.params().mesh_warp;
                    let strength = if current.strength == 0.0 {
                        crate::engine::mesh::MESH_DEFAULT_STRENGTH
                    } else {
                        current.strength
                    };
                    let warp = MeshWarp {
                        strength,
                        reference,
                    };
                    match session.set_mesh_warp(warp) {
                        Ok(()) => Ok(session.render()),
                        Err(error) => Err(format!("参考变形设置失败：{error}")),
                    }
                };
                match outcome {
                    Ok(rendered) => {
                        *self
                            .image
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                        self.document_revision = self.document_revision.wrapping_add(1);
                        self.autosave_draft();
                        self.status_message = Some("已载入参考照片".to_string());
                        cx.notify();
                    }
                    Err(message) => {
                        self.status_message = Some(message);
                        cx.notify();
                    }
                }
            }
            Ok(None) => {
                self.status_message = Some("参考照片中未检测到人脸".to_string());
                cx.notify();
            }
            Err(error) => {
                self.status_message = Some(error);
                cx.notify();
            }
        }
    }

    /// 清除参考照片并恢复默认参考变形；无变化时也刷新界面。
    pub(crate) fn clear_mesh_warp(&mut self, cx: &mut Context<Self>) {
        let outcome: std::result::Result<Option<ImageDocument>, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            let changed = session.params().mesh_warp != MeshWarp::default();
            match session.set_mesh_warp(MeshWarp::default()) {
                Ok(()) if changed => Ok(Some(session.render())),
                Ok(()) => Ok(None),
                Err(error) => Err(format!("参考变形设置失败：{error}")),
            }
        };
        match outcome {
            Ok(Some(rendered)) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                self.autosave_draft();
                self.status_message = Some("已清除参考照片".to_string());
                cx.notify();
            }
            Ok(None) => {
                self.status_message = Some("已清除参考照片".to_string());
                cx.notify();
            }
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
    }

    /// 套用内置美颜配方并刷新预览；参数确有变化才重渲染，成功始终提示配方名称。
    pub(crate) fn apply_recipe(&mut self, recipe: RecipeId, cx: &mut Context<Self>) {
        let outcome: std::result::Result<Option<ImageDocument>, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            let preset = recipe.recipe();
            let current = session.params();
            let changed = current.beauty != preset.beauty
                || current.face_shape != preset.face_shape
                || current.body != preset.body
                || current.makeup != preset.makeup
                || current.background_blur != preset.background_blur;
            match session.apply_recipe(&preset) {
                Ok(()) if changed => Ok(Some(session.render())),
                Ok(()) => Ok(None),
                Err(error) => Err(format!("配方设置失败：{error}")),
            }
        };
        let message = format!("已套用配方：{}", recipe.label());
        match outcome {
            Ok(Some(rendered)) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                self.autosave_draft();
                self.status_message = Some(message);
                cx.notify();
            }
            Ok(None) => {
                self.status_message = Some(message);
                cx.notify();
            }
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
    }

    /// 把五项人像参数恢复默认并刷新预览；无变化时也刷新界面。
    pub(crate) fn reset_portrait(&mut self, cx: &mut Context<Self>) {
        let outcome: std::result::Result<Option<ImageDocument>, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            let preset = Recipe::default();
            let current = session.params();
            let changed = current.beauty != preset.beauty
                || current.face_shape != preset.face_shape
                || current.body != preset.body
                || current.makeup != preset.makeup
                || current.background_blur != preset.background_blur;
            match session.apply_recipe(&preset) {
                Ok(()) if changed => Ok(Some(session.render())),
                Ok(()) => Ok(None),
                Err(error) => Err(format!("配方设置失败：{error}")),
            }
        };
        match outcome {
            Ok(Some(rendered)) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                self.autosave_draft();
                self.status_message = Some("已重置人像".to_string());
                cx.notify();
            }
            Ok(None) => {
                self.status_message = Some("已重置人像".to_string());
                cx.notify();
            }
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
    }

    /// 按当前渲染结果中面积最大的人脸推荐脸型参数，只覆盖 7 个推荐字段并刷新预览。
    pub(crate) fn apply_face_recommendation(&mut self, cx: &mut Context<Self>) {
        let rendered = {
            let guard = self.lock_session();
            let Some(session) = guard.as_ref() else {
                return;
            };
            session.render()
        };
        let faces = match crate::engine::face::detect_faces(&rendered.pixels) {
            Ok(faces) => faces,
            Err(error) => {
                self.status_message = Some(format!("智能推荐失败：{error}"));
                cx.notify();
                return;
            }
        };
        let Some(face) = faces
            .iter()
            .max_by(|a, b| (a.width * a.height).total_cmp(&(b.width * b.height)))
        else {
            self.status_message = Some("人脸比例无效，无法给出推荐".to_string());
            cx.notify();
            return;
        };
        let recommended = recommend_face_shape(face);
        if recommended.is_identity() {
            self.status_message = Some("人脸比例无效，无法给出推荐".to_string());
            cx.notify();
            return;
        }
        let outcome: std::result::Result<Option<ImageDocument>, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            let params = session.params();
            let merged = merge_recommendation(params.face_shape, &recommended);
            let changed = merged != params.face_shape;
            if changed {
                match session.set_face_shape(merged) {
                    Ok(()) => Ok(Some(session.render())),
                    Err(error) => Err(format!("智能推荐失败：{error}")),
                }
            } else {
                Ok(None)
            }
        };
        match outcome {
            Ok(Some(rendered)) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                self.autosave_draft();
                self.status_message = Some("已应用智能推荐".to_string());
                cx.notify();
            }
            Ok(None) => {
                self.status_message = Some("已应用智能推荐".to_string());
                cx.notify();
            }
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
    }

    /// 套用自定义配方并刷新预览；参数确有变化才重渲染，成功始终提示配方名称。
    pub(crate) fn apply_custom_recipe(&mut self, id: String, cx: &mut Context<Self>) {
        let Some((name, preset)) = self
            .custom_recipes
            .get(&id)
            .map(|entry| (entry.name.clone(), entry.recipe))
        else {
            self.status_message = Some("配方不存在".to_string());
            cx.notify();
            return;
        };
        let outcome: std::result::Result<Option<ImageDocument>, String> = {
            let mut guard = self.lock_session();
            let Some(session) = guard.as_mut() else {
                return;
            };
            let current = session.params();
            let changed = current.beauty != preset.beauty
                || current.face_shape != preset.face_shape
                || current.body != preset.body
                || current.makeup != preset.makeup
                || current.background_blur != preset.background_blur;
            match session.apply_recipe(&preset) {
                Ok(()) if changed => Ok(Some(session.render())),
                Ok(()) => Ok(None),
                Err(error) => Err(format!("配方设置失败：{error}")),
            }
        };
        let message = format!("已套用配方：{name}");
        match outcome {
            Ok(Some(rendered)) => {
                *self
                    .image
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rendered);
                self.document_revision = self.document_revision.wrapping_add(1);
                self.autosave_draft();
                self.status_message = Some(message);
                cx.notify();
            }
            Ok(None) => {
                self.status_message = Some(message);
                cx.notify();
            }
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
    }

    /// 把当前五项人像参数保存为自定义配方并写入 `recipes.json`。
    pub(crate) fn save_custom_recipe(&mut self, cx: &mut Context<Self>) {
        let params = {
            let guard = self.lock_session();
            guard.as_ref().map(|session| session.params())
        };
        let Some(params) = params else {
            self.status_message = Some("尚未打开图片".to_string());
            cx.notify();
            return;
        };
        let recipe = Recipe {
            beauty: params.beauty,
            face_shape: params.face_shape,
            body: params.body,
            makeup: params.makeup,
            background_blur: params.background_blur,
        };
        if recipe.is_identity() {
            self.status_message = Some("当前人像参数为空，无法保存配方".to_string());
            cx.notify();
            return;
        }
        let text = self.recipe_name_input.read(cx).value().to_string();
        let number = self.custom_recipes.next_number();
        let name = recipe_store::normalize_recipe_name(&text, number);
        let id = self.custom_recipes.next_id();
        let updated_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or(0);
        self.custom_recipes.upsert(CustomRecipe {
            id,
            name: name.clone(),
            recipe,
            updated_at,
        });
        if let Some(path) = recipe_store::recipes_path() {
            if let Err(error) = recipe_store::save_to(&path, &self.custom_recipes) {
                self.status_message = Some(format!("保存配方失败：{error}"));
                cx.notify();
                return;
            }
        }
        self.recipe_name_input
            .update(cx, |input, cx| input.set_value("", cx));
        self.status_message = Some(format!("已保存自定义配方：{name}"));
        cx.notify();
    }

    /// 删除自定义配方并持久化 `recipes.json`。
    pub(crate) fn delete_custom_recipe(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(name) = self
            .custom_recipes
            .get(&id)
            .map(|entry| entry.name.clone())
        else {
            return;
        };
        self.custom_recipes.remove(&id);
        if let Some(path) = recipe_store::recipes_path() {
            if let Err(error) = recipe_store::save_to(&path, &self.custom_recipes) {
                self.status_message = Some(format!("保存配方失败：{error}"));
                cx.notify();
                return;
            }
        }
        self.status_message = Some(format!("已删除自定义配方：{name}"));
        cx.notify();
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
                self.autosave_draft();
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
                self.autosave_draft();
                cx.notify();
            }
            Ok(None) => cx.notify(),
            Err(message) => {
                self.status_message = Some(message);
                cx.notify();
            }
        }
    }

    fn on_canvas_scroll(
        &mut self,
        event: &ScrollEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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
            self.region_selection =
                crop_tool::selection_from_drag(anchor, cursor, image_size, None);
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
        if self.value_edit_field.is_some() {
            self.cancel_value_edit(cx);
            cx.stop_propagation();
            return;
        }
        if self.settings_open {
            self.settings_open = false;
            cx.stop_propagation();
            cx.notify();
        } else if self.batch_open {
            cx.stop_propagation();
            self.close_batch(cx);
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
        let compare = self.compare_original;
        // 加锁顺序固定为 image → session：此处 document_guard 已持有，params 计算完再取会话守卫，
        // 并整段渲染期间持有，之后不再加锁。
        let session_guard = self
            .session
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let display = match (compare, session_guard.as_ref()) {
            (true, Some(session)) => Some(session.original()),
            _ => document,
        };
        let fingerprint = document.map(|document| {
            (
                document.name.clone(),
                document.width(),
                document.height(),
                params,
                revision,
                compare,
            )
        });
        let needs_texture = match (&fingerprint, &self.preview_texture) {
            (Some((name, width, height, params, revision, compare)), Some(cached)) => {
                cached.name != *name
                    || cached.width != *width
                    || cached.height != *height
                    || cached.params != *params
                    || cached.revision != *revision
                    || cached.compare != *compare
            }
            (Some(_), None) => true,
            (None, Some(_)) => true,
            (None, None) => false,
        };
        if needs_texture {
            let new_texture = document.map(|document| {
                let source = display.unwrap_or(document);
                PreviewTexture {
                    name: document.name.clone(),
                    width: document.width(),
                    height: document.height(),
                    params,
                    revision,
                    compare,
                    image: preview::build_texture(source),
                }
            });
            let old = std::mem::replace(&mut self.preview_texture, new_texture);
            if let Some(old) = old {
                cx.drop_image(old.image, Some(window));
            }
        }

        let zoom = display
            .map(|display| self.preview.effective_zoom(display.dimensions()))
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
                let view_size = display
                    .map(ImageDocument::dimensions)
                    .unwrap_or_else(|| document.dimensions());
                canvas = canvas.child(preview::image_view(
                    &self.preview,
                    cached.image.clone(),
                    view_size,
                ));
                if compare {
                    canvas = canvas.child(
                        div()
                            .id(preview::COMPARE_BADGE_ID)
                            .absolute()
                            .top(px(12.0))
                            .left(px(12.0))
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .bg(palette.panel)
                            .border_1()
                            .border_color(palette.border)
                            .text_xs()
                            .text_color(palette.text)
                            .child(preview::COMPARE_BADGE_TEXT),
                    );
                } else if self.crop_mode || self.erase_mode || self.region_mode {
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

        let chat_panel: Option<AnyElement> = if self.chat_collapsed {
            None
        } else {
            Some(
                chat::render(
                    &self.chat,
                    &self.chat_input,
                    &self.model_settings,
                    self.model_menu_open,
                    &self.chat_scroll,
                    &self.chat_steps_open,
                    palette,
                    cx,
                )
                .into_any_element(),
            )
        };
        let status = status_bar::render(
            display,
            zoom,
            self.status_message.as_deref(),
            self.compare_original,
            palette,
            cx,
        );

        let active_category = if self.crop_mode {
            SidebarCategory::Crop
        } else if self.erase_mode {
            SidebarCategory::Repair
        } else if self.region_mode {
            SidebarCategory::Region
        } else {
            self.sidebar_category
        };

        let row_context = RowContext::new(
            &self.slider_slots,
            self.value_edit_field,
            Some(&self.value_edit_input),
        );

        let panel_content: Option<AnyElement> = if document.is_some() && !self.sidebar_collapsed {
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
                        &row_context,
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
                    params,
                    self.region_index,
                    &self.custom_recipes,
                    &self.recipe_name_input,
                    &row_context,
                    palette,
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
            .on_action(cx.listener(Self::on_zoom_in))
            .on_action(cx.listener(Self::on_zoom_out))
            .on_action(cx.listener(Self::on_zoom_fit))
            .on_action(cx.listener(Self::on_zoom_actual))
            .on_drop::<ExternalPaths>(cx.listener(Self::on_external_paths_drop))
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_move(cx.listener(Self::on_root_mouse_move))
            .on_mouse_move(cx.listener(Self::on_field_mouse_move))
            .on_mouse_move(cx.listener(Self::on_angle_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_titlebar_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_field_mouse_up))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_angle_mouse_up))
            .child(title_bar::render(
                &title,
                palette,
                is_maximized,
                document.is_some(),
                can_undo,
                can_redo,
                self.sidebar_collapsed,
                self.chat_collapsed,
                cx,
            ));
        let mut body = div()
            .flex()
            .flex_row()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .overflow_hidden();
        let mut panel_content = panel_content;
        let mut chat_panel = chat_panel;
        let mut preview_column = Some(preview_column);
        for column in crate::ui::layout::body_columns(self.sidebar_collapsed, self.chat_collapsed) {
            match column {
                "sidebar" => {
                    if let Some(panel) = panel_content.take() {
                        body = body
                            .child(sidebar::render_rail(active_category, palette, cx))
                            .child(panel);
                    }
                }
                "preview" => {
                    if let Some(column) = preview_column.take() {
                        body = body.child(column);
                    }
                }
                "chat" => {
                    if let Some(panel) = chat_panel.take() {
                        body = body.child(panel);
                    }
                }
                _ => {}
            }
        }
        let mut root = root.child(body).child(status);

        if self.settings_open {
            root = root.child(settings_ui::render(
                self.settings.theme,
                self.settings_category,
                &self.ai_profile_name_input,
                &self.ai_base_url_input,
                &self.ai_model_input,
                &self.ai_api_key_input,
                &self.ai_memory_input,
                &self.ai_max_requests_input,
                self.ai_vision_enabled,
                &self.model_settings,
                &self.ai_models,
                self.ai_models_error.as_deref(),
                self.ai_models_loading,
                self.ai_save_status.as_ref(),
                palette,
                cx,
            ));
        }
        if self.drafts_open {
            root = root.child(drafts_ui::render(&self.draft_store, palette, cx));
        }
        if self.batch_open {
            root = root.child(batch_ui::render(
                self.batch_input_dir.as_deref(),
                self.batch_output_dir.as_deref(),
                self.batch_source,
                &self.batch_suffix_input,
                self.batch_running,
                self.batch_progress,
                self.batch_report.as_ref(),
                palette,
                cx,
            ));
        }
        root
    }
}
