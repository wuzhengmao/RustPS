//! 妆容与立体：基于人脸 5 个关键点的椭圆软蒙版，只在皮肤像素上按强度叠色。

use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

use super::beauty::soft_skin_weight;
use super::face::Face;

/// 妆容参数的上限（范围 0..=1）。
pub const MAX_MAKEUP: f32 = 1.0;
/// 一键妆容预设：口红强度。
pub const PRESET_LIPSTICK: f32 = 0.55;
/// 一键妆容预设：腮红强度。
pub const PRESET_BLUSH: f32 = 0.35;
/// 一键妆容预设：眼影强度。
pub const PRESET_EYESHADOW: f32 = 0.30;
/// 一键妆容预设：修容强度。
pub const PRESET_CONTOUR: f32 = 0.25;
/// 一键妆容预设：高光强度。
pub const PRESET_HIGHLIGHT: f32 = 0.30;
/// 口红目标色（RGB）。
pub const LIPSTICK_COLOR: [u8; 3] = [196, 44, 68];
/// 口红混色系数。
pub const LIPSTICK_FACTOR: f32 = 0.65;
/// 腮红目标色（RGB）。
pub const BLUSH_COLOR: [u8; 3] = [236, 140, 150];
/// 腮红混色系数。
pub const BLUSH_FACTOR: f32 = 0.45;
/// 眼影目标色（RGB）。
pub const EYESHADOW_COLOR: [u8; 3] = [140, 100, 120];
/// 眼影混色系数。
pub const EYESHADOW_FACTOR: f32 = 0.45;
/// 修容压暗系数。
pub const CONTOUR_FACTOR: f32 = 0.30;
/// 高光提亮系数。
pub const HIGHLIGHT_FACTOR: f32 = 0.35;
/// 口红椭圆横向半径（相对嘴角宽）。
pub const LIP_RX: f32 = 0.62;
/// 口红椭圆纵向半径（相对嘴角宽）。
pub const LIP_RY: f32 = 0.36;
/// 腮红椭圆相对眼距的水平偏移。
pub const BLUSH_OFFSET_X: f32 = 0.10;
/// 腮红椭圆相对眼距的垂直偏移。
pub const BLUSH_OFFSET_Y: f32 = 0.90;
/// 腮红椭圆横向半径（相对眼距）。
pub const BLUSH_RX: f32 = 0.42;
/// 腮红椭圆纵向半径（相对眼距）。
pub const BLUSH_RY: f32 = 0.30;
/// 眼影椭圆相对眼距的向上偏移。
pub const EYESHADOW_OFFSET_Y: f32 = 0.16;
/// 眼影椭圆横向半径（相对眼距）。
pub const EYESHADOW_RX: f32 = 0.36;
/// 眼影椭圆纵向半径（相对眼距）。
pub const EYESHADOW_RY: f32 = 0.20;
/// 修容内侧椭圆中心相对脸框左边的比例。
pub const CONTOUR_INNER_X: f32 = 0.05;
/// 修容外侧椭圆中心相对脸框左边的比例。
pub const CONTOUR_OUTER_X: f32 = 0.95;
/// 修容椭圆横向半径（相对脸宽）。
pub const CONTOUR_RX: f32 = 0.12;
/// 修容椭圆纵向半径（相对脸高）。
pub const CONTOUR_RY: f32 = 0.28;
/// 额头高光中心相对脸框左边的比例。
pub const FOREHEAD_X: f32 = 0.50;
/// 额头高光中心相对脸框上边的比例。
pub const FOREHEAD_Y: f32 = 0.20;
/// 额头高光横向半径（相对脸宽）。
pub const FOREHEAD_RX: f32 = 0.18;
/// 额头高光纵向半径（相对脸高）。
pub const FOREHEAD_RY: f32 = 0.10;
/// 鼻梁高光横向半径（相对脸宽）。
pub const NOSE_BRIDGE_RX: f32 = 0.06;
/// 鼻梁高光纵向半径（相对脸高）。
pub const NOSE_BRIDGE_RY: f32 = 0.12;
/// 下巴高光中心相对脸框左边的比例。
pub const CHIN_X: f32 = 0.50;
/// 下巴高光中心相对脸框上边的比例。
pub const CHIN_Y: f32 = 0.96;
/// 下巴高光横向半径（相对脸宽）。
pub const CHIN_RX: f32 = 0.12;
/// 下巴高光纵向半径（相对脸高）。
pub const CHIN_RY: f32 = 0.06;

