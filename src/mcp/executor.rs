//! 工具执行器：以「工具名 + 参数 JSON」驱动非破坏性编辑会话，返回结构化结果 JSON。
//!
//! 该模块与 rmcp 适配层分离，MCP 服务、单元测试与对话控制器共用同一执行语义。

use std::path::Path;
use std::sync::{Arc, Mutex};

use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::engine::crop::rotated_dimensions;
use crate::engine::mesh::{extract_reference_from_file, validate_mesh_warp};
use crate::engine::recommend::recommend_face_shape;
use crate::engine::{
    BackgroundBlur, BodyShape, Crop, Curve, Cutout, Detail, EditParams, EditSession, EraseRegion,
    Face, FaceShape, FilterPreset, ImageDocument, Levels, Makeup, MeshWarp, RecipeId, RegionLayer,
    RegionShape, SkinBeauty, ToneMapping,
};
use crate::llm::vision::{PREVIEW_MEDIA_TYPE, preview_base64};
use crate::mcp::tools::{
    AdjustBackgroundBlurParams, AdjustBeautyParams, AdjustBodyParams, AdjustCurveParams,
    AdjustCutoutParams, AdjustDetailParams, AdjustFaceShapeParams, AdjustLevelsParams,
    AdjustMakeupParams, AdjustRegionParams, AdjustToneMappingParams, ApplyFilterParams,
    ApplyMeshWarpParams, ApplyRecipeParams, CropParams, EraseRegionParams, ExposureParams,
    OpenImageParams, RotateParams, SaveImageParams, TOOL_ADJUST_BACKGROUND_BLUR,
    TOOL_ADJUST_BEAUTY, TOOL_ADJUST_BODY, TOOL_ADJUST_CURVE, TOOL_ADJUST_CUTOUT,
    TOOL_ADJUST_DETAIL, TOOL_ADJUST_EXPOSURE, TOOL_ADJUST_FACE_SHAPE, TOOL_ADJUST_LEVELS,
    TOOL_ADJUST_MAKEUP, TOOL_ADJUST_REGION, TOOL_ADJUST_TONE_MAPPING, TOOL_ADJUST_WHITE_BALANCE,
    TOOL_APPLY_FILTER, TOOL_APPLY_MESH_WARP, TOOL_APPLY_RECIPE, TOOL_CROP, TOOL_DETECT_FACES,
    TOOL_ERASE_REGION, TOOL_GET_IMAGE_PREVIEW, TOOL_GET_IMAGE_STATE, TOOL_OPEN_IMAGE, TOOL_ROTATE,
    TOOL_SAVE_IMAGE, WhiteBalanceParams,
};

/// MCP 服务与对话控制器共享的非破坏性编辑会话句柄。
pub type SharedSession = Arc<Mutex<Option<EditSession>>>;

const NO_IMAGE_ERROR: &str = "尚未打开图片，请先调用 open_image";

fn error_result(message: impl Into<String>) -> Value {
    json!({ "ok": false, "error": message.into() })
}

