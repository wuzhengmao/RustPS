use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

use super::image::ImageDocument;
use super::ImageOperation;

/// 曝光值允许的最小值（EV）。
pub(crate) const MIN_EV: f32 = -5.0;
/// 曝光值允许的最大值（EV）。
pub(crate) const MAX_EV: f32 = 5.0;

/// Exposure compensation in stops (EV): positive brightens, negative darkens.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Exposure {
    pub ev: f32,
}

impl Exposure {
    pub const fn new(ev: f32) -> Self {
        Self { ev }
    }
}

/// 校验曝光值有限且位于 `[-5.0, 5.0]` 内。
pub(crate) fn validate_ev(ev: f32) -> Result<()> {
    if !ev.is_finite() || !(MIN_EV..=MAX_EV).contains(&ev) {
        bail!("exposure {ev} EV is out of range [{MIN_EV}, {MAX_EV}]");
    }
    Ok(())
}

/// sRGB 8 位通道值（0.0..=1.0）解码为线性光。
fn srgb_to_linear(value: f64) -> f64 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

/// 线性光（0.0..=1.0）编码回 sRGB。
fn linear_to_srgb(value: f64) -> f64 {
    if value <= 0.0031308 {
        12.92 * value
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    }
}

/// 构建曝光查找表：sRGB 8 位 → 线性光 × 2^ev → 钳制 → sRGB 8 位。
fn build_lut(ev: f32) -> [u8; 256] {
    let gain = 2.0_f64.powf(f64::from(ev));
    let mut lut = [0u8; 256];
    for (encoded, slot) in lut.iter_mut().enumerate() {
        let linear = srgb_to_linear(encoded as f64 / 255.0) * gain;
        let clamped = linear.clamp(0.0, 1.0);
        let srgb = linear_to_srgb(clamped).clamp(0.0, 1.0);
        *slot = (srgb * 255.0).round() as u8;
    }
    lut
}

impl ImageOperation for Exposure {
    fn name(&self) -> &'static str {
        "exposure"
    }

    fn apply(&self, image: &mut ImageDocument) -> Result<()> {
        validate_ev(self.ev)?;
        if self.ev == 0.0 {
            return Ok(());
        }
        let lut = build_lut(self.ev);
        for pixel in image.pixels.as_mut().chunks_exact_mut(4) {
            pixel[0] = lut[pixel[0] as usize];
            pixel[1] = lut[pixel[1] as usize];
            pixel[2] = lut[pixel[2] as usize];
        }
        Ok(())
    }
}
