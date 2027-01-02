//! 肤质美颜：YCbCr 软皮肤蒙版 + 双边保边磨皮 + 亮度/色度分离调色。

use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

use super::face::Face;

/// 一键美颜预设：黑眼圈强度。
pub const PRESET_DARK_CIRCLES: f32 = 0.35;
/// 一键美颜预设：法令纹强度。
pub const PRESET_NASOLABIAL: f32 = 0.30;
/// 一键美颜预设：颈纹强度。
pub const PRESET_NECK_LINES: f32 = 0.25;
/// 一键美颜预设：肤色均匀强度。
pub const PRESET_EVEN_TONE: f32 = 0.30;
/// 一键美颜预设：油光控制强度。
pub const PRESET_OIL_CONTROL: f32 = 0.25;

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
    /// 黑眼圈强度，范围 0.0..=1.0，默认 0.0：双眼下方椭圆内偏暗皮肤提亮。
    pub dark_circles: f32,
    /// 法令纹强度，范围 0.0..=1.0，默认 0.0：鼻尖至左右嘴角连线中点椭圆内偏暗皮肤提亮。
    pub nasolabial: f32,
    /// 颈纹强度，范围 0.0..=1.0，默认 0.0：下巴下方颈部椭圆内偏暗皮肤提亮。
    pub neck_lines: f32,
    /// 肤色均匀强度，范围 0.0..=1.0，默认 0.0：全图皮肤蒙版加权平均色度向均值混合。
    pub even_tone: f32,
    /// 油光控制强度，范围 0.0..=1.0，默认 0.0：高亮度皮肤压暗。
    pub oil_control: f32,
}

impl SkinBeauty {
    /// 九个参数均为 0 时为恒等操作。
    pub fn is_identity(&self) -> bool {
        self.smooth == 0.0
            && self.whiten == 0.0
            && self.tone == 0.0
            && self.blemish == 0.0
            && self.dark_circles == 0.0
            && self.nasolabial == 0.0
            && self.neck_lines == 0.0
            && self.even_tone == 0.0
            && self.oil_control == 0.0
    }

    /// 黑眼圈/法令纹/颈纹任一非 0 时需要人脸关键点。
    pub fn needs_faces(&self) -> bool {
        self.dark_circles != 0.0 || self.nasolabial != 0.0 || self.neck_lines != 0.0
    }

    /// 一键美颜预设参数。
    pub fn preset() -> Self {
        Self {
            smooth: 0.50,
            whiten: 0.30,
            tone: 0.10,
            blemish: 0.40,
            dark_circles: PRESET_DARK_CIRCLES,
            nasolabial: PRESET_NASOLABIAL,
            neck_lines: PRESET_NECK_LINES,
            even_tone: PRESET_EVEN_TONE,
            oil_control: PRESET_OIL_CONTROL,
        }
    }
}

