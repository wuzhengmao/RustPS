use anyhow::{Result, bail};
use image::imageops;
use serde::{Deserialize, Serialize};

use super::image::ImageDocument;
use super::ImageOperation;

/// Rectangular crop in image pixel coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Crop {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Crop {
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// 校验裁剪矩形非空且完全位于 `width × height` 图像内。
pub(crate) fn validate_crop(crop: Crop, width: u32, height: u32) -> Result<()> {
    let x = u64::from(crop.x);
    let y = u64::from(crop.y);
    let w = u64::from(crop.width);
    let h = u64::from(crop.height);
    if w == 0 || h == 0 || x + w > u64::from(width) || y + h > u64::from(height) {
        bail!(
            "crop rectangle ({}, {}, {}x{}) is out of bounds for {}x{} image",
            crop.x,
            crop.y,
            crop.width,
            crop.height,
            width,
            height
        );
    }
    Ok(())
}

impl ImageOperation for Crop {
    fn name(&self) -> &'static str {
        "crop"
    }

    fn apply(&self, image: &mut ImageDocument) -> Result<()> {
        let (width, height) = image.dimensions();
        validate_crop(*self, width, height)?;
        let cropped =
            imageops::crop_imm(&image.pixels, self.x, self.y, self.width, self.height).to_image();
        image.pixels = cropped;
        Ok(())
    }
}

/// Clockwise rotation around the image centre.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Rotation {
    pub degrees: f32,
}

impl Rotation {
    pub const fn new(degrees: f32) -> Self {
        Self { degrees }
    }
}

/// 校验角度有限并规范化到 `[0, 360)`。
pub(crate) fn normalize_rotation(degrees: f32) -> Result<f32> {
    if !degrees.is_finite() {
        bail!("rotation angle {degrees} is not finite");
    }
    Ok(normalized_degrees(degrees))
}

/// `rem_euclid(360)` 对极小负数可能因浮点舍入得到 360，这里折叠回 0。
fn normalized_degrees(degrees: f32) -> f32 {
    let normalized = degrees.rem_euclid(360.0);
    if normalized >= 360.0 { 0.0 } else { normalized }
}

/// 计算顺时针旋转 `degrees` 后的画布尺寸（与 `Rotation::apply` 保持一致）。
pub(crate) fn rotated_dimensions(width: u32, height: u32, degrees: f32) -> (u32, u32) {
    if width == 0 || height == 0 {
        return (width, height);
    }
    let normalized = normalized_degrees(degrees);
    if normalized == 0.0 || (normalized - 180.0).abs() < 1e-6 {
        return (width, height);
    }
    if (normalized - 90.0).abs() < 1e-6 || (normalized - 270.0).abs() < 1e-6 {
        return (height, width);
    }
    let w = f64::from(width);
    let h = f64::from(height);
    let theta = f64::from(normalized).to_radians();
    let (sin, cos) = theta.sin_cos();
    let new_width = (w * cos.abs() + h * sin.abs()).ceil().max(1.0) as u32;
    let new_height = (w * sin.abs() + h * cos.abs()).ceil().max(1.0) as u32;
    (new_width, new_height)
}

/// 绕中心顺时针旋转任意角度：画布扩展到外接矩形，双线性插值，越界透明。
fn rotate_arbitrary(source: &image::RgbaImage, normalized_degrees: f32) -> image::RgbaImage {
    let (width, height) = source.dimensions();
    let (new_width, new_height) = rotated_dimensions(width, height, normalized_degrees);
    let mut output = image::RgbaImage::new(new_width, new_height);
    if width == 0 || height == 0 {
        return output;
    }

    let theta = f64::from(normalized_degrees).to_radians();
    let (sin, cos) = theta.sin_cos();
    let src_center_x = f64::from(width) / 2.0;
    let src_center_y = f64::from(height) / 2.0;
    let dst_center_x = f64::from(new_width) / 2.0;
    let dst_center_y = f64::from(new_height) / 2.0;
    let src_w = f64::from(width);
    let src_h = f64::from(height);
    let raw = source.as_raw();

    for y in 0..new_height {
        for x in 0..new_width {
            let tx = f64::from(x) + 0.5 - dst_center_x;
            let ty = f64::from(y) + 0.5 - dst_center_y;
            // 反向旋转（顺时针旋转 θ 的逆变换）映射到源图连续坐标。
            let src_x = tx * cos + ty * sin + src_center_x;
            let src_y = -tx * sin + ty * cos + src_center_y;
            if src_x < 0.0 || src_x > src_w || src_y < 0.0 || src_y > src_h {
                continue;
            }
            let fx = src_x - 0.5;
            let fy = src_y - 0.5;
            let base_x = fx.floor();
            let base_y = fy.floor();
            let wx = fx - base_x;
            let wy = fy - base_y;
            let base_x = base_x as i64;
            let base_y = base_y as i64;
            let max_x = i64::from(width);
            let max_y = i64::from(height);
            let taps = [
                (base_x, base_y, (1.0 - wx) * (1.0 - wy)),
                (base_x + 1, base_y, wx * (1.0 - wy)),
                (base_x, base_y + 1, (1.0 - wx) * wy),
                (base_x + 1, base_y + 1, wx * wy),
            ];
            let mut accum = [0.0_f64; 4];
            for (px, py, weight) in taps {
                if weight == 0.0 || px < 0 || py < 0 || px >= max_x || py >= max_y {
                    continue;
                }
                let offset = ((py as usize) * (width as usize) + (px as usize)) * 4;
                for (channel, sum) in accum.iter_mut().enumerate() {
                    *sum += f64::from(raw[offset + channel]) * weight;
                }
            }
            let mut pixel = [0u8; 4];
            for (out, sum) in pixel.iter_mut().zip(accum) {
                *out = sum.round().clamp(0.0, 255.0) as u8;
            }
            output.put_pixel(x, y, image::Rgba(pixel));
        }
    }
    output
}

impl ImageOperation for Rotation {
    fn name(&self) -> &'static str {
        "rotate"
    }

    fn apply(&self, image: &mut ImageDocument) -> Result<()> {
        let normalized = normalize_rotation(self.degrees)?;
        if normalized == 0.0 {
            return Ok(());
        }
        let rotated = if (normalized - 90.0).abs() < 1e-6 {
            imageops::rotate90(&image.pixels)
        } else if (normalized - 180.0).abs() < 1e-6 {
            imageops::rotate180(&image.pixels)
        } else if (normalized - 270.0).abs() < 1e-6 {
            imageops::rotate270(&image.pixels)
        } else {
            rotate_arbitrary(&image.pixels, normalized)
        };
        image.pixels = rotated;
        Ok(())
    }
}
