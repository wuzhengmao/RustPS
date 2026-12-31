//! 曲线：三点锚点线性插值查找表的纯函数实现，不依赖 GPUI。

use image::RgbaImage;
use serde::{Deserialize, Serialize};

/// 暗部锚点的默认输出值。
pub const DEFAULT_SHADOWS: f32 = 64.0;
/// 中间调锚点的默认输出值。
pub const DEFAULT_MIDTONES: f32 = 128.0;
/// 高光锚点的默认输出值。
pub const DEFAULT_HIGHLIGHTS: f32 = 192.0;
/// 曲线输出允许的最小值。
pub const MIN_CURVE_VALUE: f32 = 0.0;
/// 曲线输出允许的最大值。
pub const MAX_CURVE_VALUE: f32 = 255.0;

/// 曲线参数：暗部（输入 64）、中间调（输入 128）、高光（输入 192）的输出值。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Curve {
    pub shadows: f32,
    pub midtones: f32,
    pub highlights: f32,
}

impl Default for Curve {
    fn default() -> Self {
        Self {
            shadows: DEFAULT_SHADOWS,
            midtones: DEFAULT_MIDTONES,
            highlights: DEFAULT_HIGHLIGHTS,
        }
    }
}

impl Curve {
    /// 校验参数后构造曲线。
    pub fn new(shadows: f32, midtones: f32, highlights: f32) -> Result<Self, String> {
        validate_curve(shadows, midtones, highlights)?;
        Ok(Self {
            shadows,
            midtones,
            highlights,
        })
    }

    /// 是否等于默认恒等参数。
    pub fn is_identity(&self) -> bool {
        *self == Self::default()
    }
}

/// 校验曲线参数：先检查有限数，再依次检查暗部、中间调、高光范围。
pub fn validate_curve(shadows: f32, midtones: f32, highlights: f32) -> Result<(), String> {
    if !shadows.is_finite() || !midtones.is_finite() || !highlights.is_finite() {
        return Err("曲线参数必须是有限数值".to_string());
    }
    if !(MIN_CURVE_VALUE..=MAX_CURVE_VALUE).contains(&shadows) {
        return Err(format!(
            "暗部点 {shadows} 超出允许范围 [{MIN_CURVE_VALUE}, {MAX_CURVE_VALUE}]"
        ));
    }
    if !(MIN_CURVE_VALUE..=MAX_CURVE_VALUE).contains(&midtones) {
        return Err(format!(
            "中间调点 {midtones} 超出允许范围 [{MIN_CURVE_VALUE}, {MAX_CURVE_VALUE}]"
        ));
    }
    if !(MIN_CURVE_VALUE..=MAX_CURVE_VALUE).contains(&highlights) {
        return Err(format!(
            "高光点 {highlights} 超出允许范围 [{MIN_CURVE_VALUE}, {MAX_CURVE_VALUE}]"
        ));
    }
    Ok(())
}

/// 构建 8 位通道的曲线查找表：五个锚点间分段线性插值并四舍五入。
pub fn build_curve_lut(curve: &Curve) -> [u8; 256] {
    let anchors: [(f32, f32); 5] = [
        (0.0, 0.0),
        (64.0, curve.shadows),
        (128.0, curve.midtones),
        (192.0, curve.highlights),
        (255.0, 255.0),
    ];
    let mut lut = [0u8; 256];
    for (x, slot) in lut.iter_mut().enumerate() {
        let xf = x as f32;
        let mut y = 0.0;
        for pair in anchors.windows(2) {
            let (x0, y0) = pair[0];
            let (x1, y1) = pair[1];
            if x0 <= xf && xf <= x1 {
                y = y0 + (y1 - y0) * (xf - x0) / (x1 - x0);
                break;
            }
        }
        *slot = y.round().clamp(0.0, 255.0) as u8;
    }
    lut
}

/// 对图像逐像素应用曲线；默认参数返回逐字节相同副本，尺寸与 alpha 保持不变。
pub fn apply_curve(image: &RgbaImage, curve: &Curve) -> RgbaImage {
    if curve.is_identity() {
        return image.clone();
    }
    let lut = build_curve_lut(curve);
    let mut output = image.clone();
    for (source, target) in image.pixels().zip(output.pixels_mut()) {
        target[0] = lut[source[0] as usize];
        target[1] = lut[source[1] as usize];
        target[2] = lut[source[2] as usize];
        target[3] = source[3];
    }
    output
}
