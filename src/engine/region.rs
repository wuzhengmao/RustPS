//! 区域蒙版与分层：矩形/椭圆蒙版、羽化、反选与局部曝光/白平衡调整，不依赖 GPUI。

use image::RgbaImage;
use serde::{Deserialize, Serialize};

use super::ImageOperation;
use super::exposure::Exposure;
use super::image::ImageDocument;
use super::white_balance::WhiteBalance;

/// 最多支持的区域图层数量。
pub const MAX_REGION_LAYERS: usize = 4;
/// 区域羽化允许的最大值（像素）。
pub const MAX_REGION_FEATHER: f32 = 50.0;
/// 区域曝光允许的最小值（EV）。
pub const REGION_EXPOSURE_MIN: f32 = -5.0;
/// 区域曝光允许的最大值（EV）。
pub const REGION_EXPOSURE_MAX: f32 = 5.0;
/// 区域色温允许的最小值（K）。
pub const REGION_TEMPERATURE_MIN_K: f32 = 2000.0;
/// 区域色温允许的最大值（K）。
pub const REGION_TEMPERATURE_MAX_K: f32 = 50000.0;
/// 区域色温中性值（K）。
pub const REGION_TEMPERATURE_NEUTRAL_K: f32 = 6500.0;
/// 区域色调允许的最小值。
pub const REGION_TINT_MIN: f32 = -1.0;
/// 区域色调允许的最大值。
pub const REGION_TINT_MAX: f32 = 1.0;

/// 区域蒙版形状。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RegionShape {
    #[default]
    Rect,
    Ellipse,
}

impl RegionShape {
    /// 全部可选形状（界面顺序）。
    pub const ALL: [RegionShape; 2] = [RegionShape::Rect, RegionShape::Ellipse];

    /// 稳定 id，用于参数快照与 MCP。
    pub fn id(self) -> &'static str {
        match self {
            RegionShape::Rect => "rect",
            RegionShape::Ellipse => "ellipse",
        }
    }

    /// 界面显示名。
    pub fn display_name(self) -> &'static str {
        match self {
            RegionShape::Rect => "矩形",
            RegionShape::Ellipse => "椭圆",
        }
    }

    /// 由稳定 id 解析形状。
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "rect" => Some(RegionShape::Rect),
            "ellipse" => Some(RegionShape::Ellipse),
            _ => None,
        }
    }
}

/// 区域图层参数：形状区域、羽化、反选与局部调整量。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RegionLayer {
    pub enabled: bool,
    pub shape: RegionShape,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub feather: f32,
    pub exposure_ev: f32,
    pub temperature_k: f32,
    pub tint: f32,
    pub invert: bool,
}

impl Default for RegionLayer {
    fn default() -> Self {
        Self {
            enabled: false,
            shape: RegionShape::Rect,
            x: 0,
            y: 0,
            width: 0,
            height: 0,
            feather: 0.0,
            exposure_ev: 0.0,
            temperature_k: REGION_TEMPERATURE_NEUTRAL_K,
            tint: 0.0,
            invert: false,
        }
    }
}

impl RegionLayer {
    /// 是否恒等：未启用或三个调整量均为中性。
    pub fn is_identity(&self) -> bool {
        !self.enabled
            || (self.exposure_ev == 0.0
                && self.temperature_k == REGION_TEMPERATURE_NEUTRAL_K
                && self.tint == 0.0)
    }
}

/// 校验区域图层：数值有限性与范围总是校验，几何仅在校验启用层时检查。
pub fn validate_region_layer(layer: RegionLayer, width: u32, height: u32) -> Result<(), String> {
    if !layer.feather.is_finite()
        || !layer.exposure_ev.is_finite()
        || !layer.temperature_k.is_finite()
        || !layer.tint.is_finite()
    {
        return Err("区域参数必须是有限数值".to_string());
    }
    if !(0.0..=MAX_REGION_FEATHER).contains(&layer.feather) {
        return Err(format!(
            "区域羽化 {} 超出允许范围 [0, 50]",
            layer.feather
        ));
    }
    if !(REGION_EXPOSURE_MIN..=REGION_EXPOSURE_MAX).contains(&layer.exposure_ev) {
        return Err(format!(
            "区域曝光 {} 超出允许范围 [-5, 5]",
            layer.exposure_ev
        ));
    }
    if !(REGION_TEMPERATURE_MIN_K..=REGION_TEMPERATURE_MAX_K).contains(&layer.temperature_k) {
        return Err(format!(
            "区域色温 {} 超出允许范围 [2000, 50000]",
            layer.temperature_k
        ));
    }
    if !(REGION_TINT_MIN..=REGION_TINT_MAX).contains(&layer.tint) {
        return Err(format!("区域色调 {} 超出允许范围 [-1, 1]", layer.tint));
    }
    if !layer.enabled {
        return Ok(());
    }
    if layer.width == 0 || layer.height == 0 {
        return Err("区域宽高必须大于 0".to_string());
    }
    if u64::from(layer.x) + u64::from(layer.width) > u64::from(width)
        || u64::from(layer.y) + u64::from(layer.height) > u64::from(height)
    {
        return Err("区域超出图像范围".to_string());
    }
    Ok(())
}