/// 妆容参数（绝对参数，不累加）。
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Makeup {
    /// 口红强度，范围 0.0..=1.0，默认 0.0。
    pub lipstick: f32,
    /// 腮红强度，范围 0.0..=1.0，默认 0.0。
    pub blush: f32,
    /// 眼影强度，范围 0.0..=1.0，默认 0.0。
    pub eyeshadow: f32,
    /// 修容强度，范围 0.0..=1.0，默认 0.0。
    pub contour: f32,
    /// 高光强度，范围 0.0..=1.0，默认 0.0。
    pub highlight: f32,
}

impl Makeup {
    /// 五个参数均为 0 时为恒等操作。
    pub fn is_identity(&self) -> bool {
        self.lipstick == 0.0
            && self.blush == 0.0
            && self.eyeshadow == 0.0
            && self.contour == 0.0
            && self.highlight == 0.0
    }

    /// 一键妆容预设参数。
    pub fn preset() -> Self {
        Self {
            lipstick: PRESET_LIPSTICK,
            blush: PRESET_BLUSH,
            eyeshadow: PRESET_EYESHADOW,
            contour: PRESET_CONTOUR,
            highlight: PRESET_HIGHLIGHT,
        }
    }
}

/// 校验妆容参数：非有限值或超出允许范围时返回中文错误消息。
pub fn validate_makeup(makeup: &Makeup) -> Result<(), String> {
    if !makeup.lipstick.is_finite()
        || !makeup.blush.is_finite()
        || !makeup.eyeshadow.is_finite()
        || !makeup.contour.is_finite()
        || !makeup.highlight.is_finite()
    {
        return Err("妆容参数必须是有限数值".to_string());
    }
    for (name, value) in [
        ("口红强度", makeup.lipstick),
        ("腮红强度", makeup.blush),
        ("眼影强度", makeup.eyeshadow),
        ("修容强度", makeup.contour),
        ("高光强度", makeup.highlight),
    ] {
        if !(0.0..=MAX_MAKEUP).contains(&value) {
            return Err(format!("{name} {value} 超出允许范围 [0, 1]"));
        }
    }
    Ok(())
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

/// 同一特征的多椭圆取最大权重。
fn max_weight(px: f32, py: f32, ellipses: &[[f32; 4]]) -> f32 {
    let mut best = 0.0_f32;
    for &ellipse in ellipses {
        best = best.max(ellipse_weight(px, py, ellipse));
    }
    best
}

/// 单张人脸的五类妆容椭圆几何（每个椭圆为 `[cx, cy, rx, ry]`）。
struct FaceEllipses {
    lipstick: [f32; 4],
    blush: [[f32; 4]; 2],
    eyeshadow: [[f32; 4]; 2],
    contour: [[f32; 4]; 2],
    highlight: [[f32; 4]; 3],
}

impl FaceEllipses {
    fn from_face(face: &Face) -> Self {
        let [e0, e1, nose, m0, m1] = face.landmarks;
        let eye_dx = e1[0] - e0[0];
        let eye_dy = e1[1] - e0[1];
        let d = (eye_dx * eye_dx + eye_dy * eye_dy).sqrt();
        let mouth_dx = m1[0] - m0[0];
        let mouth_dy = m1[1] - m0[1];
        let mw = (mouth_dx * mouth_dx + mouth_dy * mouth_dy).sqrt();
        let mouth_x = (m0[0] + m1[0]) * 0.5;
        let mouth_y = (m0[1] + m1[1]) * 0.5;
        let cheek_y = (nose[1] + mouth_y) * 0.5;
        let w = face.width;
        let h = face.height;

        let lipstick = [mouth_x, mouth_y, LIP_RX * mw, LIP_RY * mw];
        let blush = [
            [
                e0[0] - BLUSH_OFFSET_X * d,
                e0[1] + BLUSH_OFFSET_Y * d,
                BLUSH_RX * d,
                BLUSH_RY * d,
            ],
            [
                e1[0] + BLUSH_OFFSET_X * d,
                e1[1] + BLUSH_OFFSET_Y * d,
                BLUSH_RX * d,
                BLUSH_RY * d,
            ],
        ];
        let eyeshadow = [
            [
                e0[0],
                e0[1] - EYESHADOW_OFFSET_Y * d,
                EYESHADOW_RX * d,
                EYESHADOW_RY * d,
            ],
            [
                e1[0],
                e1[1] - EYESHADOW_OFFSET_Y * d,
                EYESHADOW_RX * d,
                EYESHADOW_RY * d,
            ],
        ];
        let contour = [
            [
                face.x + CONTOUR_INNER_X * w,
                cheek_y,
                CONTOUR_RX * w,
                CONTOUR_RY * h,
            ],
            [
                face.x + CONTOUR_OUTER_X * w,
                cheek_y,
                CONTOUR_RX * w,
                CONTOUR_RY * h,
            ],
        ];
        let highlight = [
            [
                face.x + FOREHEAD_X * w,
                face.y + FOREHEAD_Y * h,
                FOREHEAD_RX * w,
                FOREHEAD_RY * h,
            ],
            [
                nose[0],
                (e0[1] + nose[1]) * 0.5,
                NOSE_BRIDGE_RX * w,
                NOSE_BRIDGE_RY * h,
            ],
            [
                face.x + CHIN_X * w,
                face.y + CHIN_Y * h,
                CHIN_RX * w,
                CHIN_RY * h,
            ],
        ];
        Self {
            lipstick,
            blush,
            eyeshadow,
            contour,
            highlight,
        }
    }
}

fn clamp_channel(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

/// 对图像应用妆容：恒等、无人脸或空图像时原样返回；依次叠加口红→腮红→眼影→修容→高光。
pub fn apply_makeup(image: &RgbaImage, makeup: &Makeup, faces: &[Face]) -> RgbaImage {
    if makeup.is_identity() || faces.is_empty() {
        return image.clone();
    }
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return image.clone();
    }
    let geometries: Vec<FaceEllipses> = faces.iter().map(FaceEllipses::from_face).collect();
    let mut out = image.clone();
    for y in 0..height {
        let py = y as f32;
        for x in 0..width {
            let px = x as f32;
            let pixel = image.get_pixel(x, y).0;
            let skin = soft_skin_weight(
                f32::from(pixel[0]),
                f32::from(pixel[1]),
                f32::from(pixel[2]),
            );
            if skin <= 0.0 {
                continue;
            }
            let mut lipstick_w = 0.0_f32;
            let mut blush_w = 0.0_f32;
            let mut eyeshadow_w = 0.0_f32;
            let mut contour_w = 0.0_f32;
            let mut highlight_w = 0.0_f32;
            for geometry in &geometries {
                lipstick_w += ellipse_weight(px, py, geometry.lipstick);
                blush_w += max_weight(px, py, &geometry.blush);
                eyeshadow_w += max_weight(px, py, &geometry.eyeshadow);
                contour_w += max_weight(px, py, &geometry.contour);
                highlight_w += max_weight(px, py, &geometry.highlight);
            }
            let lipstick_w = lipstick_w.clamp(0.0, 1.0) * skin;
            let blush_w = blush_w.clamp(0.0, 1.0) * skin;
            let eyeshadow_w = eyeshadow_w.clamp(0.0, 1.0) * skin;
            let contour_w = contour_w.clamp(0.0, 1.0) * skin;
            let highlight_w = highlight_w.clamp(0.0, 1.0) * skin;
            if (makeup.lipstick == 0.0 || lipstick_w <= 0.0)
                && (makeup.blush == 0.0 || blush_w <= 0.0)
                && (makeup.eyeshadow == 0.0 || eyeshadow_w <= 0.0)
                && (makeup.contour == 0.0 || contour_w <= 0.0)
                && (makeup.highlight == 0.0 || highlight_w <= 0.0)
            {
                continue;
            }
            let mut color = [
                f32::from(pixel[0]),
                f32::from(pixel[1]),
                f32::from(pixel[2]),
            ];

            let s = makeup.lipstick;
            if s != 0.0 && lipstick_w > 0.0 {
                for c in 0..3 {
                    color[c] += (f32::from(LIPSTICK_COLOR[c]) - color[c])
                        * lipstick_w
                        * s
                        * LIPSTICK_FACTOR;
                }
            }
            let s = makeup.blush;
            if s != 0.0 && blush_w > 0.0 {
                for c in 0..3 {
                    color[c] += (f32::from(BLUSH_COLOR[c]) - color[c]) * blush_w * s * BLUSH_FACTOR;
                }
            }
            let s = makeup.eyeshadow;
            if s != 0.0 && eyeshadow_w > 0.0 {
                for c in 0..3 {
                    color[c] += (f32::from(EYESHADOW_COLOR[c]) - color[c])
                        * eyeshadow_w
                        * s
                        * EYESHADOW_FACTOR;
                }
            }
            let s = makeup.contour;
            if s != 0.0 && contour_w > 0.0 {
                for channel in &mut color {
                    *channel *= 1.0 - contour_w * s * CONTOUR_FACTOR;
                }
            }
            let s = makeup.highlight;
            if s != 0.0 && highlight_w > 0.0 {
                for channel in &mut color {
                    *channel += (255.0 - *channel) * highlight_w * s * HIGHLIGHT_FACTOR;
                }
            }
            out.put_pixel(
                x,
                y,
                Rgba([
                    clamp_channel(color[0]),
                    clamp_channel(color[1]),
                    clamp_channel(color[2]),
                    pixel[3],
                ]),
            );
        }
    }
    out
}