fn params_json(params: EditParams) -> Value {
    let crop = match params.crop {
        Some(crop) => json!({
            "x": crop.x,
            "y": crop.y,
            "width": crop.width,
            "height": crop.height,
        }),
        None => Value::Null,
    };
    let erase = match params.erase {
        Some(region) => json!({
            "x": region.x,
            "y": region.y,
            "width": region.width,
            "height": region.height,
        }),
        None => Value::Null,
    };
    let regions: Vec<Value> = params
        .regions
        .iter()
        .map(|layer| {
            json!({
                "enabled": layer.enabled,
                "shape": layer.shape.id(),
                "x": layer.x,
                "y": layer.y,
                "width": layer.width,
                "height": layer.height,
                "feather": layer.feather,
                "exposure_ev": layer.exposure_ev,
                "temperature_k": layer.temperature_k,
                "tint": layer.tint,
                "invert": layer.invert,
            })
        })
        .collect();
    json!({
        "exposure_ev": params.exposure_ev,
        "rotation_degrees": params.rotation_degrees,
        "crop": crop,
        "erase": erase,
        "temperature_k": params.temperature_k,
        "tint": params.tint,
        "filter": params.filter.id(),
        "levels": {
            "black_point": params.levels.black_point,
            "white_point": params.levels.white_point,
            "gamma": params.levels.gamma,
        },
        "detail": {
            "sharpen_amount": params.detail.sharpen_amount,
            "denoise_strength": params.detail.denoise_strength,
        },
        "curve": {
            "shadows": params.curve.shadows,
            "midtones": params.curve.midtones,
            "highlights": params.curve.highlights,
        },
        "cutout": {
            "enabled": params.cutout.enabled,
            "tolerance": params.cutout.tolerance,
            "feather": params.cutout.feather,
        },
        "tone": {
            "shadows": params.tone.shadows,
            "highlights": params.tone.highlights,
        },
        "regions": regions,
        "beauty": {
            "smooth": params.beauty.smooth,
            "whiten": params.beauty.whiten,
            "tone": params.beauty.tone,
            "blemish": params.beauty.blemish,
            "dark_circles": params.beauty.dark_circles,
            "nasolabial": params.beauty.nasolabial,
            "neck_lines": params.beauty.neck_lines,
            "even_tone": params.beauty.even_tone,
            "oil_control": params.beauty.oil_control,
        },
        "face_shape": {
            "slim_face": params.face_shape.slim_face,
            "big_eyes": params.face_shape.big_eyes,
            "slim_nose": params.face_shape.slim_nose,
            "chin": params.face_shape.chin,
            "cheekbones": params.face_shape.cheekbones,
            "philtrum": params.face_shape.philtrum,
            "jawline": params.face_shape.jawline,
            "brows": params.face_shape.brows,
            "eye_spacing": params.face_shape.eye_spacing,
            "inner_corner": params.face_shape.inner_corner,
            "outer_corner": params.face_shape.outer_corner,
            "lower_lid": params.face_shape.lower_lid,
            "aegyo_sal": params.face_shape.aegyo_sal,
            "eye_bags": params.face_shape.eye_bags,
            "nose_width": params.face_shape.nose_width,
            "nose_length": params.face_shape.nose_length,
            "mouth_corner": params.face_shape.mouth_corner,
            "lips": params.face_shape.lips,
            "forehead_height": params.face_shape.forehead_height,
            "hairline": params.face_shape.hairline,
            "temples": params.face_shape.temples,
            "crown": params.face_shape.crown,
        },
        "body": {
            "slim_body": params.body.slim_body,
            "slim_waist": params.body.slim_waist,
            "slim_legs": params.body.slim_legs,
            "long_legs": params.body.long_legs,
            "neck": params.body.neck,
            "shoulders": params.body.shoulders,
            "trapezius": params.body.trapezius,
            "arms": params.body.arms,
        },
        "makeup": {
            "lipstick": params.makeup.lipstick,
            "blush": params.makeup.blush,
            "eyeshadow": params.makeup.eyeshadow,
            "contour": params.makeup.contour,
            "highlight": params.makeup.highlight,
            "double_eyelid": params.makeup.double_eyelid,
            "brows": params.makeup.brows,
            "nose_shadow": params.makeup.nose_shadow,
            "hairline_shadow": params.makeup.hairline_shadow,
            "contacts": params.makeup.contacts,
        },
        "background_blur": {
            "strength": params.background_blur.strength,
        },
        "mesh_warp": {
            "strength": params.mesh_warp.strength,
            "has_reference": params.mesh_warp.has_reference(),
        },
    })
}

fn before_after(before: Value, after: Value) -> Value {
    json!({ "ok": true, "before": before, "after": after })
}

fn format_from_path(path: &Path) -> String {
    path.extension()
        .and_then(|extension| extension.to_str())
        .filter(|extension| !extension.is_empty())
        .map(|extension| extension.to_ascii_lowercase())
        .unwrap_or_else(|| "unknown".to_string())
}

fn parse_params<T: DeserializeOwned>(tool: &str, arguments: &Value) -> Result<T, Value> {
    let value = if arguments.is_null() {
        json!({})
    } else {
        arguments.clone()
    };
    serde_json::from_value(value)
        .map_err(|error| error_result(format!("参数解析失败：工具 {tool} 的参数无效：{error}")))
}

