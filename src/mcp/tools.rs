//! MCP tool parameter definitions, the single tool registry shared by the MCP
//! server and the in-app LLM integration, and their mapping onto engine operations.

use std::sync::OnceLock;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::engine::{Crop, Exposure, Rotation, WhiteBalance};

/// 工具 `open_image` 的名称。
pub const TOOL_OPEN_IMAGE: &str = "open_image";
/// 工具 `save_image` 的名称。
pub const TOOL_SAVE_IMAGE: &str = "save_image";
/// 工具 `get_image_state` 的名称。
pub const TOOL_GET_IMAGE_STATE: &str = "get_image_state";
/// 工具 `adjust_exposure` 的名称。
pub const TOOL_ADJUST_EXPOSURE: &str = "adjust_exposure";
/// 工具 `rotate` 的名称。
pub const TOOL_ROTATE: &str = "rotate";
/// 工具 `crop` 的名称。
pub const TOOL_CROP: &str = "crop";
/// 工具 `adjust_white_balance` 的名称。
pub const TOOL_ADJUST_WHITE_BALANCE: &str = "adjust_white_balance";
/// 工具 `apply_filter` 的名称。
pub const TOOL_APPLY_FILTER: &str = "apply_filter";
/// 工具 `adjust_levels` 的名称。
pub const TOOL_ADJUST_LEVELS: &str = "adjust_levels";
/// 工具 `adjust_detail` 的名称。
pub const TOOL_ADJUST_DETAIL: &str = "adjust_detail";
/// 工具 `adjust_curve` 的名称。
pub const TOOL_ADJUST_CURVE: &str = "adjust_curve";
/// 工具 `adjust_cutout` 的名称。
pub const TOOL_ADJUST_CUTOUT: &str = "adjust_cutout";
/// 工具 `get_image_preview` 的名称。
pub const TOOL_GET_IMAGE_PREVIEW: &str = "get_image_preview";
/// 工具 `erase_region` 的名称。
pub const TOOL_ERASE_REGION: &str = "erase_region";
/// 工具 `adjust_tone_mapping` 的名称。
pub const TOOL_ADJUST_TONE_MAPPING: &str = "adjust_tone_mapping";
/// 工具 `adjust_region` 的名称。
pub const TOOL_ADJUST_REGION: &str = "adjust_region";
/// 工具 `detect_faces` 的名称。
pub const TOOL_DETECT_FACES: &str = "detect_faces";
/// 工具 `adjust_beauty` 的名称。
pub const TOOL_ADJUST_BEAUTY: &str = "adjust_beauty";
/// 工具 `adjust_face_shape` 的名称。
pub const TOOL_ADJUST_FACE_SHAPE: &str = "adjust_face_shape";
/// 工具 `adjust_body` 的名称。
pub const TOOL_ADJUST_BODY: &str = "adjust_body";
/// 工具 `adjust_makeup` 的名称。
pub const TOOL_ADJUST_MAKEUP: &str = "adjust_makeup";
/// 工具 `adjust_background_blur` 的名称。
pub const TOOL_ADJUST_BACKGROUND_BLUR: &str = "adjust_background_blur";
/// 工具 `apply_recipe` 的名称。
pub const TOOL_APPLY_RECIPE: &str = "apply_recipe";
/// 工具 `apply_mesh_warp` 的名称。
pub const TOOL_APPLY_MESH_WARP: &str = "apply_mesh_warp";

/// 固定的 24 个工具名称（顺序与需求文档工具表一致）。
pub const TOOL_NAMES: [&str; 24] = [
    TOOL_OPEN_IMAGE,
    TOOL_SAVE_IMAGE,
    TOOL_GET_IMAGE_STATE,
    TOOL_ADJUST_EXPOSURE,
    TOOL_ROTATE,
    TOOL_CROP,
    TOOL_ADJUST_WHITE_BALANCE,
    TOOL_APPLY_FILTER,
    TOOL_ADJUST_LEVELS,
    TOOL_ADJUST_DETAIL,
    TOOL_ADJUST_CURVE,
    TOOL_ADJUST_CUTOUT,
    TOOL_GET_IMAGE_PREVIEW,
    TOOL_ERASE_REGION,
    TOOL_ADJUST_TONE_MAPPING,
    TOOL_ADJUST_REGION,
    TOOL_DETECT_FACES,
    TOOL_ADJUST_BEAUTY,
    TOOL_ADJUST_FACE_SHAPE,
    TOOL_ADJUST_BODY,
    TOOL_ADJUST_MAKEUP,
    TOOL_ADJUST_BACKGROUND_BLUR,
    TOOL_APPLY_RECIPE,
    TOOL_APPLY_MESH_WARP,
];

