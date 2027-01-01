//! 背景虚化：对人像分割软蒙版之外（背景）做可分离盒式模糊，人像保持清晰。

use image::RgbaImage;
use serde::{Deserialize, Serialize};

/// 背景虚化强度的上限（范围 0..=1）。
pub const MAX_BLUR_STRENGTH: f32 = 1.0;
/// 模糊半径上限（像素），控制大图耗时。
pub const MAX_BLUR_RADIUS: u32 = 24;
/// 模糊半径相对图像最长边的比例系数。
pub const BLUR_RADIUS_SCALE: f32 = 0.02;

/// 背景虚化参数（绝对参数，不累加）。
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BackgroundBlur {
    /// 虚化强度，范围 0.0..=1.0，默认 0.0。
    pub strength: f32,
}

impl BackgroundBlur {
    /// 强度为 0 时为恒等操作。
    pub fn is_identity(&self) -> bool {
        self.strength == 0.0
    }
}

/// 校验背景虚化参数：非有限值或超出允许范围时返回中文错误消息。
pub fn validate_background_blur(blur: &BackgroundBlur) -> Result<(), String> {
    if !blur.strength.is_finite() {
        return Err("背景虚化参数必须是有限数值".to_string());
    }
    if !(0.0..=MAX_BLUR_STRENGTH).contains(&blur.strength) {
        return Err(format!("虚化强度 {} 超出允许范围 [0, 1]", blur.strength));
    }
    Ok(())
}

/// 由图像尺寸与强度计算盒式模糊半径：`0.02 × max(w, h) × strength` 四舍五入并封顶 24。
pub fn blur_radius(width: u32, height: u32, strength: f32) -> u32 {
    if !strength.is_finite() || strength <= 0.0 || width == 0 || height == 0 {
        return 0;
    }
    let s = strength.clamp(0.0, MAX_BLUR_STRENGTH);
    let radius = ((width.max(height) as f32) * BLUR_RADIUS_SCALE * s).round() as u32;
    radius.min(MAX_BLUR_RADIUS)
}

/// 对整图 RGB 做可分离盒式模糊（先水平后垂直，滑动窗口均值，窗口两端按边界截断）。
fn box_blur_rgb(image: &RgbaImage, radius: u32) -> RgbaImage {
    let (width, height) = image.dimensions();
    let w = width as usize;
    let h = height as usize;
    let r = radius as usize;
    let src = image.as_raw();
    let mut horizontal = vec![0.0_f32; w * h * 3];
    for y in 0..h {
        let row = y * w * 4;
        let mut sum = [0.0_f32; 3];
        let mut count = 0_usize;
        let first_end = r.min(w.saturating_sub(1));
        for nx in 0..=first_end {
            for c in 0..3 {
                sum[c] += f32::from(src[row + nx * 4 + c]);
            }
            count += 1;
        }
        for x in 0..w {
            let index = (y * w + x) * 3;
            for c in 0..3 {
                horizontal[index + c] = sum[c] / count as f32;
            }
            let add = x + 1 + r;
            if add < w {
                for c in 0..3 {
                    sum[c] += f32::from(src[row + add * 4 + c]);
                }
                count += 1;
            }
            let remove = x as isize - r as isize;
            if remove >= 0 {
                let remove = remove as usize;
                if remove < w {
                    for c in 0..3 {
                        sum[c] -= f32::from(src[row + remove * 4 + c]);
                    }
                    count -= 1;
                }
            }
        }
    }

    let mut out = vec![0u8; w * h * 4];
    for x in 0..w {
        let mut sum = [0.0_f32; 3];
        let mut count = 0_usize;
        let first_end = r.min(h.saturating_sub(1));
        for ny in 0..=first_end {
            let index = (ny * w + x) * 3;
            for c in 0..3 {
                sum[c] += horizontal[index + c];
            }
            count += 1;
        }
        for y in 0..h {
            let src_index = (y * w + x) * 4;
            for c in 0..3 {
                out[src_index + c] = (sum[c] / count as f32).round().clamp(0.0, 255.0) as u8;
            }
            out[src_index + 3] = src[src_index + 3];
            let add = y + 1 + r;
            if add < h {
                let index = (add * w + x) * 3;
                for c in 0..3 {
                    sum[c] += horizontal[index + c];
                }
                count += 1;
            }
            let remove = y as isize - r as isize;
            if remove >= 0 {
                let remove = remove as usize;
                if remove < h {
                    let index = (remove * w + x) * 3;
                    for c in 0..3 {
                        sum[c] -= horizontal[index + c];
                    }
                    count -= 1;
                }
            }
        }
    }
    RgbaImage::from_raw(width, height, out).unwrap_or_else(|| image.clone())
}

/// 按人像软蒙版混合前景与模糊背景：`out = src·m + blurred·(1 − m)`，alpha 保持源值。
fn blend(a: f32, b: f32, m: f32) -> f32 {
    a * m + b * (1.0 - m)
}

/// 对图像应用背景虚化：只模糊人像蒙版之外的背景，人像区域逐字节不变。
pub fn apply_background_blur(image: &RgbaImage, blur: &BackgroundBlur, mask: &[f32]) -> RgbaImage {
    if blur.is_identity() {
        return image.clone();
    }
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 || mask.is_empty() {
        return image.clone();
    }
    let expected = width as usize * height as usize;
    if mask.len() != expected {
        return image.clone();
    }
    let radius = blur_radius(width, height, blur.strength);
    if radius == 0 {
        return image.clone();
    }
    let blurred = box_blur_rgb(image, radius);
    let src = image.as_raw();
    let blurred_raw = blurred.as_raw();
    let mut out = vec![0u8; src.len()];
    for index in 0..expected {
        let m = mask[index].clamp(0.0, 1.0);
        let offset = index * 4;
        for c in 0..3 {
            let value = blend(
                f32::from(src[offset + c]),
                f32::from(blurred_raw[offset + c]),
                m,
            );
            out[offset + c] = value.round().clamp(0.0, 255.0) as u8;
        }
        out[offset + 3] = src[offset + 3];
    }
    RgbaImage::from_raw(width, height, out).unwrap_or_else(|| image.clone())
}