fn lock_session(session: &SharedSession) -> std::sync::MutexGuard<'_, Option<EditSession>> {
    session
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// 执行单个工具调用并返回结构化结果 JSON。
///
/// 成功为 `{"ok": true, ...}`，失败为 `{"ok": false, "error": "..."}`；
/// 未知工具同样返回结构化错误而不是 panic。
pub fn execute_tool(session: &SharedSession, name: &str, arguments: &Value) -> Value {
    match name {
        TOOL_OPEN_IMAGE => execute_open_image(session, arguments),
        TOOL_SAVE_IMAGE => execute_save_image(session, arguments),
        TOOL_GET_IMAGE_STATE => execute_get_image_state(session),
        TOOL_ADJUST_EXPOSURE => execute_adjust_exposure(session, arguments),
        TOOL_ROTATE => execute_rotate(session, arguments),
        TOOL_CROP => execute_crop(session, arguments),
        TOOL_ADJUST_WHITE_BALANCE => execute_adjust_white_balance(session, arguments),
        TOOL_APPLY_FILTER => execute_apply_filter(session, arguments),
        TOOL_ADJUST_LEVELS => execute_adjust_levels(session, arguments),
        TOOL_ADJUST_DETAIL => execute_adjust_detail(session, arguments),
        TOOL_ADJUST_CURVE => execute_adjust_curve(session, arguments),
        TOOL_ADJUST_CUTOUT => execute_adjust_cutout(session, arguments),
        TOOL_ERASE_REGION => execute_erase_region(session, arguments),
        TOOL_ADJUST_TONE_MAPPING => execute_adjust_tone_mapping(session, arguments),
        TOOL_ADJUST_REGION => execute_adjust_region(session, arguments),
        TOOL_DETECT_FACES => execute_detect_faces(session, arguments),
        TOOL_ADJUST_BEAUTY => execute_adjust_beauty(session, arguments),
        TOOL_ADJUST_FACE_SHAPE => execute_adjust_face_shape(session, arguments),
        TOOL_ADJUST_BODY => execute_adjust_body(session, arguments),
        TOOL_ADJUST_MAKEUP => execute_adjust_makeup(session, arguments),
        TOOL_ADJUST_BACKGROUND_BLUR => execute_adjust_background_blur(session, arguments),
        TOOL_APPLY_RECIPE => execute_apply_recipe(session, arguments),
        TOOL_APPLY_MESH_WARP => execute_apply_mesh_warp(session, arguments),
        TOOL_GET_IMAGE_PREVIEW => execute_get_image_preview(session),
        other => error_result(format!("未知工具：{other}")),
    }
}

fn execute_open_image(session: &SharedSession, arguments: &Value) -> Value {
    let params: OpenImageParams = match parse_params(TOOL_OPEN_IMAGE, arguments) {
        Ok(params) => params,
        Err(error) => return error,
    };
    if params.path.trim().is_empty() {
        return error_result("打开图片失败：路径不能为空");
    }
    let document = match ImageDocument::open(&params.path) {
        Ok(document) => document,
        Err(error) => return error_result(format!("打开图片失败：{error:#}")),
    };
    let (width, height) = document.dimensions();
    let format = format_from_path(Path::new(&params.path));
    *lock_session(session) = Some(EditSession::new(document));
    json!({
        "ok": true,
        "path": params.path,
        "width": width,
        "height": height,
        "format": format,
    })
}

fn save_rendered_image(rendered: &ImageDocument, path: &str) -> Result<(), String> {
    crate::engine::save_rgba(&rendered.pixels, Path::new(path))
}

fn execute_save_image(session: &SharedSession, arguments: &Value) -> Value {
    let params: SaveImageParams = match parse_params(TOOL_SAVE_IMAGE, arguments) {
        Ok(params) => params,
        Err(error) => return error,
    };
    if params.path.trim().is_empty() {
        return error_result("保存图片失败：路径不能为空");
    }
    let rendered = {
        let guard = lock_session(session);
        let Some(edit_session) = guard.as_ref() else {
            return error_result(format!("{NO_IMAGE_ERROR}，无法保存图片"));
        };
        edit_session.render()
    };
    let (width, height) = rendered.dimensions();
    if let Err(error) = save_rendered_image(&rendered, &params.path) {
        return error_result(error);
    }
    json!({
        "ok": true,
        "path": params.path,
        "width": width,
        "height": height,
    })
}

fn execute_get_image_state(session: &SharedSession) -> Value {
    let guard = lock_session(session);
    let Some(edit_session) = guard.as_ref() else {
        return json!({ "ok": true, "open": false });
    };
    let params = edit_session.params();
    let (width, height) = match params.crop {
        Some(crop) => (crop.width, crop.height),
        None => {
            let (original_width, original_height) = edit_session.original().dimensions();
            rotated_dimensions(original_width, original_height, params.rotation_degrees)
        }
    };
    let format = edit_session
        .original()
        .path
        .as_deref()
        .map(format_from_path)
        .unwrap_or_else(|| "unknown".to_string());
    json!({
        "ok": true,
        "open": true,
        "image": {
            "width": width,
            "height": height,
            "format": format,
        },
        "params": params_json(params),
    })
}

