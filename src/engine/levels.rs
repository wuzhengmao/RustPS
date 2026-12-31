//! 色阶：黑场/白场归一化与伽马幂变换的纯函数实现，不依赖 GPUI。

use image::RgbaImage;
use serde::{Deserialize, Serialize};

use super::image::ImageDocument;

/// 黑场允许的最小值。
pub const MIN_BLACK_POINT: f32 = 0.0;
/// 黑场允许的最大值。
pub const MAX_BLACK_POINT: f32 = 254.0;
/// 白场允许的最小值。
pub const MIN_WHITE_POINT: f32 = 1.0;
/// 白场允许的最大值。
pub const MAX_WHITE_POINT: f32 = 255.0;
/// 伽马允许的最小值。
pub const MIN_GAMMA: f32 = 0.1;
/// 伽马允许的最大值。
pub const MAX_GAMMA: f32 = 10.0;

/// 色阶参数：黑场（0..=254）、白场（1..=255）与伽马（0.1..=10）。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Levels {
    pub black_point: f32,
    pub white_point: f32,
    pub gamma: f32,
}

impl Default for Levels {
    fn default() -> Self {
        Self {
            black_point: 0.0,
            white_point: 255.0,
            gamma: 1.0,
        }
    }
}

impl Levels {
    /// 校验参数后构造色阶。
    pub fn new(black_point: f32, white_point: f32, gamma: f32) -> Result<Self, String> {
        validate_levels(black_point, white_point, gamma)?;
        Ok(Self {
            black_point,
            white_point,
            gamma,
        })
    }

    /// 是否等于默认恒等参数。
    pub fn is_identity(&self) -> bool {
        *self == Self::default()
    }

    /// 按原图全部像素的 RGB 通道最小/最大值自动计算黑场与白场，伽马保持 1.0。
    pub fn auto_from(image: &ImageDocument) -> Result<Self, String> {
        let mut min_channel = u8::MAX;
        let mut max_channel = u8::MIN;
        let mut has_pixel = false;
        for pixel in image.pixels.pixels() {
            has_pixel = true;
            for channel in &pixel.0[..3] {
                min_channel = min_channel.min(*channel);
                max_channel = max_channel.max(*channel);
            }
        }
        if !has_pixel || f32::from(max_channel) - f32::from(min_channel) < 1.0 {
            return Err("无法自动计算色阶：图像对比度过低".to_string());
        }
        Self::new(
            f32::from(min_channel),
            f32::from(max_channel),
            1.0,
        )
    }
}

/// 校验色阶参数：先检查有限数，再依次检查黑场、白场、伽马范围与白场大于黑场。
pub fn validate_levels(black_point: f32, white_point: f32, gamma: f32) -> Result<(), String> {
    if !black_point.is_finite() || !white_point.is_finite() || !gamma.is_finite() {
        return Err("色阶参数必须是有限数值".to_string());
    }
    if !(MIN_BLACK_POINT..=MAX_BLACK_POINT).contains(&black_point) {
        return Err(format!(
            "黑场 {black_point} 超出允许范围 [{MIN_BLACK_POINT}, {MAX_BLACK_POINT}]"
        ));
    }
    if !(MIN_WHITE_POINT..=MAX_WHITE_POINT).contains(&white_point) {
        return Err(format!(
            "白场 {white_point} 超出允许范围 [{MIN_WHITE_POINT}, {MAX_WHITE_POINT}]"
        ));
    }
    if !(MIN_GAMMA..=MAX_GAMMA).contains(&gamma) {
        return Err(format!(
            "伽马 {gamma} 超出允许范围 [{MIN_GAMMA}, {MAX_GAMMA}]"
        ));
    }
    if white_point - black_point < 1.0 {
        return Err("白场必须大于黑场".to_string());
    }
    Ok(())
}

/// 构建 8 位通道的色阶查找表。
fn build_lut(levels: &Levels) -> [u8; 256] {
    let range = levels.white_point - levels.black_point;
    let inv_gamma = 1.0 / levels.gamma;
    let mut lut = [0u8; 256];
    for (value, slot) in lut.iter_mut().enumerate() {
        let normalized =
            ((value as f32 - levels.black_point) / range).clamp(0.0, 1.0);
        let mapped = normalized.powf(inv_gamma);
        *slot = (mapped * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    lut
}

/// 对图像逐像素应用色阶；默认参数返回逐字节相同副本，尺寸与 alpha 保持不变。
pub fn apply_levels(image: &RgbaImage, levels: &Levels) -> RgbaImage {
    if levels.is_identity() {
        return image.clone();
    }
    let lut = build_lut(levels);
    let mut output = image.clone();
    for (source, target) in image.pixels().zip(output.pixels_mut()) {
        target[0] = lut[source[0] as usize];
        target[1] = lut[source[1] as usize];
        target[2] = lut[source[2] as usize];
        target[3] = source[3];
    }
    output
}
