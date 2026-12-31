//! 智能抠图（背景移除）：按边框参考色做连通区域判定，背景像素 alpha 置 0，不依赖 GPUI。

use std::collections::VecDeque;

use image::RgbaImage;
use serde::{Deserialize, Serialize};

/// 默认容差。
pub const DEFAULT_TOLERANCE: f32 = 30.0;
/// 容差允许的最大值。
pub const MAX_TOLERANCE: f32 = 100.0;
/// 羽化允许的最大值。
pub const MAX_FEATHER: f32 = 10.0;

/// 抠图参数：是否启用、容差（0..=100）与羽化半径（0..=10）。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cutout {
    pub enabled: bool,
    pub tolerance: f32,
    pub feather: f32,
}

impl Default for Cutout {
    fn default() -> Self {
        Self {
            enabled: false,
            tolerance: DEFAULT_TOLERANCE,
            feather: 0.0,
        }
    }
}

impl Cutout {
    /// 校验参数后构造抠图参数。
    pub fn new(enabled: bool, tolerance: f32, feather: f32) -> Result<Self, String> {
        validate_cutout(tolerance, feather)?;
        Ok(Self {
            enabled,
            tolerance,
            feather,
        })
    }

    /// 是否恒等（未启用）。
    pub fn is_identity(&self) -> bool {
        !self.enabled
    }
}

/// 校验抠图参数：先检查有限数，再依次检查容差与羽化范围。
pub fn validate_cutout(tolerance: f32, feather: f32) -> Result<(), String> {
    if !tolerance.is_finite() || !feather.is_finite() {
        return Err("抠图参数必须是有限数值".to_string());
    }
    if !(0.0..=MAX_TOLERANCE).contains(&tolerance) {
        return Err(format!(
            "抠图容差 {tolerance} 超出允许范围 [0, {MAX_TOLERANCE}]"
        ));
    }
    if !(0.0..=MAX_FEATHER).contains(&feather) {
        return Err(format!(
            "抠图羽化 {feather} 超出允许范围 [0, {MAX_FEATHER}]"
        ));
    }
    Ok(())
}

/// 取图像 1 像素边框（角像素只计一次）全部像素 RGB 的算术平均值。
pub fn border_reference_color(image: &RgbaImage) -> [f32; 3] {
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return [0.0; 3];
    }
    let mut sums = [0.0f64; 3];
    let mut count = 0u64;
    for (x, y, pixel) in image.enumerate_pixels() {
        if x == 0 || y == 0 || x == width - 1 || y == height - 1 {
            sums[0] += f64::from(pixel[0]);
            sums[1] += f64::from(pixel[1]);
            sums[2] += f64::from(pixel[2]);
            count += 1;
        }
    }
    let count = count as f64;
    [
        (sums[0] / count) as f32,
        (sums[1] / count) as f32,
        (sums[2] / count) as f32,
    ]
}

/// 计算背景掩码：以到参考色距离 ≤ 阈值的边框像素为种子做 4 邻域 BFS，true 表示背景。
pub fn background_mask(image: &RgbaImage, tolerance: f32) -> Vec<bool> {
    let (width, height) = image.dimensions();
    let w = width as usize;
    let h = height as usize;
    let pixel_count = w * h;
    if pixel_count == 0 {
        return Vec::new();
    }
    let reference = border_reference_color(image);
    let threshold = tolerance / 100.0 * 255.0;
    let similar: Vec<bool> = image
        .pixels()
        .map(|pixel| {
            let distance = (f32::from(pixel[0]) - reference[0])
                .abs()
                .max((f32::from(pixel[1]) - reference[1]).abs())
                .max((f32::from(pixel[2]) - reference[2]).abs());
            distance <= threshold
        })
        .collect();

    let mut mask = vec![false; pixel_count];
    let mut queue = VecDeque::new();
    for y in 0..h {
        for x in 0..w {
            if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
                let index = y * w + x;
                if similar[index] && !mask[index] {
                    mask[index] = true;
                    queue.push_back(index);
                }
            }
        }
    }
    while let Some(index) = queue.pop_front() {
        let x = index % w;
        let y = index / w;
        if x > 0 {
            let next = index - 1;
            if similar[next] && !mask[next] {
                mask[next] = true;
                queue.push_back(next);
            }
        }
        if x + 1 < w {
            let next = index + 1;
            if similar[next] && !mask[next] {
                mask[next] = true;
                queue.push_back(next);
            }
        }
        if y > 0 {
            let next = index - w;
            if similar[next] && !mask[next] {
                mask[next] = true;
                queue.push_back(next);
            }
        }
        if y + 1 < h {
            let next = index + w;
            if similar[next] && !mask[next] {
                mask[next] = true;
                queue.push_back(next);
            }
        }
    }
    mask
}