fn execute_adjust_exposure(session: &SharedSession, arguments: &Value) -> Value {
    let params: ExposureParams = match parse_params(TOOL_ADJUST_EXPOSURE, arguments) {
        Ok(params) => params,
        Err(error) => return error,
    };
    let mut guard = lock_session(session);
    let Some(edit_session) = guard.as_mut() else {
        return error_result(NO_IMAGE_ERROR);
    };
    let before = params_json(edit_session.params());
    if !params.ev.is_finite() || !(-5.0..=5.0).contains(&params.ev) {
        return error_result(format!(
            "曝光调整失败：曝光值 {} EV 超出允许范围 [-5.0, 5.0]",
            params.ev
        ));
    }
    if let Err(error) = edit_session.set_exposure(params.ev) {
        return error_result(format!("曝光调整失败：{error}"));
    }
    let after = params_json(edit_session.params());
    before_after(before, after)
}

fn execute_rotate(session: &SharedSession, arguments: &Value) -> Value {
    let params: RotateParams = match parse_params(TOOL_ROTATE, arguments) {
        Ok(params) => params,
        Err(error) => return error,
    };
    let mut guard = lock_session(session);
    let Some(edit_session) = guard.as_mut() else {
        return error_result(NO_IMAGE_ERROR);
    };
    let before = params_json(edit_session.params());
    if !params.degrees.is_finite() {
        return error_result("旋转失败：角度必须为有限数值");
    }
    if let Err(error) = edit_session.set_rotation(params.degrees) {
        return error_result(format!("旋转失败：{error}"));
    }
    let after = params_json(edit_session.params());
    before_after(before, after)
}

fn execute_crop(session: &SharedSession, arguments: &Value) -> Value {
    let params: CropParams = match parse_params(TOOL_CROP, arguments) {
        Ok(params) => params,
        Err(error) => return error,
    };
    let mut guard = lock_session(session);
    let Some(edit_session) = guard.as_mut() else {
        return error_result(NO_IMAGE_ERROR);
    };
    let current = edit_session.params();
    let before = params_json(current);
    let (original_width, original_height) = edit_session.original().dimensions();
    let (rotated_width, rotated_height) =
        rotated_dimensions(original_width, original_height, current.rotation_degrees);
    // 与界面 App::confirm_crop 一致：以已有裁剪的 (x, y) 为原点叠加。
    let base = current
        .crop
        .unwrap_or_else(|| Crop::new(0, 0, rotated_width, rotated_height));
    let (Some(x), Some(y)) = (base.x.checked_add(params.x), base.y.checked_add(params.y)) else {
        return error_result("裁剪失败：裁剪区域超出图像范围");
    };
    let out_of_bounds = params.width == 0
        || params.height == 0
        || u64::from(x) + u64::from(params.width) > u64::from(rotated_width)
        || u64::from(y) + u64::from(params.height) > u64::from(rotated_height);
    if out_of_bounds {
        return error_result(format!(
            "裁剪失败：矩形 ({x}, {y}, {}x{}) 必须在 {}x{} 的旋转后图像范围内且宽高大于 0",
            params.width, params.height, rotated_width, rotated_height
        ));
    }
    let new_crop = Crop::new(x, y, params.width, params.height);
    if let Err(error) = edit_session.set_crop(Some(new_crop)) {
        return error_result(format!("裁剪失败：{error}"));
    }
    let after = params_json(edit_session.params());
    before_after(before, after)
}

fn execute_adjust_white_balance(session: &SharedSession, arguments: &Value) -> Value {
    let params: WhiteBalanceParams = match parse_params(TOOL_ADJUST_WHITE_BALANCE, arguments) {
        Ok(params) => params,
        Err(error) => return error,
    };
    let mut guard = lock_session(session);
    let Some(edit_session) = guard.as_mut() else {
        return error_result(NO_IMAGE_ERROR);
    };
    let before = params_json(edit_session.params());
    if !params.temperature_k.is_finite() || !(2000.0..=50000.0).contains(&params.temperature_k) {
        return error_result(format!(
            "白平衡调整失败：色温 {} K 超出允许范围 [2000, 50000]",
            params.temperature_k
        ));
    }
    if !params.tint.is_finite() || !(-1.0..=1.0).contains(&params.tint) {
        return error_result(format!(
            "白平衡调整失败：色调 {} 超出允许范围 [-1.0, 1.0]",
            params.tint
        ));
    }
    if let Err(error) = edit_session.set_white_balance(params.temperature_k, params.tint) {
        return error_result(format!("白平衡调整失败：{error}"));
    }
    let after = params_json(edit_session.params());
    before_after(before, after)
}

