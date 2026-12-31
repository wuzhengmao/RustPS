//! 色调映射（阴影/高光）：按亮度权重提亮/压暗阴影与高光，保持色相与 alpha，不依赖 GPUI。

use image::RgbaImage;
use serde::{Deserialize, Serialize};

/// 影调参数允许的最小值。
pub const TONE_MIN: f32 = -1.0;
/// 影调参数允许的最大值。
pub const TONE_MAX: f32 = 1.0;
/// 影调滑块步进。
pub const TONE_STEP: f32 = 0.05;

/// 影调参数：阴影与高光权重，范围均为 -1.0..=1.0，默认 0.0。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToneMapping {
    pub shadows: f32,
    pub highlights: f32,
}

impl Default for ToneMapping {
    fn default() -> Self {
        Self {
            shadows: 0.0,
            highlights: 0.0,
        }
    }
}

impl ToneMapping {
    /// 校验参数后构造影调映射。
    pub fn new(shadows: f32, highlights: f32) -> Result<Self, String> {
        validate_tone(shadows, highlights)?;
        Ok(Self {
            shadows,
            highlights,
        })
    }

    /// 是否恒等（阴影与高光均为 0.0）。
    pub fn is_identity(&self) -> bool {
        self.shadows == 0.0 && self.highlights == 0.0
    }
}

/// 校验影调参数：先检查有限数，再依次检查阴影与高光范围。
pub fn validate_tone(shadows: f32, highlights: f32) -> Result<(), String> {
    if !shadows.is_finite() || !highlights.is_finite() {
        return Err("影调参数必须是有限数值".to_string());
    }
    if !(TONE_MIN..=TONE_MAX).contains(&shadows) {
        return Err(format!("阴影 {shadows} 超出允许范围 [-1, 1]"));
    }
    if !(TONE_MIN..=TONE_MAX).contains(&highlights) {
        return Err(format!("高光 {highlights} 超出允许范围 [-1, 1]"));
    }
    Ok(())
}

/// 对图像逐像素应用影调映射：按亮度两段调整并按比例缩放通道，alpha 与尺寸保持不变。
pub fn apply_tone_mapping(image: &RgbaImage, tone: &ToneMapping) -> RgbaImage {
    if tone.is_identity() {
        return image.clone();
    }
    let mut output = image.clone();
    for (source, target) in image.pixels().zip(output.pixels_mut()) {
        let r = f32::from(source[0]) / 255.0;
        let g = f32::from(source[1]) / 255.0;
        let b = f32::from(source[2]) / 255.0;
        let y = 0.299 * r + 0.587 * g + 0.114 * b;
        let y1 = (y + tone.shadows * 0.5 * (1.0 - y) * (1.0 - y)).clamp(0.0, 1.0);
        let y2 = (y1 + tone.highlights * 0.5 * y1 * y1).clamp(0.0, 1.0);
        let (r_out, g_out, b_out) = if y > 0.0 {
            let scale = y2 / y;
            (
                (r * scale).clamp(0.0, 1.0),
                (g * scale).clamp(0.0, 1.0),
                (b * scale).clamp(0.0, 1.0),
            )
        } else {
            (y2, y2, y2)
        };
        target[0] = (r_out * 255.0).round().clamp(0.0, 255.0) as u8;
        target[1] = (g_out * 255.0).round().clamp(0.0, 255.0) as u8;
        target[2] = (b_out * 255.0).round().clamp(0.0, 255.0) as u8;
        target[3] = source[3];
    }
    output
}