/// Parameters for the `adjust_exposure` tool.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ExposureParams {
    /// Exposure compensation in stops (EV). Positive values brighten, negative values darken.
    pub ev: f32,
}

impl ExposureParams {
    pub fn into_operation(self) -> Exposure {
        Exposure::new(self.ev)
    }
}

/// Parameters for the `crop` tool.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CropParams {
    /// Left edge of the crop rectangle, in pixels.
    pub x: u32,
    /// Top edge of the crop rectangle, in pixels.
    pub y: u32,
    /// Width of the crop rectangle, in pixels.
    pub width: u32,
    /// Height of the crop rectangle, in pixels.
    pub height: u32,
}

impl CropParams {
    pub fn into_operation(self) -> Crop {
        Crop::new(self.x, self.y, self.width, self.height)
    }
}

/// Parameters for the `rotate` tool.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RotateParams {
    /// Clockwise rotation angle in degrees.
    pub degrees: f32,
}

impl RotateParams {
    pub fn into_operation(self) -> Rotation {
        Rotation::new(self.degrees)
    }
}

/// Parameters for the `adjust_white_balance` tool.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct WhiteBalanceParams {
    /// Colour temperature in kelvin (6500 is neutral; higher is warmer, lower is cooler).
    pub temperature_k: f32,
    /// Green/magenta tint, 0.0 is neutral.
    #[serde(default)]
    pub tint: f32,
}

impl WhiteBalanceParams {
    pub fn into_operation(self) -> WhiteBalance {
        WhiteBalance::new(self.temperature_k, self.tint)
    }
}

/// Parameters for the `apply_filter` tool.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ApplyFilterParams {
    /// 滤镜预设 id：none、black_white、sepia、warm、cool 或 vivid。
    pub preset: String,
}

/// Parameters for the `adjust_levels` tool.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct AdjustLevelsParams {
    /// 黑场，范围 0 到 254。
    pub black_point: f32,
    /// 白场，范围 1 到 255。
    pub white_point: f32,
    /// 伽马，范围 0.1 到 10。
    pub gamma: f32,
}

/// Parameters for the `adjust_detail` tool.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct AdjustDetailParams {
    /// 锐化强度，范围 0 到 3。
    pub sharpen_amount: f32,
    /// 降噪强度，范围 0 到 1。
    pub denoise_strength: f32,
}

/// Parameters for the `adjust_curve` tool.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct AdjustCurveParams {
    /// 暗部点输出值，范围 0 到 255。
    pub shadows: f32,
    /// 中间调点输出值，范围 0 到 255。
    pub midtones: f32,
    /// 高光点输出值，范围 0 到 255。
    pub highlights: f32,
}

/// Parameters for the `adjust_cutout` tool.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct AdjustCutoutParams {
    /// 是否启用抠图（背景移除）。
    pub enabled: bool,
    /// 颜色相似容差，范围 0 到 100。
    pub tolerance: f32,
    /// 边缘羽化半径，范围 0 到 10。
    pub feather: f32,
}

/// Parameters for the `erase_region` tool.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct EraseRegionParams {
    /// 擦除区域左上角 x 坐标（像素）。
    pub x: u32,
    /// 擦除区域左上角 y 坐标（像素）。
    pub y: u32,
    /// 擦除区域宽度（像素）。
    pub width: u32,
    /// 擦除区域高度（像素）。
    pub height: u32,
}

/// Parameters for the `adjust_tone_mapping` tool.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct AdjustToneMappingParams {
    /// 阴影权重，范围 -1 到 1，0 为不变，正值提亮暗部、负值压暗暗部。
    pub shadows: f32,
    /// 高光权重，范围 -1 到 1，0 为不变，正值提亮亮部、负值压暗亮部。
    pub highlights: f32,
}