/// 几何合法且位于 `width × height` 图像内（64 位运算防溢出）。
fn geometry_in_bounds(layer: &RegionLayer, width: u32, height: u32) -> bool {
    layer.width > 0
        && layer.height > 0
        && u64::from(layer.x) + u64::from(layer.width) <= u64::from(width)
        && u64::from(layer.y) + u64::from(layer.height) <= u64::from(height)
}

/// 生成区域蒙版 alpha（0.0..=1.0），索引 `y * width + x`。
pub fn region_alpha(layer: &RegionLayer, width: u32, height: u32) -> Vec<f32> {
    let mut alpha = vec![0.0_f32; width as usize * height as usize];
    if width == 0 || height == 0 {
        return alpha;
    }
    let rect_x = f64::from(layer.x);
    let rect_y = f64::from(layer.y);
    let rect_w = f64::from(layer.width);
    let rect_h = f64::from(layer.height);
    let feather = f64::from(layer.feather);
    let rx = rect_w / 2.0;
    let ry = rect_h / 2.0;
    let cx = rect_x + rx;
    let cy = rect_y + ry;
    let ellipse_valid = rx > 0.0 && ry > 0.0;
    for py in 0..height {
        let py_center = f64::from(py) + 0.5;
        for px in 0..width {
            let px_center = f64::from(px) + 0.5;
            let distance = match layer.shape {
                RegionShape::Rect => (px_center - rect_x)
                    .min((rect_x + rect_w) - px_center)
                    .min(py_center - rect_y)
                    .min((rect_y + rect_h) - py_center),
                RegionShape::Ellipse => {
                    if ellipse_valid {
                        let dx = (px_center - cx) / rx;
                        let dy = (py_center - cy) / ry;
                        let radius = (dx * dx + dy * dy).sqrt();
                        (1.0 - radius) * rx.min(ry)
                    } else {
                        f64::NEG_INFINITY
                    }
                }
            };
            let mut coverage = if feather <= 0.0 {
                if distance >= 0.0 { 1.0 } else { 0.0 }
            } else {
                (distance / feather + 0.5).clamp(0.0, 1.0)
            };
            if layer.invert {
                coverage = 1.0 - coverage;
            }
            alpha[py as usize * width as usize + px as usize] = coverage as f32;
        }
    }
    alpha
}

/// 按 0→3 顺序叠加区域图层：每层对当前像素副本整体调整后按蒙版 alpha 混合。
pub fn apply_region_layers(
    image: &RgbaImage,
    layers: &[RegionLayer; MAX_REGION_LAYERS],
) -> RgbaImage {
    let (width, height) = image.dimensions();
    let mut output = image.clone();
    for layer in layers {
        if layer.is_identity() || !geometry_in_bounds(layer, width, height) {
            continue;
        }
        if !layer.feather.is_finite()
            || !layer.exposure_ev.is_finite()
            || !layer.temperature_k.is_finite()
            || !layer.tint.is_finite()
        {
            continue;
        }
        // 复用全局曝光与白平衡公式，对当前图像副本整体调整。
        let mut adjusted = ImageDocument::new(output.clone(), "region");
        if layer.exposure_ev != 0.0 {
            let _ = Exposure::new(layer.exposure_ev).apply(&mut adjusted);
        }
        if layer.temperature_k != REGION_TEMPERATURE_NEUTRAL_K || layer.tint != 0.0 {
            let _ = WhiteBalance::new(layer.temperature_k, layer.tint).apply(&mut adjusted);
        }
        let alpha = region_alpha(layer, width, height);
        let adjusted_raw = adjusted.pixels.as_raw();
        let pixels: &mut [u8] = &mut output;
        for (index, &a) in alpha.iter().enumerate() {
            if a <= 0.0 {
                continue;
            }
            let offset = index * 4;
            let src = &mut pixels[offset..offset + 4];
            if a >= 1.0 {
                src[0] = adjusted_raw[offset];
                src[1] = adjusted_raw[offset + 1];
                src[2] = adjusted_raw[offset + 2];
                continue;
            }
            for channel in 0..3 {
                let source = f32::from(src[channel]);
                let target = f32::from(adjusted_raw[offset + channel]);
                src[channel] = (source + (target - source) * a)
                    .round()
                    .clamp(0.0, 255.0) as u8;
            }
        }
    }
    output
}