fn execute_apply_filter(session: &SharedSession, arguments: &Value) -> Value {
    let params: ApplyFilterParams = match parse_params(TOOL_APPLY_FILTER, arguments) {
        Ok(params) => params,
        Err(error) => return error,
    };
    let mut guard = lock_session(session);
    let Some(edit_session) = guard.as_mut() else {
        return error_result(NO_IMAGE_ERROR);
    };
    let Some(preset) = FilterPreset::from_id(&params.preset) else {
        return error_result(format!("应用滤镜失败：未知滤镜 {}", params.preset));
    };
    let before = params_json(edit_session.params());
    if let Err(error) = edit_session.set_filter(preset) {
        return error_result(format!("应用滤镜失败：{error}"));
    }
    let after = params_json(edit_session.params());
    before_after(before, after)
}

fn execute_adjust_levels(session: &SharedSession, arguments: &Value) -> Value {
    let params: AdjustLevelsParams = match parse_params(TOOL_ADJUST_LEVELS, arguments) {
        Ok(params) => params,
        Err(error) => return error,
    };
    let mut guard = lock_session(session);
    let Some(edit_session) = guard.as_mut() else {
        return error_result(NO_IMAGE_ERROR);
    };
    let levels = match Levels::new(params.black_point, params.white_point, params.gamma) {
        Ok(levels) => levels,
        Err(error) => return error_result(format!("色阶调整失败：{error}")),
    };
    let before = params_json(edit_session.params());
    if let Err(error) = edit_session.set_levels(levels) {
        return error_result(format!("色阶调整失败：{error}"));
    }
    let after = params_json(edit_session.params());
    before_after(before, after)
}

fn execute_adjust_detail(session: &SharedSession, arguments: &Value) -> Value {
    let params: AdjustDetailParams = match parse_params(TOOL_ADJUST_DETAIL, arguments) {
        Ok(params) => params,
        Err(error) => return error,
    };
    let mut guard = lock_session(session);
    let Some(edit_session) = guard.as_mut() else {
        return error_result(NO_IMAGE_ERROR);
    };
    let detail = match Detail::new(params.sharpen_amount, params.denoise_strength) {
        Ok(detail) => detail,
        Err(error) => return error_result(format!("细节调整失败：{error}")),
    };
    let before = params_json(edit_session.params());
    if let Err(error) = edit_session.set_detail(detail) {
        return error_result(format!("细节调整失败：{error}"));
    }
    let after = params_json(edit_session.params());
    before_after(before, after)
}

fn execute_adjust_curve(session: &SharedSession, arguments: &Value) -> Value {
    let params: AdjustCurveParams = match parse_params(TOOL_ADJUST_CURVE, arguments) {
        Ok(params) => params,
        Err(error) => return error,
    };
    let mut guard = lock_session(session);
    let Some(edit_session) = guard.as_mut() else {
        return error_result(NO_IMAGE_ERROR);
    };
    let curve = match Curve::new(params.shadows, params.midtones, params.highlights) {
        Ok(curve) => curve,
        Err(error) => return error_result(format!("曲线调整失败：{error}")),
    };
    let before = params_json(edit_session.params());
    if let Err(error) = edit_session.set_curve(curve) {
        return error_result(format!("曲线调整失败：{error}"));
    }
    let after = params_json(edit_session.params());
    before_after(before, after)
}

fn execute_adjust_cutout(session: &SharedSession, arguments: &Value) -> Value {
    let params: AdjustCutoutParams = match parse_params(TOOL_ADJUST_CUTOUT, arguments) {
        Ok(params) => params,
        Err(error) => return error,
    };
    let mut guard = lock_session(session);
    let Some(edit_session) = guard.as_mut() else {
        return error_result(NO_IMAGE_ERROR);
    };
    let cutout = match Cutout::new(params.enabled, params.tolerance, params.feather) {
        Ok(cutout) => cutout,
        Err(error) => return error_result(format!("抠图调整失败：{error}")),
    };
    let before = params_json(edit_session.params());
    if let Err(error) = edit_session.set_cutout(cutout) {
        return error_result(format!("抠图调整失败：{error}"));
    }
    let after = params_json(edit_session.params());
    before_after(before, after)
}