/// Parameters for the `adjust_beauty` tool.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct AdjustBeautyParams {
    /// 磨皮强度，范围 0 到 1。
    pub smooth: f32,
    /// 美白强度，范围 0 到 1。
    pub whiten: f32,
    /// 肤色（冷暖），范围 -1 到 1，0 为中性，正值偏暖、负值偏冷。
    pub tone: f32,
    /// 祛斑强度，范围 0 到 1。
    pub blemish: f32,
    /// 黑眼圈强度，范围 0 到 1。
    #[schemars(range(min = 0.0, max = 1.0))]
    pub dark_circles: f32,
    /// 法令纹强度，范围 0 到 1。
    #[schemars(range(min = 0.0, max = 1.0))]
    pub nasolabial: f32,
    /// 颈纹强度，范围 0 到 1。
    #[schemars(range(min = 0.0, max = 1.0))]
    pub neck_lines: f32,
    /// 肤色均匀强度，范围 0 到 1。
    #[schemars(range(min = 0.0, max = 1.0))]
    pub even_tone: f32,
    /// 油光控制强度，范围 0 到 1。
    #[schemars(range(min = 0.0, max = 1.0))]
    pub oil_control: f32,
}

/// Parameters for the `adjust_face_shape` tool.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct AdjustFaceShapeParams {
    /// 瘦脸强度，范围 0 到 1。
    #[schemars(range(min = 0.0, max = 1.0))]
    pub slim_face: f32,
    /// 大眼强度，范围 0 到 1。
    #[schemars(range(min = 0.0, max = 1.0))]
    pub big_eyes: f32,
    /// 瘦鼻强度，范围 0 到 1。
    #[schemars(range(min = 0.0, max = 1.0))]
    pub slim_nose: f32,
    /// 下巴，范围 -1 到 1，0 为不变，正值拉长、负值缩短。
    #[schemars(range(min = -1.0, max = 1.0))]
    pub chin: f32,
    /// 颧骨，范围 -1 到 1，0 为不变，正值内收、负值外扩。
    #[schemars(range(min = -1.0, max = 1.0))]
    pub cheekbones: f32,
    /// 人中，范围 -1 到 1，0 为不变，正值缩短、负值拉长。
    #[schemars(range(min = -1.0, max = 1.0))]
    pub philtrum: f32,
    /// 下颌线，范围 -1 到 1，0 为不变，正值收紧、负值外扩。
    #[schemars(range(min = -1.0, max = 1.0))]
    pub jawline: f32,
    /// 眉形，范围 -1 到 1，0 为不变，正值抬高、负值压低。
    #[schemars(range(min = -1.0, max = 1.0))]
    pub brows: f32,
    /// 眼距，范围 -1 到 1，0 为不变，正值拉大两眼距离、负值拉近。
    #[schemars(range(min = -1.0, max = 1.0))]
    pub eye_spacing: f32,
    /// 开眼角，范围 -1 到 1，0 为不变，正值向外扩、负值闭合。
    #[schemars(range(min = -1.0, max = 1.0))]
    pub inner_corner: f32,
    /// 眼尾，范围 -1 到 1，0 为不变，正值上扬、负值下垂。
    #[schemars(range(min = -1.0, max = 1.0))]
    pub outer_corner: f32,
    /// 眼睑下至，范围 -1 到 1，0 为不变，正值下移、负值上提。
    #[schemars(range(min = -1.0, max = 1.0))]
    pub lower_lid: f32,
    /// 卧蚕，范围 -1 到 1，0 为不变，正值加厚、负值减薄。
    #[schemars(range(min = -1.0, max = 1.0))]
    pub aegyo_sal: f32,
    /// 眼袋，范围 -1 到 1，0 为不变，正值收紧、负值加重。
    #[schemars(range(min = -1.0, max = 1.0))]
    pub eye_bags: f32,
    /// 鼻翼，范围 -1 到 1，0 为不变，正值加宽、负值收窄。
    #[schemars(range(min = -1.0, max = 1.0))]
    pub nose_width: f32,
    /// 鼻梁，范围 -1 到 1，0 为不变，正值拉长、负值缩短。
    #[schemars(range(min = -1.0, max = 1.0))]
    pub nose_length: f32,
    /// 嘴角，范围 -1 到 1，0 为不变，正值上扬、负值下垂。
    #[schemars(range(min = -1.0, max = 1.0))]
    pub mouth_corner: f32,
    /// 唇厚，范围 -1 到 1，0 为不变，正值加厚、负值减薄。
    #[schemars(range(min = -1.0, max = 1.0))]
    pub lips: f32,
    /// 额头高度，范围 -1 到 1，0 为不变，正值抬高前额、负值压低。
    #[schemars(range(min = -1.0, max = 1.0))]
    pub forehead_height: f32,
    /// 发际线，范围 -1 到 1，0 为不变，正值上移、负值下移。
    #[schemars(range(min = -1.0, max = 1.0))]
    pub hairline: f32,
    /// 太阳穴，范围 -1 到 1，0 为不变，正值内收、负值外扩。
    #[schemars(range(min = -1.0, max = 1.0))]
    pub temples: f32,
    /// 颅顶高度，范围 -1 到 1，0 为不变，正值抬高、负值压低。
    #[schemars(range(min = -1.0, max = 1.0))]
    pub crown: f32,
}

