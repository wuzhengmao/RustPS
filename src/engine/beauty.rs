//! 肤质美颜：YCbCr 软皮肤蒙版 + 双边保边磨皮 + 亮度/色度分离调色。

use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

/// 肤质美颜参数（绝对参数，不累加）。
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SkinBeauty {
    /// 磨皮强度，范围 0.0..=1.0，默认 0.0。
    pub smooth: f32,
    /// 美白强度，范围 0.0..=1.0，默认 0.0。
    pub whiten: f32,
    /// 肤色（冷暖），范围 -1.0..=1.0，默认 0.0。
    pub tone: f32,
    /// 祛斑强度，范围 0.0..=1.0，默认 0.0。
    pub blemish: f32,
}

impl SkinBeauty {
    /// 四个参数均为 0 时为恒等操作。
    pub fn is_identity(&self) -> bool {
        self.smooth == 0.0 && self.whiten == 0.0 && self.tone == 0.0 && self.blemish == 0.0
    }

    /// 一键美颜预设参数。
    pub fn preset() -> Self {
        Self {
            smooth: 0.50,
            whiten: 0.30,
            tone: 0.10,
            blemish: 0.40,
        }
    }
}

/// 校验美颜参数：非有限值或超出允许范围时返回中文错误消息。
pub fn validate_beauty(beauty: &SkinBeauty) -> Result<(), String> {
    if !beauty.smooth.is_finite()
        || !beauty.whiten.is_finite()
        || !beauty.tone.is_finite()
        || !beauty.blemish.is_finite()
    {
        return Err("美颜参数必须是有限数值".to_string());
    }
    if !(0.0..=1.0).contains(&beauty.smooth) {
        return Err(format!("磨皮强度 {} 超出允许范围 [0, 1]", beauty.smooth));
    }
    if !(0.0..=1.0).contains(&beauty.whiten) {
        return Err(format!("美白强度 {} 超出允许范围 [0, 1]", beauty.whiten));
    }
    if !(-1.0..=1.0).contains(&beauty.tone) {
        return Err(format!("肤色 {} 超出允许范围 [-1, 1]", beauty.tone));
    }
    if !(0.0..=1.0).contains(&beauty.blemish) {
        return Err(format!("祛斑强度 {} 超出允许范围 [0, 1]", beauty.blemish));
    }
    Ok(())
}

/// 皮肤蒙版的 YCbCr 阈值（与 `portrait::skin_mask` 一致）。
const SKIN_Y_MIN: f32 = 60.0;
const SKIN_CB_MIN: f32 = 77.0;
const SKIN_CB_MAX: f32 = 127.0;
const SKIN_CR_MIN: f32 = 133.0;
const SKIN_CR_MAX: f32 = 173.0;
/// 肤色阈值外扩量。
const SKIN_EDGE_PAD: f32 = 10.0;
/// 肤色阈值边缘过渡宽度。
const SKIN_EDGE_RAMP: f32 = 20.0;
/// Cr−Cb 间隙过渡宽度。
const SKIN_GAP_RAMP: f32 = 12.0;
/// 蒙版羽化最小半径。
const MIN_FEATHER_RADIUS: i32 = 2;
/// 蒙版羽化最大半径。
const MAX_FEATHER_RADIUS: i32 = 24;
/// 羽化半径随短边缩放的分母。
const FEATHER_DIVISOR: u32 = 112;
/// 双边滤波空间半径。
const BILATERAL_RADIUS: i32 = 2;
/// 双边滤波值域标准差。
const BILATERAL_SIGMA: f32 = 18.0;
/// 祛斑（暗斑）局部均值窗口半径。
const BLEMISH_RADIUS: i32 = 2;
/// 祛斑判定的最小与最大暗于局部均值的幅度。
const BLEMISH_MIN_DIFF: f32 = 20.0;
const BLEMISH_MAX_DIFF: f32 = 60.0;