/// 校验美颜参数：非有限值或超出允许范围时返回中文错误消息。
pub fn validate_beauty(beauty: &SkinBeauty) -> Result<(), String> {
    if !beauty.smooth.is_finite()
        || !beauty.whiten.is_finite()
        || !beauty.tone.is_finite()
        || !beauty.blemish.is_finite()
        || !beauty.dark_circles.is_finite()
        || !beauty.nasolabial.is_finite()
        || !beauty.neck_lines.is_finite()
        || !beauty.even_tone.is_finite()
        || !beauty.oil_control.is_finite()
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
    if !(0.0..=1.0).contains(&beauty.dark_circles) {
        return Err(format!(
            "黑眼圈强度 {} 超出允许范围 [0, 1]",
            beauty.dark_circles
        ));
    }
    if !(0.0..=1.0).contains(&beauty.nasolabial) {
        return Err(format!(
            "法令纹强度 {} 超出允许范围 [0, 1]",
            beauty.nasolabial
        ));
    }
    if !(0.0..=1.0).contains(&beauty.neck_lines) {
        return Err(format!(
            "颈纹强度 {} 超出允许范围 [0, 1]",
            beauty.neck_lines
        ));
    }
    if !(0.0..=1.0).contains(&beauty.even_tone) {
        return Err(format!(
            "肤色均匀强度 {} 超出允许范围 [0, 1]",
            beauty.even_tone
        ));
    }
    if !(0.0..=1.0).contains(&beauty.oil_control) {
        return Err(format!(
            "油光控制强度 {} 超出允许范围 [0, 1]",
            beauty.oil_control
        ));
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
/// 皮肤细节暗区门控下界（亮度不高于该值取满权重）。
pub const DETAIL_DARK_LOW: f32 = 70.0;
/// 皮肤细节暗区门控上界（亮度不低于该值不生效）。
pub const DETAIL_DARK_HIGH: f32 = 170.0;
/// 黑眼圈椭圆中心相对眼睛的纵向偏移（按眼距缩放）。
pub const DARK_CIRCLE_OFFSET_Y: f32 = 0.25;
/// 黑眼圈椭圆横向半径（按眼距缩放）。
pub const DARK_CIRCLE_RX: f32 = 0.30;
/// 黑眼圈椭圆纵向半径（按眼距缩放）。
pub const DARK_CIRCLE_RY: f32 = 0.14;
/// 黑眼圈提亮幅度系数。
pub const DARK_CIRCLE_FACTOR: f32 = 0.35;
/// 法令纹椭圆横向半径（按眼距缩放）。
pub const NASOLABIAL_RX: f32 = 0.18;
/// 法令纹椭圆纵向半径（按眼距缩放）。
pub const NASOLABIAL_RY: f32 = 0.24;
/// 法令纹提亮幅度系数。
pub const NASOLABIAL_FACTOR: f32 = 0.30;
/// 颈纹椭圆中心横向位置（按人脸框宽度归一化）。
pub const NECK_LINES_CENTER_X: f32 = 0.50;
/// 颈纹椭圆中心纵向位置（按人脸框高度归一化）。
pub const NECK_LINES_CENTER_Y: f32 = 1.25;
/// 颈纹椭圆横向半径（按人脸框宽度归一化）。
pub const NECK_LINES_RX: f32 = 0.42;
/// 颈纹椭圆纵向半径（按人脸框高度归一化）。
pub const NECK_LINES_RY: f32 = 0.18;
/// 颈纹提亮幅度系数。
pub const NECK_LINES_FACTOR: f32 = 0.25;
/// 肤色均匀色度混合系数。
pub const EVEN_TONE_FACTOR: f32 = 0.50;
/// 油光控制亮度阈值。
pub const OIL_THRESHOLD: f32 = 190.0;
/// 油光控制压暗幅度系数。
pub const OIL_FACTOR: f32 = 0.60;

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

/// 对图像按软皮肤蒙版应用美颜：顺序为磨皮 → 祛斑 → 美白 → 肤色 →
/// 黑眼圈 → 法令纹 → 颈纹 → 肤色均匀 → 油光控制。
pub fn apply_beauty(image: &RgbaImage, beauty: &SkinBeauty, faces: &[Face]) -> RgbaImage {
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
    if !faces.is_empty()
        && (beauty.dark_circles > 0.0 || beauty.nasolabial > 0.0 || beauty.neck_lines > 0.0)
    {
        let geometries: Vec<DetailEllipses> =
            faces.iter().map(DetailEllipses::from_face).collect();
        if beauty.dark_circles > 0.0 {
            current = apply_detail_lighten(
                &current,
                &mask,
                width,
                height,
                beauty.dark_circles,
                DARK_CIRCLE_FACTOR,
                &geometries,
                |geometry, px, py| {
                    max_ellipse_weight(px, py, &geometry.dark_circles)
                },
            );
        }
        if beauty.nasolabial > 0.0 {
            current = apply_detail_lighten(
                &current,
                &mask,
                width,
                height,
                beauty.nasolabial,
                NASOLABIAL_FACTOR,
                &geometries,
                |geometry, px, py| {
                    max_ellipse_weight(px, py, &geometry.nasolabial)
                },
            );
        }
        if beauty.neck_lines > 0.0 {
            current = apply_detail_lighten(
                &current,
                &mask,
                width,
                height,
                beauty.neck_lines,
                NECK_LINES_FACTOR,
                &geometries,
                |geometry, px, py| {
                    max_ellipse_weight(px, py, &geometry.neck_lines)
                },
            );
        }
    }
    if beauty.even_tone > 0.0 {
        current = apply_even_tone(&current, &mask, width, height, beauty.even_tone);
    }
    if beauty.oil_control > 0.0 {
        current = apply_oil_control(&current, &mask, width, height, beauty.oil_control);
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

/// 衰减基元：`(1 − v)²`（`v < 1`），否则 0；`v` 为归一化半径平方。
fn falloff(v: f32) -> f32 {
    if v < 1.0 {
        let remaining = 1.0 - v;
        remaining * remaining
    } else {
        0.0
    }
}

/// 椭圆权重：`[cx, cy, rx, ry]` 定义的椭圆在当前像素处的软权重。
fn ellipse_weight(px: f32, py: f32, ellipse: [f32; 4]) -> f32 {
    let [cx, cy, rx, ry] = ellipse;
    if rx <= 0.0 || ry <= 0.0 {
        return 0.0;
    }
    let dx = (px - cx) / rx;
    let dy = (py - cy) / ry;
    falloff(dx * dx + dy * dy)
}

/// 同一张人脸一组椭圆的取最大权重。
fn max_ellipse_weight(px: f32, py: f32, ellipses: &[[f32; 4]]) -> f32 {
    let mut best = 0.0_f32;
    for &ellipse in ellipses {
        best = best.max(ellipse_weight(px, py, ellipse));
    }
    best
}

/// 单张人脸的三类皮肤细节椭圆几何（每个椭圆为 `[cx, cy, rx, ry]`）。
struct DetailEllipses {
    dark_circles: [[f32; 4]; 2],
    nasolabial: [[f32; 4]; 2],
    neck_lines: [[f32; 4]; 1],
}

impl DetailEllipses {
    fn from_face(face: &Face) -> Self {
        let [eye_a, eye_b, nose, mouth_a, mouth_b] = face.landmarks;
        let d = ((eye_a[0] - eye_b[0]).powi(2) + (eye_a[1] - eye_b[1]).powi(2)).sqrt();
        let eye_ellipse = |eye: [f32; 2]| {
            [
                eye[0],
                eye[1] + DARK_CIRCLE_OFFSET_Y * d,
                DARK_CIRCLE_RX * d,
                DARK_CIRCLE_RY * d,
            ]
        };
        let fold_ellipse = |mouth: [f32; 2]| {
            [
                (nose[0] + mouth[0]) * 0.5,
                (nose[1] + mouth[1]) * 0.5,
                NASOLABIAL_RX * d,
                NASOLABIAL_RY * d,
            ]
        };
        Self {
            dark_circles: [eye_ellipse(eye_a), eye_ellipse(eye_b)],
            nasolabial: [fold_ellipse(mouth_a), fold_ellipse(mouth_b)],
            neck_lines: [[
                face.x + NECK_LINES_CENTER_X * face.width,
                face.y + NECK_LINES_CENTER_Y * face.height,
                NECK_LINES_RX * face.width,
                NECK_LINES_RY * face.height,
            ]],
        }
    }
}

/// 暗像素权重：亮度不高于 `DETAIL_DARK_LOW` 取 1，不低于 `DETAIL_DARK_HIGH` 取 0。
fn detail_dark_weight(pixel: &[u8; 4]) -> f32 {
    let luma = 0.299 * f32::from(pixel[0])
        + 0.587 * f32::from(pixel[1])
        + 0.114 * f32::from(pixel[2]);
    ((DETAIL_DARK_HIGH - luma) / (DETAIL_DARK_HIGH - DETAIL_DARK_LOW)).clamp(0.0, 1.0)
}

/// 提亮型皮肤细节：椭圆权重、皮肤蒙版与暗区门控共同决定提亮幅度，Cb/Cr 按亮度比例缩放。
fn apply_detail_lighten(
    image: &RgbaImage,
    mask: &[f32],
    width: u32,
    height: u32,
    strength: f32,
    factor: f32,
    geometries: &[DetailEllipses],
    weight_of: impl Fn(&DetailEllipses, f32, f32) -> f32,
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
            let skin = mask[index];
            if skin <= 0.0 {
                continue;
            }
            let px = x as f32;
            let py = y as f32;
            let mut total = 0.0_f32;
            for geometry in geometries {
                total += weight_of(geometry, px, py);
            }
            let ellipse_w = total.clamp(0.0, 1.0);
            if ellipse_w <= 0.0 {
                continue;
            }
            let pixel = image.get_pixel(x as u32, y as u32).0;
            let dark = detail_dark_weight(&pixel);
            if dark <= 0.0 {
                continue;
            }
            let (l, cb, cr) = ycbcr(
                f32::from(pixel[0]),
                f32::from(pixel[1]),
                f32::from(pixel[2]),
            );
            let mix = (strength * ellipse_w * skin * dark * factor).clamp(0.0, 1.0);
            if mix <= 0.0 || l <= 1e-6 {
                continue;
            }
            let new_l = l + (255.0 - l) * mix;
            let scale = new_l / l;
            let new_cb = 128.0 + (cb - 128.0) * scale;
            let new_cr = 128.0 + (cr - 128.0) * scale;
            let rgb = rgb_from_ycbcr(new_l, new_cb, new_cr);
            out.put_pixel(x as u32, y as u32, Rgba([rgb[0], rgb[1], rgb[2], pixel[3]]));
        }
    }
    out
}

/// 肤色均匀：按蒙版加权求全图平均 Cb/Cr，逐像素只改色度向均值混合，亮度不变。
fn apply_even_tone(
    image: &RgbaImage,
    mask: &[f32],
    width: u32,
    height: u32,
    even_tone: f32,
) -> RgbaImage {
    let mut out = image.clone();
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 {
        return out;
    }
    let mut sum_mask = 0.0_f32;
    let mut sum_cb = 0.0_f32;
    let mut sum_cr = 0.0_f32;
    for y in 0..h {
        for x in 0..w {
            let weight = mask[y * w + x];
            if weight <= 0.0 {
                continue;
            }
            let pixel = image.get_pixel(x as u32, y as u32).0;
            let (_, cb, cr) = ycbcr(
                f32::from(pixel[0]),
                f32::from(pixel[1]),
                f32::from(pixel[2]),
            );
            sum_mask += weight;
            sum_cb += weight * cb;
            sum_cr += weight * cr;
        }
    }
    if sum_mask <= 0.0 {
        return out;
    }
    let mean_cb = sum_cb / sum_mask;
    let mean_cr = sum_cr / sum_mask;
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
            let mix = (even_tone * weight * EVEN_TONE_FACTOR).clamp(0.0, 1.0);
            let new_cb = cb + (mean_cb - cb) * mix;
            let new_cr = cr + (mean_cr - cr) * mix;
            let rgb = rgb_from_ycbcr(l, new_cb, new_cr);
            out.put_pixel(x as u32, y as u32, Rgba([rgb[0], rgb[1], rgb[2], pixel[3]]));
        }
    }
    out
}

/// 油光控制：仅当亮度超过 `OIL_THRESHOLD` 时压暗皮肤，Cb/Cr 按亮度比例缩放。
fn apply_oil_control(
    image: &RgbaImage,
    mask: &[f32],
    width: u32,
    height: u32,
    oil_control: f32,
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
            if l <= OIL_THRESHOLD {
                continue;
            }
            let new_l = l - (l - OIL_THRESHOLD) * oil_control * weight * OIL_FACTOR;
            let scale = new_l / l;
            let new_cb = 128.0 + (cb - 128.0) * scale;
            let new_cr = 128.0 + (cr - 128.0) * scale;
            let rgb = rgb_from_ycbcr(new_l, new_cb, new_cr);
            out.put_pixel(x as u32, y as u32, Rgba([rgb[0], rgb[1], rgb[2], pixel[3]]));
        }
    }
    out
}