/// Parameters for the `adjust_body` tool.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct AdjustBodyParams {
    /// 瘦身强度，范围 0 到 1。
    #[schemars(range(min = 0.0, max = 1.0))]
    pub slim_body: f32,
    /// 瘦腰强度，范围 0 到 1。
    #[schemars(range(min = 0.0, max = 1.0))]
    pub slim_waist: f32,
    /// 瘦腿强度，范围 0 到 1。
    #[schemars(range(min = 0.0, max = 1.0))]
    pub slim_legs: f32,
    /// 长腿强度，范围 0 到 1。
    #[schemars(range(min = 0.0, max = 1.0))]
    pub long_legs: f32,
    /// 颈部强度，范围 -1 到 1（正值内收变细、负值变粗）。
    #[schemars(range(min = -1.0, max = 1.0))]
    pub neck: f32,
    /// 肩宽强度，范围 -1 到 1（正值外扩加宽、负值收窄）。
    #[schemars(range(min = -1.0, max = 1.0))]
    pub shoulders: f32,
    /// 斜方肌强度，范围 -1 到 1（正值下压成直角肩、负值上提）。
    #[schemars(range(min = -1.0, max = 1.0))]
    pub trapezius: f32,
    /// 手臂强度，范围 -1 到 1（正值内收变细、负值变粗）。
    #[schemars(range(min = -1.0, max = 1.0))]
    pub arms: f32,
}

/// Parameters for the `adjust_makeup` tool.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct AdjustMakeupParams {
    /// 口红强度，范围 0 到 1。
    pub lipstick: f32,
    /// 腮红强度，范围 0 到 1。
    pub blush: f32,
    /// 眼影强度，范围 0 到 1。
    pub eyeshadow: f32,
    /// 修容强度，范围 0 到 1。
    pub contour: f32,
    /// 高光强度，范围 0 到 1。
    pub highlight: f32,
    /// 双眼皮强度，范围 0 到 1。
    #[schemars(range(min = 0.0, max = 1.0))]
    pub double_eyelid: f32,
    /// 眉毛强度，范围 0 到 1。
    #[schemars(range(min = 0.0, max = 1.0))]
    pub brows: f32,
    /// 鼻影强度，范围 0 到 1。
    #[schemars(range(min = 0.0, max = 1.0))]
    pub nose_shadow: f32,
    /// 发际线阴影强度，范围 0 到 1。
    #[schemars(range(min = 0.0, max = 1.0))]
    pub hairline_shadow: f32,
    /// 美瞳强度，范围 0 到 1。
    #[schemars(range(min = 0.0, max = 1.0))]
    pub contacts: f32,
}

/// Parameters for the `adjust_background_blur` tool.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct AdjustBackgroundBlurParams {
    /// 虚化强度，范围 0 到 1。
    pub strength: f32,
}

/// Parameters for the `apply_recipe` tool.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct ApplyRecipeParams {
    /// 配方标识：natural（自然）、refined（精致）、sweet（甜美）、contour（立体）、studio（影棚）、fresh（清新）、retro（复古）、cool（冷艳）。
    pub recipe: String,
}

/// Parameters for the `apply_mesh_warp` tool.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ApplyMeshWarpParams {
    /// 参考变形强度，范围 0 到 1，0 不变形。
    #[schemars(range(min = 0.0, max = 1.0))]
    pub strength: f32,
    /// 参考照片路径；提供时读取该照片并检测最大人脸关键点更新参考，缺省时沿用已载入参考。
    #[serde(default)]
    pub reference_path: Option<String>,
}

fn default_region_enabled() -> bool {
    true
}

fn default_region_temperature() -> f32 {
    6500.0
}