fn execute_erase_region(session: &SharedSession, arguments: &Value) -> Value {
    let params: EraseRegionParams = match parse_params(TOOL_ERASE_REGION, arguments) {
        Ok(params) => params,
        Err(error) => return error,
    };
    let mut guard = lock_session(session);
    let Some(edit_session) = guard.as_mut() else {
        return error_result(NO_IMAGE_ERROR);
    };
    let before = params_json(edit_session.params());
    let region = EraseRegion::new(params.x, params.y, params.width, params.height);
    if let Err(error) = edit_session.set_erase(Some(region)) {
        return error_result(format!("擦除失败：{error}"));
    }
    let after = params_json(edit_session.params());
    before_after(before, after)
}

fn execute_adjust_tone_mapping(session: &SharedSession, arguments: &Value) -> Value {
    let params: AdjustToneMappingParams = match parse_params(TOOL_ADJUST_TONE_MAPPING, arguments) {
        Ok(params) => params,
        Err(error) => return error,
    };
    let mut guard = lock_session(session);
    let Some(edit_session) = guard.as_mut() else {
        return error_result(NO_IMAGE_ERROR);
    };
    let tone = match ToneMapping::new(params.shadows, params.highlights) {
        Ok(tone) => tone,
        Err(error) => return error_result(format!("影调调整失败：{error}")),
    };
    let before = params_json(edit_session.params());
    if let Err(error) = edit_session.set_tone_mapping(tone) {
        return error_result(format!("影调调整失败：{error}"));
    }
    let after = params_json(edit_session.params());
    before_after(before, after)
}

fn execute_adjust_region(session: &SharedSession, arguments: &Value) -> Value {
    let params: AdjustRegionParams = match parse_params(TOOL_ADJUST_REGION, arguments) {
        Ok(params) => params,
        Err(error) => return error,
    };
    let mut guard = lock_session(session);
    let Some(edit_session) = guard.as_mut() else {
        return error_result(NO_IMAGE_ERROR);
    };
    let shape = match params.shape.as_deref() {
        None => RegionShape::Rect,
        Some(id) => match RegionShape::from_id(id) {
            Some(shape) => shape,
            None => return error_result(format!("区域调整失败：未知区域形状 {id}")),
        },
    };
    let layer = RegionLayer {
        enabled: params.enabled,
        shape,
        x: params.x,
        y: params.y,
        width: params.width,
        height: params.height,
        feather: params.feather,
        exposure_ev: params.exposure_ev,
        temperature_k: params.temperature_k,
        tint: params.tint,
        invert: params.invert,
    };
    let before = params_json(edit_session.params());
    if let Err(error) = edit_session.set_region_layer(params.index as usize, layer) {
        return error_result(format!("区域调整失败：{error}"));
    }
    let after = params_json(edit_session.params());
    before_after(before, after)
}

fn rec(value: f32) -> f32 {
    (value * 10000.0).round() / 10000.0
}

/// 把人脸检测结果转换为 MCP 返回 JSON：人脸框、置信度、关键点与 22 键推荐脸型对象。
pub fn face_payload(face: &Face) -> Value {
    let landmarks: Vec<[i64; 2]> = face
        .landmarks
        .iter()
        .map(|point| [point[0].round() as i64, point[1].round() as i64])
        .collect();
    let recommendation = recommend_face_shape(face);
    json!({
        "x": face.x.round() as i64,
        "y": face.y.round() as i64,
        "width": face.width.round() as i64,
        "height": face.height.round() as i64,
        "confidence": rec(face.confidence),
        "landmarks": landmarks,
        "recommendation": {
            "slim_face": rec(recommendation.slim_face),
            "big_eyes": rec(recommendation.big_eyes),
            "slim_nose": rec(recommendation.slim_nose),
            "chin": rec(recommendation.chin),
            "cheekbones": rec(recommendation.cheekbones),
            "philtrum": rec(recommendation.philtrum),
            "jawline": rec(recommendation.jawline),
            "brows": rec(recommendation.brows),
            "eye_spacing": rec(recommendation.eye_spacing),
            "inner_corner": rec(recommendation.inner_corner),
            "outer_corner": rec(recommendation.outer_corner),
            "lower_lid": rec(recommendation.lower_lid),
            "aegyo_sal": rec(recommendation.aegyo_sal),
            "eye_bags": rec(recommendation.eye_bags),
            "nose_width": rec(recommendation.nose_width),
            "nose_length": rec(recommendation.nose_length),
            "mouth_corner": rec(recommendation.mouth_corner),
            "lips": rec(recommendation.lips),
            "forehead_height": rec(recommendation.forehead_height),
            "hairline": rec(recommendation.hairline),
            "temples": rec(recommendation.temples),
            "crown": rec(recommendation.crown),
        },
    })
}