fn clamp_channel(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

/// RGB 转 YCbCr（BT.601 系数，与 `portrait::skin_mask` 一致）。
fn ycbcr(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let y = 0.299 * r + 0.587 * g + 0.114 * b;
    let cb = 128.0 - 0.168736 * r - 0.331264 * g + 0.5 * b;
    let cr = 128.0 + 0.5 * r - 0.418688 * g - 0.081312 * b;
    (y, cb, cr)
}

/// YCbCr 转 RGB（四舍五入并钳制到 0..=255）。
fn rgb_from_ycbcr(y: f32, cb: f32, cr: f32) -> [u8; 3] {
    let r = y + 1.402 * (cr - 128.0);
    let g = y - 0.344136 * (cb - 128.0) - 0.714136 * (cr - 128.0);
    let b = y + 1.772 * (cb - 128.0);
    [clamp_channel(r), clamp_channel(g), clamp_channel(b)]
}

/// 软皮肤权重：基础阈值外扩 ±10 线性过渡，并叠加 Cr−Cb 间隙约束；非肤色返回 0。
pub(crate) fn soft_skin_weight(r: f32, g: f32, b: f32) -> f32 {
    let (y, cb, cr) = ycbcr(r, g, b);
    let gap = cr - cb;
    if gap <= 0.0 {
        return 0.0;
    }
    let y_factor = ((y - (SKIN_Y_MIN - SKIN_EDGE_PAD)) / SKIN_EDGE_RAMP).clamp(0.0, 1.0);
    let cb_lower = ((cb - (SKIN_CB_MIN - SKIN_EDGE_PAD)) / SKIN_EDGE_RAMP).clamp(0.0, 1.0);
    let cb_upper = (((SKIN_CB_MAX + SKIN_EDGE_PAD) - cb) / SKIN_EDGE_RAMP).clamp(0.0, 1.0);
    let cr_lower = ((cr - (SKIN_CR_MIN - SKIN_EDGE_PAD)) / SKIN_EDGE_RAMP).clamp(0.0, 1.0);
    let cr_upper = (((SKIN_CR_MAX + SKIN_EDGE_PAD) - cr) / SKIN_EDGE_RAMP).clamp(0.0, 1.0);
    let gap_factor = (gap / SKIN_GAP_RAMP).clamp(0.0, 1.0);
    y_factor
        .min(cb_lower)
        .min(cb_upper)
        .min(cr_lower)
        .min(cr_upper)
        .min(gap_factor)
}

/// 蒙版羽化半径：随图片短边缩放，钳制到 2..=24，零尺寸返回 2。
pub fn feather_radius(width: u32, height: u32) -> i32 {
    if width == 0 || height == 0 {
        return MIN_FEATHER_RADIUS;
    }
    ((width.min(height) / FEATHER_DIVISOR) as i32).clamp(MIN_FEATHER_RADIUS, MAX_FEATHER_RADIUS)
}

/// 盒式羽化（二维前缀和 O(w×h)）；原始权重为 0 的非皮肤像素保持 0，确保非皮肤逐字节不变。
fn feather_mask(mask: &mut [f32], w: u32, h: u32) {
    if w == 0 || h == 0 {
        return;
    }
    let radius = feather_radius(w, h) as usize;
    let width = w as usize;
    let height = h as usize;
    let source = mask.to_vec();
    let stride = width + 1;
    let mut integral = vec![0.0_f64; stride * (height + 1)];
    for y in 0..height {
        let mut row_sum = 0.0_f64;
        let source_row = y * width;
        let row = (y + 1) * stride;
        let previous_row = y * stride;
        for x in 0..width {
            row_sum += f64::from(source[source_row + x]);
            integral[row + x + 1] = integral[previous_row + x + 1] + row_sum;
        }
    }
    for y in 0..height {
        let y0 = y.saturating_sub(radius);
        let y1 = (y + radius).min(height - 1);
        let rows = y1 - y0 + 1;
        let top = y0 * stride;
        let bottom = (y1 + 1) * stride;
        for x in 0..width {
            let index = y * width + x;
            if source[index] <= 0.0 {
                mask[index] = 0.0;
                continue;
            }
            let x0 = x.saturating_sub(radius);
            let x1 = (x + radius).min(width - 1);
            let columns = x1 - x0 + 1;
            let total = integral[bottom + x1 + 1] - integral[top + x1 + 1] - integral[bottom + x0]
                + integral[top + x0];
            mask[index] = (total / (rows * columns) as f64) as f32;
        }
    }
}

/// 对亮度做双边滤波：空间半径 2、值域 σ 18，按亮度差高斯加权以保住边缘。
fn bilateral_luma(luma: &[f32], width: usize, height: usize, x: usize, y: usize) -> f32 {
    let center = luma[y * width + x];
    let max_x = width as i32 - 1;
    let max_y = height as i32 - 1;
    let mut sum = 0.0_f32;
    let mut total = 0.0_f32;
    let two_sigma_sq = 2.0 * BILATERAL_SIGMA * BILATERAL_SIGMA;
    for ny in (y as i32 - BILATERAL_RADIUS).max(0)..=(y as i32 + BILATERAL_RADIUS).min(max_y) {
        for nx in (x as i32 - BILATERAL_RADIUS).max(0)..=(x as i32 + BILATERAL_RADIUS).min(max_x) {
            let value = luma[ny as usize * width + nx as usize];
            let delta = value - center;
            let weight = (-(delta * delta) / two_sigma_sq).exp();
            sum += value * weight;
            total += weight;
        }
    }
    if total > 0.0 { sum / total } else { center }
}

/// 对图像按软皮肤蒙版应用美颜：顺序为磨皮 → 祛斑 → 美白 → 肤色。
pub fn apply_beauty(image: &RgbaImage, beauty: &SkinBeauty) -> RgbaImage {
    if beauty.is_identity() {
        return image.clone();
    }
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return image.clone();
    }
    let w = width as usize;
    let h = height as usize;
    let mut mask = vec![0.0_f32; w * h];
    for (x, y, pixel) in image.enumerate_pixels() {
        mask[y as usize * width as usize + x as usize] = soft_skin_weight(
            f32::from(pixel[0]),
            f32::from(pixel[1]),
            f32::from(pixel[2]),
        );
    }
    feather_mask(&mut mask, width, height);

    let mut current = image.clone();
    if beauty.smooth > 0.0 {
        current = apply_smooth(&current, &mask, width, height, beauty.smooth);
    }
    if beauty.blemish > 0.0 {
        current = apply_blemish(&current, &mask, width, height, beauty.blemish);
    }
    if beauty.whiten > 0.0 {
        current = apply_whiten(&current, &mask, width, height, beauty.whiten);
    }
    if beauty.tone != 0.0 {
        current = apply_tone(&current, &mask, width, height, beauty.tone);
    }
    current
}