/// 对 `alpha` 平面做可分离盒式模糊的一遍（水平或垂直），用滑动和实现 O(w*h)。
fn box_blur_pass(src: &[u8], width: usize, height: usize, radius: usize, horizontal: bool) -> Vec<u8> {
    let mut dst = vec![0u8; width * height];
    if horizontal {
        for y in 0..height {
            let row_start = y * width;
            let row = &src[row_start..row_start + width];
            let init_end = radius.min(width - 1);
            let mut sum: u64 = row[..=init_end].iter().map(|&v| u64::from(v)).sum();
            for x in 0..width {
                let left = x.saturating_sub(radius);
                let right = (x + radius).min(width - 1);
                let count = (right - left + 1) as f64;
                dst[row_start + x] = (sum as f64 / count).round().clamp(0.0, 255.0) as u8;
                if x + 1 < width {
                    if x >= radius {
                        sum -= u64::from(row[left]);
                    }
                    let next_right = (x + 1 + radius).min(width - 1);
                    if next_right > right {
                        sum += u64::from(row[next_right]);
                    }
                }
            }
        }
    } else {
        for x in 0..width {
            let init_end = radius.min(height - 1);
            let mut sum: u64 = (0..=init_end).map(|y| u64::from(src[y * width + x])).sum();
            for y in 0..height {
                let top = y.saturating_sub(radius);
                let bottom = (y + radius).min(height - 1);
                let count = (bottom - top + 1) as f64;
                dst[y * width + x] = (sum as f64 / count).round().clamp(0.0, 255.0) as u8;
                if y + 1 < height {
                    if y >= radius {
                        sum -= u64::from(src[top * width + x]);
                    }
                    let next_bottom = (y + 1 + radius).min(height - 1);
                    if next_bottom > bottom {
                        sum += u64::from(src[next_bottom * width + x]);
                    }
                }
            }
        }
    }
    dst
}

/// 对前景 alpha 平面做可分离盒式模糊：先水平后垂直，窗口 `[x-r, x+r]` 按边界裁剪取均值。
pub fn feather_alpha(alpha: &[u8], width: u32, height: u32, radius: usize) -> Vec<u8> {
    if radius == 0 {
        return alpha.to_vec();
    }
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 {
        return Vec::new();
    }
    let horizontal = box_blur_pass(alpha, w, h, radius, true);
    box_blur_pass(&horizontal, w, h, radius, false)
}

/// 应用抠图：未启用直接返回副本；否则背景 alpha 置 0，可选羽化，RGB 与尺寸保持不变。
pub fn apply_cutout(image: &RgbaImage, cutout: &Cutout) -> RgbaImage {
    if !cutout.enabled {
        return image.clone();
    }
    let (width, height) = image.dimensions();
    let mask = background_mask(image, cutout.tolerance);
    let mut output = image.clone();
    if mask.is_empty() {
        return output;
    }
    let radius = cutout.feather.round() as usize;
    if radius > 0 {
        let foreground: Vec<u8> = mask
            .iter()
            .map(|&is_background| if is_background { 0 } else { 255 })
            .collect();
        let blurred = feather_alpha(&foreground, width, height, radius);
        for (index, (source, target)) in image.pixels().zip(output.pixels_mut()).enumerate() {
            let original_alpha = f32::from(source[3]);
            let alpha = (f32::from(blurred[index]) * original_alpha / 255.0)
                .round()
                .clamp(0.0, 255.0);
            target[3] = alpha as u8;
        }
    } else {
        for (index, (source, target)) in image.pixels().zip(output.pixels_mut()).enumerate() {
            target[3] = if mask[index] { 0 } else { source[3] };
        }
    }
    output
}