fn execute_detect_faces(session: &SharedSession, _arguments: &Value) -> Value {
    let rendered = {
        let guard = lock_session(session);
        let Some(edit_session) = guard.as_ref() else {
            return error_result(NO_IMAGE_ERROR);
        };
        edit_session.render()
    };
    match crate::engine::face::detect_faces(&rendered.pixels) {
        Err(error) => error_result(error),
        Ok(faces) => json!({
            "ok": true,
            "faces": faces.iter().map(face_payload).collect::<Vec<_>>(),
        }),
    }
}

fn execute_adjust_beauty(session: &SharedSession, arguments: &Value) -> Value {
    let params: AdjustBeautyParams = match parse_params(TOOL_ADJUST_BEAUTY, arguments) {
        Ok(params) => params,
        Err(error) => return error,
    };
    let mut guard = lock_session(session);
    let Some(edit_session) = guard.as_mut() else {
        return error_result(NO_IMAGE_ERROR);
    };
    let beauty = SkinBeauty {
        smooth: params.smooth,
        whiten: params.whiten,
        tone: params.tone,
        blemish: params.blemish,
        dark_circles: params.dark_circles,
        nasolabial: params.nasolabial,
        neck_lines: params.neck_lines,
        even_tone: params.even_tone,
        oil_control: params.oil_control,
    };
    let before = params_json(edit_session.params());
    if let Err(error) = edit_session.set_beauty(beauty) {
        return error_result(format!("美颜调整失败：{error}"));
    }
    let after = params_json(edit_session.params());
    before_after(before, after)
}

fn execute_adjust_face_shape(session: &SharedSession, arguments: &Value) -> Value {
    let params: AdjustFaceShapeParams = match parse_params(TOOL_ADJUST_FACE_SHAPE, arguments) {
        Ok(params) => params,
        Err(error) => return error,
    };
    let mut guard = lock_session(session);
    let Some(edit_session) = guard.as_mut() else {
        return error_result(NO_IMAGE_ERROR);
    };
    let shape = FaceShape {
        slim_face: params.slim_face,
        big_eyes: params.big_eyes,
        slim_nose: params.slim_nose,
        chin: params.chin,
        cheekbones: params.cheekbones,
        philtrum: params.philtrum,
        jawline: params.jawline,
        brows: params.brows,
        eye_spacing: params.eye_spacing,
        inner_corner: params.inner_corner,
        outer_corner: params.outer_corner,
        lower_lid: params.lower_lid,
        aegyo_sal: params.aegyo_sal,
        eye_bags: params.eye_bags,
        nose_width: params.nose_width,
        nose_length: params.nose_length,
        mouth_corner: params.mouth_corner,
        lips: params.lips,
        forehead_height: params.forehead_height,
        hairline: params.hairline,
        temples: params.temples,
        crown: params.crown,
    };
    let before = params_json(edit_session.params());
    if let Err(error) = edit_session.set_face_shape(shape) {
        return error_result(format!("脸型调整失败：{error}"));
    }
    let after = params_json(edit_session.params());
    before_after(before, after)
}

fn execute_adjust_body(session: &SharedSession, arguments: &Value) -> Value {
    let params: AdjustBodyParams = match parse_params(TOOL_ADJUST_BODY, arguments) {
        Ok(params) => params,
        Err(error) => return error,
    };
    let mut guard = lock_session(session);
    let Some(edit_session) = guard.as_mut() else {
        return error_result(NO_IMAGE_ERROR);
    };
    let body = BodyShape {
        slim_body: params.slim_body,
        slim_waist: params.slim_waist,
        slim_legs: params.slim_legs,
        long_legs: params.long_legs,
        neck: params.neck,
        shoulders: params.shoulders,
        trapezius: params.trapezius,
        arms: params.arms,
    };
    let before = params_json(edit_session.params());
    if let Err(error) = edit_session.set_body(body) {
        return error_result(format!("美体调整失败：{error}"));
    }
    let after = params_json(edit_session.params());
    before_after(before, after)
}

