//! 美体塑形：基于人像分割蒙版的位移场（瘦身/瘦腰/瘦腿/长腿）+ 整图 RGBA 双线性重采样。

use image::RgbaImage;
use serde::{Deserialize, Serialize};

/// 美体参数的上限（范围 0..=1）。
pub const MAX_BODY_SHAPE: f32 = 1.0;
/// 瘦身最大内收系数（相对身体宽度）。
pub const SLIM_BODY_AMOUNT: f32 = 0.10;
/// 瘦腰最大内收系数（相对身体宽度）。
pub const SLIM_WAIST_AMOUNT: f32 = 0.12;
/// 瘦腿最大内收系数（相对身体宽度）。
pub const SLIM_LEG_AMOUNT: f32 = 0.10;
/// 长腿最大纵向拉伸系数（相对下摆到像素的距离）。
pub const LONG_LEG_AMOUNT: f32 = 0.20;
/// 瘦身平台带起点（相对身高）。
pub const TORSO_TOP: f32 = 0.18;
/// 瘦身平台带终点（相对身高）。
pub const TORSO_BOTTOM: f32 = 0.52;
/// 瘦身带两端 smoothstep 过渡宽度（相对身高）。
pub const TORSO_RAMP: f32 = 0.08;
/// 瘦腰峰门起点（相对身高）。
pub const WAIST_START: f32 = 0.30;
/// 瘦腰平台起点（相对身高）。
pub const WAIST_PEAK_START: f32 = 0.37;
/// 瘦腰平台终点（相对身高）。
pub const WAIST_PEAK_END: f32 = 0.45;
/// 瘦腰峰门终点（相对身高）。
pub const WAIST_END: f32 = 0.54;
/// 瘦腿门起点（相对身高）。
pub const LEG_START: f32 = 0.54;
/// 瘦腿平台起点（相对身高）。
pub const LEG_TOP: f32 = 0.62;
/// 瘦腿平台终点（相对身高）。
pub const LEG_BOTTOM: f32 = 0.94;
/// 瘦腿门终点（相对身高）。
pub const LEG_END: f32 = 0.99;
/// 瘦身横向支撑半径（相对身体宽度）。
pub const TORSO_RADIUS: f32 = 0.80;
/// 瘦腰横向支撑半径（相对身体宽度）。
pub const WAIST_RADIUS: f32 = 0.70;
/// 瘦腿横向支撑半径（相对身体宽度）。
pub const LEG_RADIUS: f32 = 0.60;
/// 长腿髋部位置（相对身高），髋部及以下才开始拉伸。
pub const LONG_LEG_HIP: f32 = 0.55;
/// 长腿过渡区宽度（相对身高）。
pub const LONG_LEG_RAMP: f32 = 0.20;
/// 人像蒙版阈值：像素概率不小于该值视为人物。
pub const PERSON_THRESHOLD: f32 = 0.5;

/// 美体参数（绝对参数，不累加）。
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BodyShape {
    /// 瘦身强度，范围 0.0..=1.0，默认 0.0。
    pub slim_body: f32,
    /// 瘦腰强度，范围 0.0..=1.0，默认 0.0。
    pub slim_waist: f32,
    /// 瘦腿强度，范围 0.0..=1.0，默认 0.0。
    pub slim_legs: f32,
    /// 长腿强度，范围 0.0..=1.0，默认 0.0。
    pub long_legs: f32,
}

impl BodyShape {
    /// 四个参数均为 0 时为恒等操作。
    pub fn is_identity(&self) -> bool {
        self.slim_body == 0.0
            && self.slim_waist == 0.0
            && self.slim_legs == 0.0
            && self.long_legs == 0.0
    }
}

/// 校验美体参数：非有限值或超出允许范围时返回中文错误消息。
pub fn validate_body_shape(shape: &BodyShape) -> Result<(), String> {
    if !shape.slim_body.is_finite()
        || !shape.slim_waist.is_finite()
        || !shape.slim_legs.is_finite()
        || !shape.long_legs.is_finite()
    {
        return Err("美体参数必须是有限数值".to_string());
    }
    for (name, value) in [
        ("瘦身强度", shape.slim_body),
        ("瘦腰强度", shape.slim_waist),
        ("瘦腿强度", shape.slim_legs),
        ("长腿强度", shape.long_legs),
    ] {
        if !(0.0..=MAX_BODY_SHAPE).contains(&value) {
            return Err(format!("{name} {value} 超出允许范围 [0, 1]"));
        }
    }
    Ok(())
}

/// 人物在画面中的包围框（首末覆盖像素的索引坐标）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodyBounds {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

