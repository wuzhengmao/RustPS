//! 非破坏性编辑会话：保留原图与编辑参数，按需重新渲染显示用文档。

use anyhow::Result;
use serde::{Deserialize, Serialize};

use super::ImageOperation;
use super::background_blur::{BackgroundBlur, apply_background_blur, validate_background_blur};
use super::beauty::{SkinBeauty, apply_beauty, validate_beauty};
use super::body::{BodyShape, apply_body_shape, neck_anchor, validate_body_shape};
use super::crop::{Crop, Rotation, normalize_rotation, rotated_dimensions, validate_crop};
use super::curve::{Curve, apply_curve, validate_curve};
use super::cutout::{Cutout, apply_cutout, validate_cutout};
use super::detail::{Detail, apply_detail, validate_detail};
use super::erase::{EraseRegion, erase_region, validate_erase_region};
use super::exposure::{Exposure, validate_ev};
use super::face::detect_faces;
use super::face_shape::{FaceShape, apply_face_shape, validate_face_shape};
use super::filter::{FilterPreset, apply_filter};
use super::history::{EditHistory, HistoryEntry};
use super::image::ImageDocument;
use super::levels::{Levels, apply_levels, validate_levels};
use super::makeup::{Makeup, apply_makeup, validate_makeup};
use super::mesh::{MeshWarp, validate_mesh_warp};
use super::recipe::Recipe;
use super::region::{MAX_REGION_LAYERS, RegionLayer, apply_region_layers, validate_region_layer};
use super::tone::{ToneMapping, apply_tone_mapping, validate_tone};
use super::white_balance::{WhiteBalance, validate_white_balance};

/// 当前生效的编辑参数（绝对参数，不累加）。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EditParams {
    /// 相对原图的曝光补偿（EV），范围 -5.0..=5.0，默认 0.0。
    pub exposure_ev: f32,
    /// 相对原图的顺时针旋转角度，规范化到 [0, 360)，默认 0.0。
    pub rotation_degrees: f32,
    /// 旋转后图像坐标系中的裁剪矩形，默认 None。
    pub crop: Option<Crop>,
    /// 色温（K），范围 2000.0..=50000.0，默认 6500.0（中性）。
    pub temperature_k: f32,
    /// 色调，范围 -1.0..=1.0，默认 0.0（中性）。
    pub tint: f32,
    /// 滤镜预设，默认 `FilterPreset::None`。
    pub filter: FilterPreset,
    /// 色阶参数，默认 (0.0, 255.0, 1.0)。
    pub levels: Levels,
    /// 曲线参数，默认 (64.0, 128.0, 192.0)。
    pub curve: Curve,
    /// 细节参数（锐化与降噪），默认 (0.0, 0.0)。
    pub detail: Detail,
    /// 抠图参数（背景移除），默认未启用。
    pub cutout: Cutout,
    /// 擦除修复区域（相对当前渲染结果），默认 None。
    pub erase: Option<EraseRegion>,
    /// 影调映射参数（阴影/高光），默认两者 0.0。
    pub tone: ToneMapping,
    /// 区域蒙版图层（最多 4 层），默认全为默认层。
    pub regions: [RegionLayer; MAX_REGION_LAYERS],
    /// 肤质美颜参数，默认全 0（恒等）。
    pub beauty: SkinBeauty,
    /// 脸型五官参数，默认全 0（恒等）。
    pub face_shape: FaceShape,
    /// 美体塑形参数，默认全 0（恒等）。
    pub body: BodyShape,
    /// 妆容参数，默认全 0（恒等）。
    pub makeup: Makeup,
    /// 背景虚化参数，默认 0（恒等）。
    pub background_blur: BackgroundBlur,
    /// 参考图网格变形参数，默认强度 0、无参考（恒等）。
    pub mesh_warp: MeshWarp,
}

impl Default for EditParams {
    fn default() -> Self {
        Self {
            exposure_ev: 0.0,
            rotation_degrees: 0.0,
            crop: None,
            temperature_k: 6500.0,
            tint: 0.0,
            filter: FilterPreset::None,
            levels: Levels::default(),
            curve: Curve::default(),
            detail: Detail::default(),
            cutout: Cutout::default(),
            erase: None,
            tone: ToneMapping::default(),
            regions: [RegionLayer::default(); MAX_REGION_LAYERS],
            beauty: SkinBeauty::default(),
            face_shape: FaceShape::default(),
            body: BodyShape::default(),
            makeup: Makeup::default(),
            background_blur: BackgroundBlur::default(),
            mesh_warp: MeshWarp::default(),
        }
    }
}

