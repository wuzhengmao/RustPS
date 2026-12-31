//! 肤质美颜：按皮肤蒙版对磨皮、祛斑、美白、肤色四个 pass 做像素调整。

use image::{Rgba, RgbaImage};

/// 肤质美颜参数（绝对参数，不累加）。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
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
        return Err(format!(
            "磨皮强度 {} 超出允许范围 [0, 1]",
            beauty.smooth
        ));
    }
    if !(0.0..=1.0).contains(&beauty.whiten) {
        return Err(format!(
            "美白强度 {} 超出允许范围 [0, 1]",
            beauty.whiten
        ));
    }
    if !(-1.0..=1.0).contains(&beauty.tone) {
        return Err(format!("肤色 {} 超出允许范围 [-1, 1]", beauty.tone));
    }
    if !(0.0..=1.0).contains(&beauty.blemish) {
        return Err(format!(
            "祛斑强度 {} 超出允许范围 [0, 1]",
            beauty.blemish
        ));
    }
    Ok(())
}

fn clamp_channel(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

fn luma(r: f32, g: f32, b: f32) -> f32 {
    0.299 * r + 0.587 * g + 0.114 * b
}

/// 对图像按皮肤蒙版应用美颜：顺序为磨皮 → 祛斑 → 美白 → 肤色。
pub fn apply_beauty(image: &RgbaImage, beauty: &SkinBeauty) -> RgbaImage {
    if beauty.is_identity() {
        return image.clone();
    }
    let mask = crate::engine::portrait::skin_mask(image);
    let (width, height) = image.dimensions();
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

/// 磨皮：半径 2 窗口内皮肤邻居（含中心）均值按强度混合。
fn apply_smooth(
    image: &RgbaImage,
    mask: &[u8],
    width: u32,
    height: u32,
    smooth: f32,
) -> RgbaImage {
    let mut out = image.clone();
    let max_x = width as i32 - 1;
    let max_y = height as i32 - 1;
    for y in 0..height as i32 {
        for x in 0..width as i32 {
            let index = y as usize * width as usize + x as usize;
            if mask[index] != 255 {
                continue;
            }
            let mut sum_r = 0.0_f32;
            let mut sum_g = 0.0_f32;
            let mut sum_b = 0.0_f32;
            let mut count = 0.0_f32;
            for ny in (y - 2).max(0)..=(y + 2).min(max_y) {
                for nx in (x - 2).max(0)..=(x + 2).min(max_x) {
                    let neighbor_index = ny as usize * width as usize + nx as usize;
                    if mask[neighbor_index] != 255 {
                        continue;
                    }
                    let pixel = image.get_pixel(nx as u32, ny as u32).0;
                    sum_r += f32::from(pixel[0]);
                    sum_g += f32::from(pixel[1]);
                    sum_b += f32::from(pixel[2]);
                    count += 1.0;
                }
            }
            let mean = [sum_r / count, sum_g / count, sum_b / count];
            let pixel = image.get_pixel(x as u32, y as u32).0;
            let mut channels = [pixel[0], pixel[1], pixel[2]];
            for channel in 0..3 {
                let value = f32::from(pixel[channel]);
                channels[channel] = clamp_channel(value + (mean[channel] - value) * smooth);
            }
            out.put_pixel(
                x as u32,
                y as u32,
                Rgba([channels[0], channels[1], channels[2], pixel[3]]),
            );
        }
    }
    out
}

/// 祛斑：比周围皮肤明显更暗的像素向非中心邻居均值混合。
fn apply_blemish(
    image: &RgbaImage,
    mask: &[u8],
    width: u32,
    height: u32,
    blemish: f32,
) -> RgbaImage {
    let mut out = image.clone();
    let max_x = width as i32 - 1;
    let max_y = height as i32 - 1;
    for y in 0..height as i32 {
        for x in 0..width as i32 {
            let index = y as usize * width as usize + x as usize;
            if mask[index] != 255 {
                continue;
            }
            let mut sum_r = 0.0_f32;
            let mut sum_g = 0.0_f32;
            let mut sum_b = 0.0_f32;
            let mut count = 0_u32;
            for ny in (y - 3).max(0)..=(y + 3).min(max_y) {
                for nx in (x - 3).max(0)..=(x + 3).min(max_x) {
                    if nx == x && ny == y {
                        continue;
                    }
                    let neighbor_index = ny as usize * width as usize + nx as usize;
                    if mask[neighbor_index] != 255 {
                        continue;
                    }
                    let pixel = image.get_pixel(nx as u32, ny as u32).0;
                    sum_r += f32::from(pixel[0]);
                    sum_g += f32::from(pixel[1]);
                    sum_b += f32::from(pixel[2]);
                    count += 1;
                }
            }
            if count == 0 {
                continue;
            }
            let count = count as f32;
            let mean = [sum_r / count, sum_g / count, sum_b / count];
            let pixel = image.get_pixel(x as u32, y as u32).0;
            let pixel_luma = luma(
                f32::from(pixel[0]),
                f32::from(pixel[1]),
                f32::from(pixel[2]),
            );
            let mean_luma = luma(mean[0], mean[1], mean[2]);
            if pixel_luma < mean_luma - 24.0 {
                let mut channels = [pixel[0], pixel[1], pixel[2]];
                for channel in 0..3 {
                    let value = f32::from(pixel[channel]);
                    channels[channel] = clamp_channel(value + (mean[channel] - value) * blemish);
                }
                out.put_pixel(
                    x as u32,
                    y as u32,
                    Rgba([channels[0], channels[1], channels[2], pixel[3]]),
                );
            }
        }
    }
    out
}

/// 美白：各通道向 255 混合一半强度。
fn apply_whiten(
    image: &RgbaImage,
    mask: &[u8],
    width: u32,
    height: u32,
    whiten: f32,
) -> RgbaImage {
    let mut out = image.clone();
    for y in 0..height as i32 {
        for x in 0..width as i32 {
            let index = y as usize * width as usize + x as usize;
            if mask[index] != 255 {
                continue;
            }
            let pixel = image.get_pixel(x as u32, y as u32).0;
            let mut channels = [pixel[0], pixel[1], pixel[2]];
            for channel in 0..3 {
                let value = f32::from(pixel[channel]);
                channels[channel] = clamp_channel(value + (255.0 - value) * whiten * 0.5);
            }
            out.put_pixel(
                x as u32,
                y as u32,
                Rgba([channels[0], channels[1], channels[2], pixel[3]]),
            );
        }
    }
    out
}

/// 肤色：暖调加红减蓝，冷调反之。
fn apply_tone(
    image: &RgbaImage,
    mask: &[u8],
    width: u32,
    height: u32,
    tone: f32,
) -> RgbaImage {
    let mut out = image.clone();
    for y in 0..height as i32 {
        for x in 0..width as i32 {
            let index = y as usize * width as usize + x as usize;
            if mask[index] != 255 {
                continue;
            }
            let pixel = image.get_pixel(x as u32, y as u32).0;
            let r = clamp_channel(f32::from(pixel[0]) + tone * 12.0);
            let g = clamp_channel(f32::from(pixel[1]) + tone * 4.0);
            let b = clamp_channel(f32::from(pixel[2]) - tone * 8.0);
            out.put_pixel(x as u32, y as u32, Rgba([r, g, b, pixel[3]]));
        }
    }
    out
}