/// 磨皮：亮度双边滤波结果按 `蒙版 × smooth` 混合回原亮度，色度保持不变。
fn apply_smooth(
    image: &RgbaImage,
    mask: &[f32],
    width: u32,
    height: u32,
    smooth: f32,
) -> RgbaImage {
    let mut out = image.clone();
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 {
        return out;
    }
    let mut luma = vec![0.0_f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let pixel = image.get_pixel(x as u32, y as u32).0;
            let (l, _, _) = ycbcr(
                f32::from(pixel[0]),
                f32::from(pixel[1]),
                f32::from(pixel[2]),
            );
            luma[y * w + x] = l;
        }
    }
    for y in 0..h {
        for x in 0..w {
            let index = y * w + x;
            let weight = mask[index];
            if weight <= 0.0 {
                continue;
            }
            let pixel = image.get_pixel(x as u32, y as u32).0;
            let (l, cb, cr) = ycbcr(
                f32::from(pixel[0]),
                f32::from(pixel[1]),
                f32::from(pixel[2]),
            );
            let smoothed = bilateral_luma(&luma, w, h, x, y);
            let mix = (weight * smooth).clamp(0.0, 1.0);
            let new_l = l + (smoothed - l) * mix;
            let rgb = rgb_from_ycbcr(new_l, cb, cr);
            out.put_pixel(x as u32, y as u32, Rgba([rgb[0], rgb[1], rgb[2], pixel[3]]));
        }
    }
    out
}