/// 编辑状态快照：参数、撤销/重做栈与交互前参数，用于按对话轮次整体回退。
///
/// 仅回退 `params` 会让重做栈残留该轮改动，因此快照必须连历史一起保存。
#[derive(Debug, Clone)]
pub struct EditCheckpoint {
    params: EditParams,
    history: EditHistory,
    interaction_before: Option<EditParams>,
}

/// 非破坏性编辑会话：`original` 永不修改，`render` 每次都从原图按参数重渲染。
#[derive(Debug, Clone)]
pub struct EditSession {
    original: ImageDocument,
    params: EditParams,
    history: EditHistory,
    /// 交互（滑块拖拽）开始前的参数快照；`Some` 表示正处于交互中。
    interaction_before: Option<EditParams>,
}

impl EditSession {
    pub fn new(original: ImageDocument) -> Self {
        Self {
            original,
            params: EditParams::default(),
            history: EditHistory::with_default_limit(),
            interaction_before: None,
        }
    }

    pub fn original(&self) -> &ImageDocument {
        &self.original
    }

    pub fn params(&self) -> EditParams {
        self.params
    }

    pub fn history(&self) -> &EditHistory {
        &self.history
    }

    /// 导出当前状态快照（参数 + 历史 + 交互前参数），不影响会话本身。
    pub fn checkpoint(&self) -> EditCheckpoint {
        EditCheckpoint {
            params: self.params,
            history: self.history.clone(),
            interaction_before: self.interaction_before,
        }
    }

    /// 恢复到指定快照：整体替换参数、历史与交互状态（渲染结果由调用方同步）。
    pub fn restore_checkpoint(&mut self, checkpoint: EditCheckpoint) {
        self.params = checkpoint.params;
        self.history = checkpoint.history;
        self.interaction_before = checkpoint.interaction_before;
    }

