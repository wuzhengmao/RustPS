use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

use super::image::ImageDocument;
use super::ImageOperation;

/// 色温允许的最小值（K）。
pub const TEMPERATURE_MIN_K: f32 = 2000.0;
/// 色温允许的最大值（K）。
pub const TEMPERATURE_MAX_K: f32 = 50000.0;
/// 中性色温（K）。
pub const TEMPERATURE_NEUTRAL_K: f32 = 6500.0;
/// 色调允许的最小值（偏绿）。
pub const TINT_MIN: f32 = -1.0;
/// 色调允许的最大值（偏洋红）。
pub const TINT_MAX: f32 = 1.0;

/// White balance: colour temperature in kelvin (6500 K is neutral) and green/magenta tint.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WhiteBalance {
    pub temperature_k: f32,
    pub tint: f32,
}

impl Default for WhiteBalance {
    fn default() -> Self {
        Self {
            temperature_k: TEMPERATURE_NEUTRAL_K,
            tint: 0.0,
        }
    }
}

impl WhiteBalance {
    pub const fn new(temperature_k: f32, tint: f32) -> Self {
        Self {
            temperature_k,
            tint,
        }
    }

    /// 根据原图均值（灰色世界假设）估算色温与色调参数。
    pub fn auto_from(document: &ImageDocument) -> Result<WhiteBalance> {
        let pixels = document.pixels.as_raw();
        if pixels.is_empty() {
            bail!("image is empty; cannot estimate white balance");
        }

        let mut sum_r = 0.0_f64;
        let mut sum_g = 0.0_f64;
        let mut sum_b = 0.0_f64;
        for pixel in pixels.chunks_exact(4) {
            sum_r += f64::from(pixel[0]);
            sum_g += f64::from(pixel[1]);
            sum_b += f64::from(pixel[2]);
        }
        let count = pixels.len() as f64 / 4.0;
        let mr = (sum_r / count) as f32;
        let mg = (sum_g / count) as f32;
        let mb = (sum_b / count) as f32;
        if mr <= 0.0 || mg <= 0.0 || mb <= 0.0 {
            bail!("image is too dark to estimate white balance");
        }

        let tr = mg / mr;
        let tb = mg / mb;
        let target_ratio = tr / tb;

        // 在 [2000, 50000] 上二分求色温，使 gains(T, 0) 的红蓝增益比逼近目标比。
        let mut lo = TEMPERATURE_MIN_K;
        let mut hi = TEMPERATURE_MAX_K;
        for _ in 0..60 {
            let mid = 0.5 * (lo + hi);
            let g = gains(mid, 0.0);
            let ratio = g[0] / g[2];
            if ratio < target_ratio {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let temperature_k = 0.5 * (lo + hi);

        // 由红通道目标增益反解色调：g_r = base_r * (1 + 0.25t) / (1 - 0.25t) = tr。
        let base_r = gains(temperature_k, 0.0)[0];
        let m = tr / base_r;
        let denom = 0.25 * (m + 1.0);
        let tint = if !m.is_finite() || denom.abs() < 1e-6 {
            if m >= 1.0 { TINT_MAX } else { TINT_MIN }
        } else {
            ((m - 1.0) / denom).clamp(TINT_MIN, TINT_MAX)
        };

        Ok(WhiteBalance::new(temperature_k, tint))
    }
}

/// 校验白平衡参数：必须有限且位于允许范围内。
pub(crate) fn validate_white_balance(temperature_k: f32, tint: f32) -> Result<()> {
    if !temperature_k.is_finite()
        || !(TEMPERATURE_MIN_K..=TEMPERATURE_MAX_K).contains(&temperature_k)
    {
        bail!(
            "white balance temperature {temperature_k} K is out of range [{TEMPERATURE_MIN_K}, {TEMPERATURE_MAX_K}]"
        );
    }
    if !tint.is_finite() || !(TINT_MIN..=TINT_MAX).contains(&tint) {
        bail!("white balance tint {tint} is out of range [{TINT_MIN}, {TINT_MAX}]");
    }
    Ok(())
}

/// 参考 Tanner Helland 黑体近似，把色温换算为 RGB（通道钳制到 0..=255）。
pub fn kelvin_rgb(kelvin: f32) -> [f32; 3] {
    let t = kelvin / 100.0;
    let r = if t <= 66.0 {
        255.0
    } else {
        329.698_73 * (t - 60.0).powf(-0.133_204_76)
    };
    let g = if t <= 66.0 {
        99.470_8 * t.ln() - 161.119_57
    } else {
        288.122_17 * (t - 60.0).powf(-0.075_514_85)
    };
    let b = if t >= 66.0 {
        255.0
    } else if t <= 19.0 {
        0.0
    } else {
        138.517_73 * (t - 10.0).ln() - 305.044_8
    };
    [
        r.clamp(0.0, 255.0),
        g.clamp(0.0, 255.0),
        b.clamp(0.0, 255.0),
    ]
}

/// 计算白平衡各通道增益 `[g_r, g_g, g_b]`，始终以绿色为 1 归一化。
pub fn gains(temperature_k: f32, tint: f32) -> [f32; 3] {
    let reference = kelvin_rgb(TEMPERATURE_NEUTRAL_K);
    let source = kelvin_rgb(temperature_k);
    let base_g = reference[1] / source[1];
    let base_r = (reference[0] / source[0]) / base_g;
    let base_b = (reference[2] / source[2]) / base_g;

    let f_r = 1.0 + 0.25 * tint;
    let f_b = f_r;
    let f_g = 1.0 - 0.25 * tint;

    [
        base_r * f_r / f_g,
        1.0,
        base_b * f_b / f_g,
    ]
}

impl ImageOperation for WhiteBalance {
    fn name(&self) -> &'static str {
        "white_balance"
    }

    fn apply(&self, image: &mut ImageDocument) -> Result<()> {
        validate_white_balance(self.temperature_k, self.tint)?;
        if self.temperature_k == TEMPERATURE_NEUTRAL_K && self.tint == 0.0 {
            return Ok(());
        }
        let channel_gains = gains(self.temperature_k, self.tint);
        for pixel in image.pixels.as_mut().chunks_exact_mut(4) {
            for (channel, gain) in pixel.iter_mut().take(3).zip(channel_gains) {
                *channel = ((f32::from(*channel) * gain).round()).clamp(0.0, 255.0) as u8;
            }
        }
        Ok(())
    }
}