/// 祛斑：仅当像素亮度低于局部 5×5 均值 20~60（小暗斑）时，按 `blemish × 权重` 向局部均值混合。
fn apply_blemish(
    image: &RgbaImage,
    mask: &[f32],
    width: u32,
    height: u32,
    blemish: f32,
) -> RgbaImage {
    let mut out = image.clone();
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 {
        return out;
    }
    let max_x = w as i32 - 1;
    let max_y = h as i32 - 1;
    for y in 0..h {
        for x in 0..w {
            let index = y * w + x;
            let weight = mask[index];
            if weight <= 0.0 {
                continue;
            }
            let pixel = image.get_pixel(x as u32, y as u32).0;
            let (l, cb, cr) = ycbcr(
                f32::from(pixel[0]),
                f32::from(pixel[1]),
                f32::from(pixel[2]),
            );
            let mut sum_l = 0.0_f32;
            let mut sum_cb = 0.0_f32;
            let mut sum_cr = 0.0_f32;
            let mut count = 0.0_f32;
            for ny in (y as i32 - BLEMISH_RADIUS).max(0)..=(y as i32 + BLEMISH_RADIUS).min(max_y) {
                for nx in
                    (x as i32 - BLEMISH_RADIUS).max(0)..=(x as i32 + BLEMISH_RADIUS).min(max_x)
                {
                    let neighbor = image.get_pixel(nx as u32, ny as u32).0;
                    let (nl, ncb, ncr) = ycbcr(
                        f32::from(neighbor[0]),
                        f32::from(neighbor[1]),
                        f32::from(neighbor[2]),
                    );
                    sum_l += nl;
                    sum_cb += ncb;
                    sum_cr += ncr;
                    count += 1.0;
                }
            }
            let mean_l = sum_l / count;
            let diff = mean_l - l;
            if diff > BLEMISH_MIN_DIFF && diff <= BLEMISH_MAX_DIFF {
                let mix = (blemish * weight).clamp(0.0, 1.0);
                let new_l = l + (mean_l - l) * mix;
                let new_cb = cb + (sum_cb / count - cb) * mix;
                let new_cr = cr + (sum_cr / count - cr) * mix;
                let rgb = rgb_from_ycbcr(new_l, new_cb, new_cr);
                out.put_pixel(x as u32, y as u32, Rgba([rgb[0], rgb[1], rgb[2], pixel[3]]));
            }
        }
    }
    out
}

/// 美白：`Y' = Y + (255 − Y) × 强度 × 0.5`，Cb/Cr 按 `Y'/Y` 等比缩放以保持色相关系。
fn apply_whiten(
    image: &RgbaImage,
    mask: &[f32],
    width: u32,
    height: u32,
    whiten: f32,
) -> RgbaImage {
    let mut out = image.clone();
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 {
        return out;
    }
    for y in 0..h {
        for x in 0..w {
            let index = y * w + x;
            let weight = mask[index];
            if weight <= 0.0 {
                continue;
            }
            let pixel = image.get_pixel(x as u32, y as u32).0;
            let (l, cb, cr) = ycbcr(
                f32::from(pixel[0]),
                f32::from(pixel[1]),
                f32::from(pixel[2]),
            );
            let factor = (whiten * weight).clamp(0.0, 1.0);
            let new_l = l + (255.0 - l) * factor * 0.5;
            let (new_cb, new_cr) = if l > 1e-6 {
                let scale = new_l / l;
                (128.0 + (cb - 128.0) * scale, 128.0 + (cr - 128.0) * scale)
            } else {
                (cb, cr)
            };
            let rgb = rgb_from_ycbcr(new_l, new_cb, new_cr);
            out.put_pixel(x as u32, y as u32, Rgba([rgb[0], rgb[1], rgb[2], pixel[3]]));
        }
    }
    out
}

/// 肤色：只改色度——tone > 0 时 Cr 增大、Cb 减小（暖），tone < 0 反向，幅值约 `tone × 6`。
fn apply_tone(image: &RgbaImage, mask: &[f32], width: u32, height: u32, tone: f32) -> RgbaImage {
    let mut out = image.clone();
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 {
        return out;
    }
    for y in 0..h {
        for x in 0..w {
            let index = y * w + x;
            let weight = mask[index];
            if weight <= 0.0 {
                continue;
            }
            let pixel = image.get_pixel(x as u32, y as u32).0;
            let (l, cb, cr) = ycbcr(
                f32::from(pixel[0]),
                f32::from(pixel[1]),
                f32::from(pixel[2]),
            );
            let shift = tone * weight * 6.0;
            let new_cb = cb - shift;
            let new_cr = cr + shift;
            let rgb = rgb_from_ycbcr(l, new_cb, new_cr);
            out.put_pixel(x as u32, y as u32, Rgba([rgb[0], rgb[1], rgb[2], pixel[3]]));
        }
    }
    out
}