    /// 整体替换参数（用于打开草稿）：逐项校验，失败不改状态；成功后清空撤销/重做栈与交互状态。
    pub fn restore_params(&mut self, params: EditParams) -> Result<(), String> {
        validate_ev(params.exposure_ev).map_err(|error| error.to_string())?;
        validate_white_balance(params.temperature_k, params.tint)
            .map_err(|error| error.to_string())?;
        validate_levels(
            params.levels.black_point,
            params.levels.white_point,
            params.levels.gamma,
        )?;
        validate_curve(
            params.curve.shadows,
            params.curve.midtones,
            params.curve.highlights,
        )?;
        validate_detail(params.detail.sharpen_amount, params.detail.denoise_strength)?;
        validate_cutout(params.cutout.tolerance, params.cutout.feather)?;
        validate_tone(params.tone.shadows, params.tone.highlights)?;
        normalize_rotation(params.rotation_degrees).map_err(|error| error.to_string())?;

        let (original_width, original_height) = self.original.dimensions();
        let (rotated_width, rotated_height) =
            rotated_dimensions(original_width, original_height, params.rotation_degrees);
        if let Some(crop) = params.crop {
            validate_crop(crop, rotated_width, rotated_height)
                .map_err(|error| error.to_string())?;
        }
        let (width, height) = match params.crop {
            Some(crop) => (crop.width, crop.height),
            None => (rotated_width, rotated_height),
        };
        for layer in &params.regions {
            validate_region_layer(*layer, width, height)?;
        }
        validate_beauty(&params.beauty)?;
        validate_face_shape(&params.face_shape)?;
        validate_body_shape(&params.body)?;
        validate_makeup(&params.makeup)?;
        validate_background_blur(&params.background_blur)?;
        validate_mesh_warp(&params.mesh_warp)?;
        if let Some(erase) = params.erase {
            validate_erase_region(erase, width, height)?;
        }

        self.params = params;
        self.history.clear();
        self.interaction_before = None;
        Ok(())
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// 导出从旧到新的历史条目视图。
    pub fn history_entries(&self) -> Vec<HistoryEntry> {
        self.history.entries(self.params)
    }

    /// 当前状态在历史条目序列中的下标（等于撤销栈长度）。
    pub fn history_index(&self) -> usize {
        self.history.undo_len()
    }

    /// 跳转到历史条目下标；等于当前或越界返回 false 且不改状态；否则循环 undo/redo 到达并返回 true。
    pub fn jump_to(&mut self, index: usize) -> bool {
        let current_index = self.history_index();
        if index == current_index || index > self.history.undo_len() + self.history.redo_len() {
            return false;
        }
        while self.history_index() > index {
            if !self.undo() {
                return false;
            }
        }
        while self.history_index() < index {
            if !self.redo() {
                return false;
            }
        }
        true
    }

    /// 开始一次交互（如滑块拖拽）：期间多次 setter 写入合并为一条历史。
    pub fn begin_interaction(&mut self) {
        if self.interaction_before.is_none() {
            self.interaction_before = Some(self.params);
        }
    }

    /// 结束交互：参数有变化时记录一条历史。
    pub fn end_interaction(&mut self) {
        if let Some(before) = self.interaction_before.take() {
            if before != self.params {
                self.history.record(before, self.params);
            }
        }
    }

    /// 不在交互中时记录一次参数变化；交互中由 `end_interaction` 统一记录。
    fn record_change(&mut self, before: EditParams) {
        if self.interaction_before.is_none() {
            self.history.record(before, self.params);
        }
    }

    /// 撤销上一步参数变化（不重新记录历史）。
    pub fn undo(&mut self) -> bool {
        match self.history.undo(self.params) {
            Some(previous) => {
                self.params = previous;
                true
            }
            None => false,
        }
    }

    /// 重做被撤销的参数变化（不重新记录历史）。
    pub fn redo(&mut self) -> bool {
        match self.history.redo(self.params) {
            Some(next) => {
                self.params = next;
                true
            }
            None => false,
        }
    }

    pub fn set_exposure(&mut self, ev: f32) -> Result<()> {
        validate_ev(ev)?;
        let before = self.params;
        self.params.exposure_ev = ev;
        if self.params != before {
            self.record_change(before);
        }
        Ok(())
    }

    /// 设置顺时针旋转角度：非有限值返回错误；角度变化时清空裁剪区域。
    pub fn set_rotation(&mut self, degrees: f32) -> Result<()> {
        let normalized = normalize_rotation(degrees)?;
        if (normalized - self.params.rotation_degrees).abs() < 1e-6 {
            return Ok(());
        }
        let before = self.params;
        self.params.rotation_degrees = normalized;
        self.params.crop = None;
        self.params.erase = None;
        self.params.regions = [RegionLayer::default(); MAX_REGION_LAYERS];
        self.record_change(before);
        Ok(())
    }

    /// 设置裁剪矩形（按当前旋转后的尺寸校验），不合法时返回错误且不改动参数；裁剪变化时清空擦除。
    pub fn set_crop(&mut self, crop: Option<Crop>) -> Result<()> {
        match crop {
            None => {
                if self.params.crop.is_some() {
                    let before = self.params;
                    self.params.crop = None;
                    self.params.erase = None;
                    self.params.regions = [RegionLayer::default(); MAX_REGION_LAYERS];
                    self.record_change(before);
                }
                Ok(())
            }
            Some(crop) => {
                let (width, height) = self.original.dimensions();
                let (rotated_width, rotated_height) =
                    rotated_dimensions(width, height, self.params.rotation_degrees);
                validate_crop(crop, rotated_width, rotated_height)?;
                if self.params.crop != Some(crop) {
                    let before = self.params;
                    self.params.crop = Some(crop);
                    self.params.erase = None;
                    self.params.regions = [RegionLayer::default(); MAX_REGION_LAYERS];
                    self.record_change(before);
                }
                Ok(())
            }
        }
    }

    /// 设置擦除区域：`Some` 按当前渲染尺寸校验后写入；值相同不记历史。
    pub fn set_erase(&mut self, region: Option<EraseRegion>) -> std::result::Result<(), String> {
        match region {
            None => {
                if self.params.erase.is_none() {
                    return Ok(());
                }
                let before = self.params;
                self.params.erase = None;
                self.record_change(before);
                Ok(())
            }
            Some(region) => {
                let (original_width, original_height) = self.original.dimensions();
                let (rotated_width, rotated_height) = rotated_dimensions(
                    original_width,
                    original_height,
                    self.params.rotation_degrees,
                );
                let (width, height) = match self.params.crop {
                    Some(crop) => (crop.width, crop.height),
                    None => (rotated_width, rotated_height),
                };
                validate_erase_region(region, width, height)?;
                if self.params.erase == Some(region) {
                    return Ok(());
                }
                let before = self.params;
                self.params.erase = Some(region);
                self.record_change(before);
                Ok(())
            }
        }
    }

    /// 设置白平衡参数：任一非法（非有限或越界）返回错误且不改动参数。
    pub fn set_white_balance(&mut self, temperature_k: f32, tint: f32) -> Result<()> {
        validate_white_balance(temperature_k, tint)?;
        if self.params.temperature_k == temperature_k && self.params.tint == tint {
            return Ok(());
        }
        let before = self.params;
        self.params.temperature_k = temperature_k;
        self.params.tint = tint;
        self.record_change(before);
        Ok(())
    }

    /// 设置滤镜预设；预设未变化时直接返回且不记历史。
    pub fn set_filter(&mut self, preset: FilterPreset) -> Result<()> {
        if self.params.filter == preset {
            return Ok(());
        }
        let before = self.params;
        self.params.filter = preset;
        self.record_change(before);
        Ok(())
    }

    /// 由原图估算白平衡参数并写入；失败时返回错误且不改动参数。
    pub fn auto_white_balance(&mut self) -> Result<()> {
        let estimate = WhiteBalance::auto_from(&self.original)?;
        self.set_white_balance(estimate.temperature_k, estimate.tint)
    }

    /// 设置色阶参数：先校验，非法时返回错误且不改状态不记历史；值相同不记历史。
    pub fn set_levels(&mut self, levels: Levels) -> std::result::Result<(), String> {
        validate_levels(levels.black_point, levels.white_point, levels.gamma)?;
        if self.params.levels == levels {
            return Ok(());
        }
        let before = self.params;
        self.params.levels = levels;
        self.record_change(before);
        Ok(())
    }

    /// 设置曲线参数：先校验，非法时返回错误且不改状态不记历史；值相同不记历史。
    pub fn set_curve(&mut self, curve: Curve) -> std::result::Result<(), String> {
        validate_curve(curve.shadows, curve.midtones, curve.highlights)?;
        if self.params.curve == curve {
            return Ok(());
        }
        let before = self.params;
        self.params.curve = curve;
        self.record_change(before);
        Ok(())
    }

    /// 设置细节参数：先校验，非法时返回错误且不改状态不记历史；值相同不记历史。
    pub fn set_detail(&mut self, detail: Detail) -> std::result::Result<(), String> {
        validate_detail(detail.sharpen_amount, detail.denoise_strength)?;
        if self.params.detail == detail {
            return Ok(());
        }
        let before = self.params;
        self.params.detail = detail;
        self.record_change(before);
        Ok(())
    }

    /// 设置抠图参数：先校验，非法时返回错误且不改状态不记历史；值相同不记历史。
    pub fn set_cutout(&mut self, cutout: Cutout) -> std::result::Result<(), String> {
        validate_cutout(cutout.tolerance, cutout.feather)?;
        if self.params.cutout == cutout {
            return Ok(());
        }
        let before = self.params;
        self.params.cutout = cutout;
        self.record_change(before);
        Ok(())
    }

    /// 设置影调参数：先校验，非法时返回错误且不改状态不记历史；值相同不记历史。
    pub fn set_tone_mapping(&mut self, tone: ToneMapping) -> std::result::Result<(), String> {
        validate_tone(tone.shadows, tone.highlights)?;
        if self.params.tone == tone {
            return Ok(());
        }
        let before = self.params;
        self.params.tone = tone;
        self.record_change(before);
        Ok(())
    }

    /// 设置区域图层：索引越界或参数非法时返回错误且不改状态；同值不记历史。
    pub fn set_region_layer(
        &mut self,
        index: usize,
        layer: RegionLayer,
    ) -> std::result::Result<(), String> {
        if index >= MAX_REGION_LAYERS {
            return Err("区域层索引超出范围".to_string());
        }
        let (original_width, original_height) = self.original.dimensions();
        let (rotated_width, rotated_height) = rotated_dimensions(
            original_width,
            original_height,
            self.params.rotation_degrees,
        );
        let (width, height) = match self.params.crop {
            Some(crop) => (crop.width, crop.height),
            None => (rotated_width, rotated_height),
        };
        validate_region_layer(layer, width, height)?;
        if self.params.regions[index] == layer {
            return Ok(());
        }
        let before = self.params;
        self.params.regions[index] = layer;
        self.record_change(before);
        Ok(())
    }

    /// 设置肤质美颜参数：先校验，非法时返回错误且不改状态不记历史；值相同不记历史。
    pub fn set_beauty(&mut self, beauty: SkinBeauty) -> std::result::Result<(), String> {
        validate_beauty(&beauty)?;
        if self.params.beauty == beauty {
            return Ok(());
        }
        let before = self.params;
        self.params.beauty = beauty;
        self.record_change(before);
        Ok(())
    }

    /// 设置脸型五官参数：先校验，非法时返回错误且不改状态不记历史；值相同不记历史。
    pub fn set_face_shape(&mut self, shape: FaceShape) -> std::result::Result<(), String> {
        validate_face_shape(&shape)?;
        if self.params.face_shape == shape {
            return Ok(());
        }
        let before = self.params;
        self.params.face_shape = shape;
        self.record_change(before);
        Ok(())
    }

    /// 设置美体塑形参数：先校验，非法时返回错误且不改状态不记历史；值相同不记历史。
    pub fn set_body(&mut self, body: BodyShape) -> std::result::Result<(), String> {
        validate_body_shape(&body)?;
        if self.params.body == body {
            return Ok(());
        }
        let before = self.params;
        self.params.body = body;
        self.record_change(before);
        Ok(())
    }

    /// 设置妆容参数：先校验，非法时返回错误且不改状态不记历史；值相同不记历史。
    pub fn set_makeup(&mut self, makeup: Makeup) -> std::result::Result<(), String> {
        validate_makeup(&makeup)?;
        if self.params.makeup == makeup {
            return Ok(());
        }
        let before = self.params;
        self.params.makeup = makeup;
        self.record_change(before);
        Ok(())
    }

    /// 设置背景虚化参数：先校验，非法时返回错误且不改状态不记历史；值相同不记历史。
    pub fn set_background_blur(&mut self, blur: BackgroundBlur) -> std::result::Result<(), String> {
        validate_background_blur(&blur)?;
        if self.params.background_blur == blur {
            return Ok(());
        }
        let before = self.params;
        self.params.background_blur = blur;
        self.record_change(before);
        Ok(())
    }

    /// 设置参考图网格变形参数：先校验，非法时返回错误且不改状态不记历史；值相同不记历史。
    pub fn set_mesh_warp(&mut self, warp: MeshWarp) -> std::result::Result<(), String> {
        validate_mesh_warp(&warp)?;
        if self.params.mesh_warp == warp {
            return Ok(());
        }
        let before = self.params;
        self.params.mesh_warp = warp;
        self.record_change(before);
        Ok(())
    }

    /// 一次性套用配方的五项人像参数：先校验，非法时不改状态且不记历史；五项与当前一致时不记历史。
    pub fn apply_recipe(&mut self, recipe: &Recipe) -> std::result::Result<(), String> {
        recipe.validate()?;
        let unchanged = self.params.beauty == recipe.beauty
            && self.params.face_shape == recipe.face_shape
            && self.params.body == recipe.body
            && self.params.makeup == recipe.makeup
            && self.params.background_blur == recipe.background_blur;
        if unchanged {
            return Ok(());
        }
        let before = self.params;
        self.params.beauty = recipe.beauty;
        self.params.face_shape = recipe.face_shape;
        self.params.body = recipe.body;
        self.params.makeup = recipe.makeup;
        self.params.background_blur = recipe.background_blur;
        self.record_change(before);
        Ok(())
    }

    /// 清空全部区域图层；全默认时不记历史。
    pub fn clear_regions(&mut self) {
        if self.params.regions == [RegionLayer::default(); MAX_REGION_LAYERS] {
            return;
        }
        let before = self.params;
        self.params.regions = [RegionLayer::default(); MAX_REGION_LAYERS];
        self.record_change(before);
    }

    /// 由原图自动计算黑场与白场并写入；失败时返回错误且不改动参数。
    pub fn auto_levels(&mut self) -> std::result::Result<(), String> {
        let levels = Levels::auto_from(&self.original)?;
        self.set_levels(levels)
    }

    pub fn render(&self) -> ImageDocument {
        let mut rendered = self.original.clone();
        // 参数只经 set_* 校验后写入，apply 不会失败；按固定顺序渲染。
        let _ = Rotation::new(self.params.rotation_degrees).apply(&mut rendered);
        if let Some(crop) = self.params.crop {
            let _ = crop.apply(&mut rendered);
        }
        if let Some(region) = self.params.erase {
            rendered.pixels = erase_region(&rendered.pixels, region);
        }
        let _ = Exposure::new(self.params.exposure_ev).apply(&mut rendered);
        let _ = WhiteBalance::new(self.params.temperature_k, self.params.tint).apply(&mut rendered);
        if !self.params.tone.is_identity() {
            rendered.pixels = apply_tone_mapping(&rendered.pixels, &self.params.tone);
        }
        if !self.params.levels.is_identity() {
            rendered.pixels = apply_levels(&rendered.pixels, &self.params.levels);
        }
        if !self.params.curve.is_identity() {
            rendered.pixels = apply_curve(&rendered.pixels, &self.params.curve);
        }
        if self.params.filter != FilterPreset::None {
            rendered.pixels = apply_filter(&rendered.pixels, self.params.filter);
        }
        if self.params.regions.iter().any(|layer| !layer.is_identity()) {
            rendered.pixels = apply_region_layers(&rendered.pixels, &self.params.regions);
        }
        if !self.params.detail.is_identity() {
            rendered.pixels = apply_detail(&rendered.pixels, &self.params.detail);
        }
        if !self.params.beauty.is_identity() {
            let faces = if self.params.beauty.needs_faces() {
                detect_faces(&rendered.pixels).unwrap_or_default()
            } else {
                Vec::new()
            };
            rendered.pixels = apply_beauty(&rendered.pixels, &self.params.beauty, &faces);
        }
        if !self.params.makeup.is_identity() || !self.params.face_shape.is_identity() {
            // 人脸检测失败或未检测到人脸时跳过妆容与变形，不报错。
            if let Ok(faces) = detect_faces(&rendered.pixels) {
                if !faces.is_empty() {
                    if !self.params.makeup.is_identity() {
                        rendered.pixels =
                            apply_makeup(&rendered.pixels, &self.params.makeup, &faces);
                    }
                    if !self.params.face_shape.is_identity() {
                        rendered.pixels =
                            apply_face_shape(&rendered.pixels, &self.params.face_shape, &faces);
                    }
                }
            }
        }
        if !self.params.body.is_identity() {
            // 人像分割失败时跳过塑形，不报错。
            if let Ok(mask) = crate::engine::portrait::person_mask(&rendered.pixels) {
                let anchor = if self.params.body.needs_anchor() {
                    detect_faces(&rendered.pixels)
                        .ok()
                        .and_then(|faces| {
                            faces.into_iter().max_by(|a, b| {
                                (a.width * a.height)
                                    .partial_cmp(&(b.width * b.height))
                                    .unwrap_or(std::cmp::Ordering::Equal)
                            })
                        })
                        .and_then(|face| neck_anchor(&face))
                } else {
                    None
                };
                rendered.pixels =
                    apply_body_shape(&rendered.pixels, &self.params.body, &mask, anchor);
            }
        }
        if !self.params.mesh_warp.is_identity() {
            // 检测失败、未检测到人脸或关键点退化时跳过参考变形，不报错。
            if let Ok(faces) = detect_faces(&rendered.pixels) {
                if let Some(face) = faces.iter().max_by(|a, b| {
                    (a.width * a.height).total_cmp(&(b.width * b.height))
                }) {
                    if let Ok(warped) =
                        super::mesh::apply_mesh_warp(&rendered.pixels, face, &self.params.mesh_warp)
                    {
                        rendered.pixels = warped;
                    }
                }
            }
        }
        if !self.params.background_blur.is_identity() {
            // 人像分割失败时跳过虚化，不报错。
            if let Ok(mask) = crate::engine::portrait::person_mask(&rendered.pixels) {
                rendered.pixels =
                    apply_background_blur(&rendered.pixels, &self.params.background_blur, &mask);
            }
        }
        if !self.params.cutout.is_identity() {
            rendered.pixels = apply_cutout(&rendered.pixels, &self.params.cutout);
        }
        rendered
    }
}