/// Parameters for the `adjust_region` tool.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct AdjustRegionParams {
    /// 区域图层索引，0 到 3，默认 0。
    #[serde(default)]
    pub index: u32,
    /// 是否启用该区域层，默认 true。
    #[serde(default = "default_region_enabled")]
    pub enabled: bool,
    /// 蒙版形状 id：rect（矩形，默认）或 ellipse（椭圆）。
    #[serde(default)]
    pub shape: Option<String>,
    /// 区域左上角 x 坐标（像素）。
    pub x: u32,
    /// 区域左上角 y 坐标（像素）。
    pub y: u32,
    /// 区域宽度（像素）。
    pub width: u32,
    /// 区域高度（像素）。
    pub height: u32,
    /// 羽化半径，范围 0 到 50，默认 0。
    #[serde(default)]
    pub feather: f32,
    /// 局部曝光补偿（EV），范围 -5 到 5，默认 0。
    #[serde(default)]
    pub exposure_ev: f32,
    /// 局部色温（K），范围 2000 到 50000，6500 为中性，默认 6500。
    #[serde(default = "default_region_temperature")]
    pub temperature_k: f32,
    /// 局部色调，范围 -1 到 1，0 为中性，默认 0。
    #[serde(default)]
    pub tint: f32,
    /// 是否反选蒙版，默认 false。
    #[serde(default)]
    pub invert: bool,
}

/// Parameters for the `open_image` tool.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct OpenImageParams {
    /// 要打开的图片文件路径。
    pub path: String,
}

/// Parameters for the `save_image` tool.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SaveImageParams {
    /// 输出图片的文件路径（按扩展名编码）。
    pub path: String,
}

/// 单个工具的完整定义（名称、描述、参数 JSON Schema），MCP 与 LLM 共用同一份。
#[derive(Debug, Clone, PartialEq)]
pub struct ToolDefinition {
    pub name: &'static str,
    pub description: &'static str,
    pub parameters: Value,
}

fn schema_for<T: JsonSchema>() -> Value {
    let generator = schemars::generate::SchemaSettings::draft2020_12().into_generator();
    let schema = generator.into_root_schema_for::<T>();
    let mut value = serde_json::to_value(schema).expect("schemars 生成的 schema 应可序列化");
    if let Some(object) = value.as_object_mut() {
        object.remove("title");
        object.remove("description");
    }
    value
}

fn empty_object_schema() -> Value {
    json!({
        "type": "object",
        "properties": {},
    })
}

