//! 细节（降噪与锐化）：3×3 邻域均值降噪与 USM 锐化的纯函数实现，不依赖 GPUI。

use image::RgbaImage;
use serde::{Deserialize, Serialize};

/// 锐化强度允许的最大值。
pub const MAX_SHARPEN_AMOUNT: f32 = 3.0;
/// 降噪强度允许的最大值。
pub const MAX_DENOISE_STRENGTH: f32 = 1.0;

/// 细节参数：锐化强度（0..=3）与降噪强度（0..=1）。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Detail {
    pub sharpen_amount: f32,
    pub denoise_strength: f32,
}

impl Default for Detail {
    fn default() -> Self {
        Self {
            sharpen_amount: 0.0,
            denoise_strength: 0.0,
        }
    }
}

impl Detail {
    /// 校验参数后构造细节参数。
    pub fn new(sharpen_amount: f32, denoise_strength: f32) -> Result<Self, String> {
        validate_detail(sharpen_amount, denoise_strength)?;
        Ok(Self {
            sharpen_amount,
            denoise_strength,
        })
    }

    /// 是否等于默认恒等参数。
    pub fn is_identity(&self) -> bool {
        *self == Self::default()
    }
}

/// 校验细节参数：先检查有限数，再依次检查锐化与降噪范围。
pub fn validate_detail(sharpen_amount: f32, denoise_strength: f32) -> Result<(), String> {
    if !sharpen_amount.is_finite() || !denoise_strength.is_finite() {
        return Err("细节参数必须是有限数值".to_string());
    }
    if !(0.0..=MAX_SHARPEN_AMOUNT).contains(&sharpen_amount) {
        return Err(format!(
            "锐化强度 {sharpen_amount} 超出允许范围 [0, {MAX_SHARPEN_AMOUNT}]"
        ));
    }
    if !(0.0..=MAX_DENOISE_STRENGTH).contains(&denoise_strength) {
        return Err(format!(
            "降噪强度 {denoise_strength} 超出允许范围 [0, {MAX_DENOISE_STRENGTH}]"
        ));
    }
    Ok(())
}

/// 计算像素 (x, y) 指定通道的 3×3 邻域均值（坐标钳制到图像边缘，f32 精度）。
fn neighborhood_mean(image: &RgbaImage, x: u32, y: u32, channel: usize) -> f32 {
    let width = image.width();
    let height = image.height();
    if width == 0 || height == 0 {
        return 0.0;
    }
    let max_x = width as i64 - 1;
    let max_y = height as i64 - 1;
    let mut sum = 0u32;
    for dy in -1i64..=1 {
        for dx in -1i64..=1 {
            let sx = (x as i64 + dx).clamp(0, max_x) as u32;
            let sy = (y as i64 + dy).clamp(0, max_y) as u32;
            sum += u32::from(image.get_pixel(sx, sy)[channel]);
        }
    }
    sum as f32 / 9.0
}

fn clamp_channel(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

/// 按 3×3 邻域均值计算降噪图；alpha 原样保留。
fn denoise(image: &RgbaImage, strength: f32) -> RgbaImage {
    let mut output = image.clone();
    for (x, y, pixel) in output.enumerate_pixels_mut() {
        for channel in 0..3 {
            let value = f32::from(pixel[channel]);
            let mean = neighborhood_mean(image, x, y, channel);
            pixel[channel] = clamp_channel(value + (mean - value) * strength);
        }
    }
    output
}

/// 基于 3×3 邻域均值做 USM 锐化；alpha 原样保留。
fn sharpen(image: &RgbaImage, amount: f32) -> RgbaImage {
    let mut output = image.clone();
    for (x, y, pixel) in output.enumerate_pixels_mut() {
        for channel in 0..3 {
            let value = f32::from(pixel[channel]);
            let mean = neighborhood_mean(image, x, y, channel);
            pixel[channel] = clamp_channel(value + amount * (value - mean));
        }
    }
    output
}

/// 对图像先降噪后锐化；默认参数返回逐字节相同副本，尺寸与 alpha 保持不变。
pub fn apply_detail(image: &RgbaImage, detail: &Detail) -> RgbaImage {
    if detail.is_identity() {
        return image.clone();
    }
    let denoised = if detail.denoise_strength > 0.0 {
        denoise(image, detail.denoise_strength)
    } else {
        image.clone()
    };
    if detail.sharpen_amount > 0.0 {
        sharpen(&denoised, detail.sharpen_amount)
    } else {
        denoised
    }
}