/// 由人像蒙版求人物包围框：取 `mask[i] >= PERSON_THRESHOLD` 像素的最小/最大坐标。
pub fn body_mask_bounds(mask: &[f32], width: u32, height: u32) -> Option<BodyBounds> {
    if width == 0 || height == 0 {
        return None;
    }
    let expected = width as usize * height as usize;
    if mask.len() != expected {
        return None;
    }
    let mut min_x = u32::MAX;
    let mut max_x = 0_u32;
    let mut min_y = u32::MAX;
    let mut max_y = 0_u32;
    let mut found = false;
    for y in 0..height {
        let row = y as usize * width as usize;
        for x in 0..width {
            if mask[row + x as usize] >= PERSON_THRESHOLD {
                found = true;
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    if !found {
        return None;
    }
    Some(BodyBounds {
        left: min_x as f32,
        right: max_x as f32,
        top: min_y as f32,
        bottom: max_y as f32,
    })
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

/// 平滑阶梯函数：`t²(3 − 2t)`，`t` 钳制到 0..=1。
fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 平台带门控：`start..end` 之间为 1，两端各以 `ramp` 平滑过渡到 0（`y` 归一化到身高）。
fn band_gate(y: f32, start: f32, end: f32, ramp: f32) -> f32 {
    if ramp <= 0.0 {
        return if y >= start && y <= end { 1.0 } else { 0.0 };
    }
    let rise = smoothstep((y - (start - ramp)) / ramp);
    let fall = 1.0 - smoothstep((y - end) / ramp);
    rise.min(fall)
}

/// 峰值门控：`start → peak_start` 平滑上升，`peak_start..peak_end` 平台 1，`peak_end → end` 平滑下降。
fn peak_gate(y: f32, start: f32, peak_start: f32, peak_end: f32, end: f32) -> f32 {
    let rise = if peak_start > start {
        smoothstep((y - start) / (peak_start - start))
    } else if y >= start {
        1.0
    } else {
        0.0
    };
    let fall = if end > peak_end {
        1.0 - smoothstep((y - peak_end) / (end - peak_end))
    } else if y <= peak_end {
        1.0
    } else {
        0.0
    };
    rise.min(fall)
}

/// 瘦腿门控：`LEG_START → LEG_TOP` 平滑上升，平台 1 至 `LEG_BOTTOM`，再降至 `LEG_END` 为 0。
fn leg_gate(y: f32, height: f32) -> f32 {
    if height <= 0.0 {
        return 0.0;
    }
    let rise = smoothstep((y - LEG_START) / (LEG_TOP - LEG_START));
    let fall = 1.0 - smoothstep((y - LEG_BOTTOM) / (LEG_END - LEG_BOTTOM));
    rise.min(fall)
}

/// 把四个美体特征位移累加到像素 `(px, py)` 的位移场 `out`。
fn body_displacement(px: f32, py: f32, shape: &BodyShape, bounds: &BodyBounds, out: &mut [f32; 2]) {
    let w = bounds.right - bounds.left;
    let h = bounds.bottom - bounds.top;
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let cx = (bounds.left + bounds.right) * 0.5;
    let ox = px - cx;
    let ny = (py - bounds.top) / h;

    // 瘦身：躯干平台带内水平内收。
    if shape.slim_body != 0.0 {
        let rx = TORSO_RADIUS * w;
        let gate = band_gate(ny, TORSO_TOP, TORSO_BOTTOM, TORSO_RAMP);
        let weight = SLIM_BODY_AMOUNT * shape.slim_body * gate * falloff((ox / rx).powi(2));
        out[0] += -ox * weight;
    }

    // 瘦腰：腰部峰门内水平内收。
    if shape.slim_waist != 0.0 {
        let rx = WAIST_RADIUS * w;
        let gate = peak_gate(ny, WAIST_START, WAIST_PEAK_START, WAIST_PEAK_END, WAIST_END);
        let weight = SLIM_WAIST_AMOUNT * shape.slim_waist * gate * falloff((ox / rx).powi(2));
        out[0] += -ox * weight;
    }

    // 瘦腿：下半身水平内收。
    if shape.slim_legs != 0.0 {
        let rx = LEG_RADIUS * w;
        let gate = leg_gate(ny, h);
        let weight = SLIM_LEG_AMOUNT * shape.slim_legs * gate * falloff((ox / rx).powi(2));
        out[0] += -ox * weight;
    }

    // 长腿：以下摆为锚点纵向拉伸，髋部及以下生效。
    if shape.long_legs != 0.0 {
        let hip = bounds.top + LONG_LEG_HIP * h;
        if py > hip && py < bounds.bottom {
            let t = (py - hip) / (LONG_LEG_RAMP * h);
            out[1] += -LONG_LEG_AMOUNT * shape.long_legs * (bounds.bottom - py) * smoothstep(t);
        }
    }
}

/// 计算像素 `(px, py)` 处的美体位移 `[dx, dy]`（逆映射：输出像素采样 `p − D(p)`）。
pub fn body_warp_displacement(
    px: f32,
    py: f32,
    shape: &BodyShape,
    bounds: &BodyBounds,
) -> [f32; 2] {
    let mut out = [0.0_f32; 2];
    body_displacement(px, py, shape, bounds, &mut out);
    out
}

/// 对图像应用美体塑形：由蒙版包围框生成位移场后做整图 RGBA 双线性重采样。
pub fn apply_body_shape(image: &RgbaImage, shape: &BodyShape, mask: &[f32]) -> RgbaImage {
    if shape.is_identity() {
        return image.clone();
    }
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return image.clone();
    }
    let Some(bounds) = body_mask_bounds(mask, width, height) else {
        return image.clone();
    };
    if bounds.right - bounds.left < 1.0 || bounds.bottom - bounds.top < 4.0 {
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
            let [dx, dy] = body_warp_displacement(px, py, shape, &bounds);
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
                let top =
                    f32::from(src[i00 + channel]) * (1.0 - fx) + f32::from(src[i10 + channel]) * fx;
                let bottom =
                    f32::from(src[i01 + channel]) * (1.0 - fx) + f32::from(src[i11 + channel]) * fx;
                let value = top * (1.0 - fy) + bottom * fy;
                out[out_index + channel] = value.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    RgbaImage::from_raw(width, height, out).unwrap_or_else(|| image.clone())
}
