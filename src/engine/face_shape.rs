//! 脸型五官液化变形：按人脸关键点的位移场 + 整图 RGBA 双线性重采样。

use image::RgbaImage;
use serde::{Deserialize, Serialize};

use super::face::Face;

/// 瘦脸/大眼/瘦鼻参数的上限（范围 0..=1）。
pub const MAX_FACE_SHAPE: f32 = 1.0;

/// 脸型五官参数（绝对参数，不累加）。
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FaceShape {
    /// 瘦脸强度，范围 0.0..=1.0，默认 0.0。
    pub slim_face: f32,
    /// 大眼强度，范围 0.0..=1.0，默认 0.0。
    pub big_eyes: f32,
    /// 瘦鼻强度，范围 0.0..=1.0，默认 0.0。
    pub slim_nose: f32,
    /// 下巴，范围 -1.0..=1.0，默认 0.0（正值拉长、负值缩短）。
    pub chin: f32,
}

impl FaceShape {
    /// 四个参数均为 0 时为恒等操作。
    pub fn is_identity(&self) -> bool {
        self.slim_face == 0.0
            && self.big_eyes == 0.0
            && self.slim_nose == 0.0
            && self.chin == 0.0
    }
}

/// 校验脸型参数：非有限值或超出允许范围时返回中文错误消息。
pub fn validate_face_shape(shape: &FaceShape) -> Result<(), String> {
    if !shape.slim_face.is_finite()
        || !shape.big_eyes.is_finite()
        || !shape.slim_nose.is_finite()
        || !shape.chin.is_finite()
    {
        return Err("脸型参数必须是有限数值".to_string());
    }
    for (name, value) in [
        ("瘦脸强度", shape.slim_face),
        ("大眼强度", shape.big_eyes),
        ("瘦鼻强度", shape.slim_nose),
    ] {
        if !(0.0..=MAX_FACE_SHAPE).contains(&value) {
            return Err(format!("{name} {value} 超出允许范围 [0, 1]"));
        }
    }
    if !(-1.0..=1.0).contains(&shape.chin) {
        return Err(format!("下巴 {} 超出允许范围 [-1, 1]", shape.chin));
    }
    Ok(())
}

/// 衰减函数：`(1 − (d/r)²)²`，`d < r` 时生效，否则 0。
fn falloff(distance: f32, radius: f32) -> f32 {
    if radius <= 0.0 || distance >= radius {
        return 0.0;
    }
    let ratio = distance / radius;
    let value = 1.0 - ratio * ratio;
    value * value
}

/// 把单张脸的四个控制项位移累加到像素 `(px, py)` 的位移场 `(dx, dy)`。
fn accumulate_face_displacement(
    px: f32,
    py: f32,
    shape: &FaceShape,
    face: &Face,
    dx: &mut f32,
    dy: &mut f32,
) {
    let w = face.width;
    let h = face.height;
    if w <= 0.0 || h <= 0.0 {
        return;
    }

    // 瘦脸：左右脸颊控制点分别向人脸中心定向位移。
    if shape.slim_face != 0.0 {
        let radius = 0.40 * w;
        let amount = 0.10 * w * shape.slim_face;
        let left_x = face.x + 0.05 * w;
        let cheek_y = face.y + 0.60 * h;
        let left_dist = ((px - left_x).powi(2) + (py - cheek_y).powi(2)).sqrt();
        *dx += amount * falloff(left_dist, radius);
        let right_x = face.x + 0.95 * w;
        let right_dist = ((px - right_x).powi(2) + (py - cheek_y).powi(2)).sqrt();
        *dx -= amount * falloff(right_dist, radius);
    }

    // 大眼：双眼关键点径向向外放大。
    if shape.big_eyes != 0.0 {
        let radius = 0.16 * w;
        for eye in [face.landmarks[0], face.landmarks[1]] {
            let ox = px - eye[0];
            let oy = py - eye[1];
            let dist = (ox * ox + oy * oy).sqrt();
            let factor = 0.30 * shape.big_eyes * falloff(dist, radius);
            *dx += ox * factor;
            *dy += oy * factor;
        }
    }

    // 瘦鼻：鼻尖关键点处水平向内挤压。
    if shape.slim_nose != 0.0 {
        let radius = 0.12 * w;
        let nose = face.landmarks[2];
        let dist = ((px - nose[0]).powi(2) + (py - nose[1]).powi(2)).sqrt();
        let direction = if nose[0] > px {
            1.0
        } else if nose[0] < px {
            -1.0
        } else {
            0.0
        };
        *dx += direction * 0.07 * w * shape.slim_nose * falloff(dist, radius);
    }

    // 下巴：控制点处纵向拉伸/缩短。
    if shape.chin != 0.0 {
        let radius = 0.25 * h;
        let control_x = face.x + 0.5 * w;
        let control_y = face.y + 0.95 * h;
        let dist = ((px - control_x).powi(2) + (py - control_y).powi(2)).sqrt();
        *dy += shape.chin * 0.08 * h * falloff(dist, radius);
    }
}

/// 对图像应用脸型五官变形：累加所有脸的位移场后做整图 RGBA 双线性重采样。
pub fn apply_face_shape(image: &RgbaImage, shape: &FaceShape, faces: &[Face]) -> RgbaImage {
    if shape.is_identity() || faces.is_empty() {
        return image.clone();
    }
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return image.clone();
    }
    let max_x = (width - 1) as f32;
    let max_y = (height - 1) as f32;
    let src = image.as_raw();
    let stride = width as usize * 4;
    let mut out = vec![0u8; src.len()];
    for y in 0..height {
        for x in 0..width {
            let px = x as f32;
            let py = y as f32;
            let mut dx = 0.0_f32;
            let mut dy = 0.0_f32;
            for face in faces {
                accumulate_face_displacement(px, py, shape, face, &mut dx, &mut dy);
            }
            let sx = (px - dx).clamp(0.0, max_x);
            let sy = (py - dy).clamp(0.0, max_y);
            let x0 = sx.floor() as u32;
            let y0 = sy.floor() as u32;
            let x1 = (x0 + 1).min(width - 1);
            let y1 = (y0 + 1).min(height - 1);
            let fx = sx - x0 as f32;
            let fy = sy - y0 as f32;
            let i00 = y0 as usize * stride + x0 as usize * 4;
            let i10 = y0 as usize * stride + x1 as usize * 4;
            let i01 = y1 as usize * stride + x0 as usize * 4;
            let i11 = y1 as usize * stride + x1 as usize * 4;
            let out_index = y as usize * stride + x as usize * 4;
            for channel in 0..4 {
                let top = f32::from(src[i00 + channel]) * (1.0 - fx)
                    + f32::from(src[i10 + channel]) * fx;
                let bottom = f32::from(src[i01 + channel]) * (1.0 - fx)
                    + f32::from(src[i11 + channel]) * fx;
                let value = top * (1.0 - fy) + bottom * fy;
                out[out_index + channel] = value.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    RgbaImage::from_raw(width, height, out).unwrap_or_else(|| image.clone())
}