fn execute_adjust_makeup(session: &SharedSession, arguments: &Value) -> Value {
    let params: AdjustMakeupParams = match parse_params(TOOL_ADJUST_MAKEUP, arguments) {
        Ok(params) => params,
        Err(error) => return error,
    };
    let mut guard = lock_session(session);
    let Some(edit_session) = guard.as_mut() else {
        return error_result(NO_IMAGE_ERROR);
    };
    let makeup = Makeup {
        lipstick: params.lipstick,
        blush: params.blush,
        eyeshadow: params.eyeshadow,
        contour: params.contour,
        highlight: params.highlight,
        double_eyelid: params.double_eyelid,
        brows: params.brows,
        nose_shadow: params.nose_shadow,
        hairline_shadow: params.hairline_shadow,
        contacts: params.contacts,
    };
    let before = params_json(edit_session.params());
    if let Err(error) = edit_session.set_makeup(makeup) {
        return error_result(format!("妆容调整失败：{error}"));
    }
    let after = params_json(edit_session.params());
    before_after(before, after)
}

fn execute_adjust_background_blur(session: &SharedSession, arguments: &Value) -> Value {
    let params: AdjustBackgroundBlurParams =
        match parse_params(TOOL_ADJUST_BACKGROUND_BLUR, arguments) {
            Ok(params) => params,
            Err(error) => return error,
        };
    let mut guard = lock_session(session);
    let Some(edit_session) = guard.as_mut() else {
        return error_result(NO_IMAGE_ERROR);
    };
    let blur = BackgroundBlur {
        strength: params.strength,
    };
    let before = params_json(edit_session.params());
    if let Err(error) = edit_session.set_background_blur(blur) {
        return error_result(format!("背景虚化调整失败：{error}"));
    }
    let after = params_json(edit_session.params());
    before_after(before, after)
}

fn execute_apply_recipe(session: &SharedSession, arguments: &Value) -> Value {
    let params: ApplyRecipeParams = match parse_params(TOOL_APPLY_RECIPE, arguments) {
        Ok(params) => params,
        Err(error) => return error,
    };
    let mut guard = lock_session(session);
    let Some(edit_session) = guard.as_mut() else {
        return error_result(NO_IMAGE_ERROR);
    };
    let Some(id) = RecipeId::from_id(&params.recipe) else {
        return error_result(format!(
            "未知配方：{}（可选 natural、refined、sweet、contour、studio、fresh、retro、cool）",
            params.recipe
        ));
    };
    let before = params_json(edit_session.params());
    if let Err(error) = edit_session.apply_recipe(&id.recipe()) {
        return error_result(format!("配方应用失败：{error}"));
    }
    let after = params_json(edit_session.params());
    let mut result = before_after(before, after);
    if let Some(object) = result.as_object_mut() {
        object.insert(
            "recipe".to_string(),
            json!({ "id": id.id(), "label": id.label() }),
        );
    }
    result
}

fn round4(value: f32) -> f64 {
    (f64::from(value) * 10000.0).round() / 10000.0
}

fn execute_apply_mesh_warp(session: &SharedSession, arguments: &Value) -> Value {
    let params: ApplyMeshWarpParams = match parse_params(TOOL_APPLY_MESH_WARP, arguments) {
        Ok(params) => params,
        Err(error) => return error,
    };
    let mut guard = lock_session(session);
    let Some(edit_session) = guard.as_mut() else {
        return error_result(NO_IMAGE_ERROR);
    };
    let current = edit_session.params().mesh_warp;
    let mut warp = MeshWarp {
        strength: params.strength,
        ..MeshWarp::default()
    };
    if let Err(error) = validate_mesh_warp(&warp) {
        return error_result(format!("参考变形设置失败：{error}"));
    }
    if let Some(path) = params.reference_path.as_deref() {
        match extract_reference_from_file(Path::new(path)) {
            Ok(Some(reference)) => warp.reference = reference,
            Ok(None) => return error_result("参考照片中未检测到人脸"),
            Err(error) => return error_result(error),
        }
    } else if !current.has_reference() {
        return error_result("尚未设置参考照片，请先提供 reference_path");
    } else {
        warp.reference = current.reference;
    }
    match edit_session.set_mesh_warp(warp) {
        Ok(()) => json!({
            "ok": true,
            "mesh_warp": {
                "strength": round4(warp.strength),
                "has_reference": warp.has_reference(),
            }
        }),
        Err(error) => error_result(format!("参考变形设置失败：{error}")),
    }
}

fn execute_get_image_preview(session: &SharedSession) -> Value {
    let rendered = {
        let guard = lock_session(session);
        let Some(edit_session) = guard.as_ref() else {
            return error_result("尚未打开图片");
        };
        edit_session.render()
    };
    match preview_base64(&rendered) {
        Ok((base64, width, height)) => json!({
            "ok": true,
            "media_type": PREVIEW_MEDIA_TYPE,
            "width": width,
            "height": height,
            "image_base64": base64,
        }),
        Err(error) => error_result(error),
    }
}