/// 工具注册表：24 个工具的唯一来源（MCP 路由与 LLM `tools` 都从这里构建）。
pub fn tool_definitions() -> &'static [ToolDefinition] {
    static DEFINITIONS: OnceLock<Vec<ToolDefinition>> = OnceLock::new();
    DEFINITIONS.get_or_init(|| {
        vec![
            ToolDefinition {
                name: TOOL_OPEN_IMAGE,
                description: "打开指定路径的图片文件，并把编辑参数重置为默认值。",
                parameters: schema_for::<OpenImageParams>(),
            },
            ToolDefinition {
                name: TOOL_SAVE_IMAGE,
                description: "把当前渲染结果按目标路径的扩展名编码保存到文件。",
                parameters: schema_for::<SaveImageParams>(),
            },
            ToolDefinition {
                name: TOOL_GET_IMAGE_STATE,
                description: "查询当前是否有打开的图片，返回渲染结果尺寸、格式与全部编辑参数。",
                parameters: empty_object_schema(),
            },
            ToolDefinition {
                name: TOOL_ADJUST_EXPOSURE,
                description: "把曝光设为给定的绝对 EV 值（范围 -5 到 5，正值变亮、负值变暗）。",
                parameters: schema_for::<ExposureParams>(),
            },
            ToolDefinition {
                name: TOOL_ROTATE,
                description: "把顺时针旋转角度设为给定值（绝对参数，度，规范化到 [0, 360)）。",
                parameters: schema_for::<RotateParams>(),
            },
            ToolDefinition {
                name: TOOL_CROP,
                description: "按当前显示图像的像素坐标裁剪到矩形 (x, y, width, height)，与已有裁剪叠加。",
                parameters: schema_for::<CropParams>(),
            },
            ToolDefinition {
                name: TOOL_ADJUST_WHITE_BALANCE,
                description: "把白平衡设为给定色温（2000–50000 K，6500 中性）与色调（-1 到 1，0 中性，缺省 0）。",
                parameters: schema_for::<WhiteBalanceParams>(),
            },
            ToolDefinition {
                name: TOOL_APPLY_FILTER,
                description: "把滤镜设为给定预设，可用预设 id：none（原图）、black_white（黑白）、sepia（怀旧）、warm（暖调）、cool（冷调）、vivid（鲜艳）。",
                parameters: schema_for::<ApplyFilterParams>(),
            },
            ToolDefinition {
                name: TOOL_ADJUST_LEVELS,
                description: "同时设置色阶的黑场（0–254）、白场（1–255）与伽马（0.1–10），三个参数均为必填的绝对参数。",
                parameters: schema_for::<AdjustLevelsParams>(),
            },
            ToolDefinition {
                name: TOOL_ADJUST_DETAIL,
                description: "同时设置细节的锐化强度（0–3）与降噪强度（0–1），两个参数均为必填的绝对参数。",
                parameters: schema_for::<AdjustDetailParams>(),
            },
            ToolDefinition {
                name: TOOL_ADJUST_CURVE,
                description: "同时设置曲线三个锚点的输出值（0-255）：暗部（输入 64）、中间调（输入 128）与高光（输入 192），三个参数均为必填的绝对参数。",
                parameters: schema_for::<AdjustCurveParams>(),
            },
            ToolDefinition {
                name: TOOL_ADJUST_CUTOUT,
                description: "设置智能抠图（背景移除）：enabled 是否启用、容差 0–100、羽化 0–10，三个参数均为必填的绝对参数。",
                parameters: schema_for::<AdjustCutoutParams>(),
            },
            ToolDefinition {
                name: TOOL_GET_IMAGE_PREVIEW,
                description: "查看当前打开图片渲染结果的缩略预览图，返回 JPEG 的 base64 数据与尺寸（最长边不超过 768）。",
                parameters: empty_object_schema(),
            },
            ToolDefinition {
                name: TOOL_ERASE_REGION,
                description: "擦除并修复指定矩形区域，用周围像素扩散填充，坐标相对当前渲染结果；会替换上一次的擦除区域。",
                parameters: schema_for::<EraseRegionParams>(),
            },
            ToolDefinition {
                name: TOOL_ADJUST_TONE_MAPPING,
                description: "同时设置影调映射的阴影与高光（范围 -1–1，0 为不变），两个参数均为必填的绝对参数；阴影正值提亮暗部、高光负值压暗亮部。",
                parameters: schema_for::<AdjustToneMappingParams>(),
            },
            ToolDefinition {
                name: TOOL_ADJUST_REGION,
                description: "设置区域图层（index 0–3）的蒙版与局部调整：x、y、width、height 为必填的像素区域，shape 可选 rect（默认）或 ellipse，支持羽化 0–50（feather）、局部曝光 -5–5（exposure_ev）、色温 2000–50000（temperature_k，6500 中性）、色调 -1–1（tint）与反选（invert）。",
                parameters: schema_for::<AdjustRegionParams>(),
            },
            ToolDefinition {
                name: TOOL_DETECT_FACES,
                description: "检测当前渲染结果中的人脸，返回人脸框、置信度、5 个关键点（右眼、左眼、鼻尖、右嘴角、左嘴角）与按人脸比例计算的推荐脸型参数（recommendation，七项 -1–1 建议值，其余脸型字段为 0）；坐标相对当前渲染结果像素。",
                parameters: empty_object_schema(),
            },
            ToolDefinition {
                name: TOOL_ADJUST_BEAUTY,
                description: "设置肤质美颜（仅作用于皮肤像素）：磨皮（0–1）、美白（0–1）、祛斑（0–1）、肤色（-1–1，0 中性）、黑眼圈（0–1）、法令纹（0–1）、颈纹（0–1）、肤色均匀（0–1）与油光控制（0–1），九个参数均为必填的绝对参数。",
                parameters: schema_for::<AdjustBeautyParams>(),
            },
            ToolDefinition {
                name: TOOL_ADJUST_FACE_SHAPE,
                description: "设置脸型五官液化变形：瘦脸（0–1）、大眼（0–1）、瘦鼻（0–1）与下巴（-1–1，0 不变，正值拉长、负值缩短），面部轮廓：颧骨（-1–1，正值内收）、人中（-1–1，正值缩短）、下颌线（-1–1，正值收紧）、眉形（-1–1，正值抬高），以及眼部精修：眼距（-1–1，正值拉大、负值拉近）、开眼角（-1–1，正值向外扩、负值闭合）、眼尾（-1–1，正值上扬、负值下垂）、眼睑下至（-1–1，正值下移、负值上提）、卧蚕（-1–1，正值加厚、负值减薄）、眼袋（-1–1，正值收紧、负值加重），鼻唇精修：鼻翼（-1–1，正值加宽、负值收窄）、鼻梁（-1–1，正值拉长、负值缩短）、嘴角（-1–1，正值上扬、负值下垂）、唇厚（-1–1，正值加厚、负值减薄），发际线与额头：额头高度（-1–1，正值抬高前额、负值压低）、发际线（-1–1，正值上移、负值下移）、太阳穴（-1–1，正值内收、负值外扩）、颅顶高度（-1–1，正值抬高、负值压低），二十二个参数均为必填的绝对参数；基于人脸关键点变形。",
                parameters: schema_for::<AdjustFaceShapeParams>(),
            },
            ToolDefinition {
                name: TOOL_ADJUST_BODY,
                description: "设置美体塑形：瘦身（0–1）、瘦腰（0–1）、瘦腿（0–1）与长腿（0–1）；颈肩体态：颈部（-1–1，正值内收变细、负值变粗）、肩宽（-1–1，正值外扩加宽、负值收窄）、斜方肌（-1–1，正值下压成直角肩、负值上提）、手臂（-1–1，正值内收变细、负值变粗），八个参数均为必填的绝对参数；基于人像分割蒙版定位身体轮廓，实现躯干/腰/腿收窄与纵向拉长，并基于人脸框定位颈肩（未检测到人脸时颈肩四项不生效）。",
                parameters: schema_for::<AdjustBodyParams>(),
            },
            ToolDefinition {
                name: TOOL_ADJUST_MAKEUP,
                description: "设置妆容与立体：口红（0–1）、腮红（0–1）、眼影（0–1）、修容（0–1）、高光（0–1）、双眼皮（0–1）、眉毛（0–1）、鼻影（0–1）、发际线阴影（0–1）与美瞳（0–1），十个参数均为必填的绝对参数；既有五项与双眼皮/眉毛/鼻影/发际线阴影基于人脸 5 个关键点作用于皮肤与眉毛像素，美瞳给暗色虹膜混入蓝灰色。",
                parameters: schema_for::<AdjustMakeupParams>(),
            },
            ToolDefinition {
                name: TOOL_ADJUST_BACKGROUND_BLUR,
                description: "设置背景虚化：虚化强度（0–1，必填的绝对参数），基于人像分割软蒙版只模糊背景、保持人像清晰。",
                parameters: schema_for::<AdjustBackgroundBlurParams>(),
            },
            ToolDefinition {
                name: TOOL_APPLY_RECIPE,
                description: "一键套用内置美颜配方：一次性设置美颜、脸型、美体、妆容与背景虚化五项人像参数并记一条历史；配方标识可选 natural（自然）、refined（精致）、sweet（甜美）、contour（立体）、studio（影棚）、fresh（清新）、retro（复古）、cool（冷艳）。",
                parameters: schema_for::<ApplyRecipeParams>(),
            },
            ToolDefinition {
                name: TOOL_APPLY_MESH_WARP,
                description: "按参考照片的人脸关键点网格变形当前图片：strength 为参考变形强度（0–1）；reference_path 可选，提供时读取该照片的最大人脸关键点作为参考（468 点归一化坐标），缺省时沿用已载入参考；需要当前图片检测到人脸，否则不变换；可重复调用调整强度。",
                parameters: schema_for::<ApplyMeshWarpParams>(),
            },
        ]
    })
}

/// 按名称查找工具定义。
pub fn find_tool(name: &str) -> Option<&'static ToolDefinition> {
    tool_definitions().iter().find(|tool| tool.name == name)
}

/// 工具名是否属于注册表。
pub fn is_known_tool(name: &str) -> bool {
    find_tool(name).is_some()
}

/// 构建 LLM Chat Completions 请求所需的 `tools` 数组。
pub fn llm_tools() -> Vec<Value> {
    tool_definitions()
        .iter()
        .map(|tool| {
            json!({
                "type": "function",
                "function": {
                    "name": tool.name,
                    "description": tool.description,
                    "parameters": tool.parameters,
                }
            })
        })
        .collect()
}
