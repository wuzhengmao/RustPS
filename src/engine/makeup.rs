//! 妆容与立体：基于人脸 5 个关键点的椭圆软蒙版；皮肤类项目按强度叠色、提亮或压暗，美瞳只给暗色虹膜混色。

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
/// 一键妆容预设：双眼皮强度。
pub const PRESET_DOUBLE_EYELID: f32 = 0.35;
/// 一键妆容预设：眉毛强度。
pub const PRESET_BROWS: f32 = 0.30;
/// 一键妆容预设：鼻影强度。
pub const PRESET_NOSE_SHADOW: f32 = 0.25;
/// 一键妆容预设：发际线阴影强度。
pub const PRESET_HAIRLINE_SHADOW: f32 = 0.20;
/// 一键妆容预设：美瞳强度。
pub const PRESET_CONTACTS: f32 = 0.30;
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
/// 唇色拟合搜索区域横向半宽（相对嘴角宽）。
pub const LIP_FIT_RX: f32 = 0.95;
/// 唇色拟合搜索区域上沿（相对嘴角宽）。
pub const LIP_FIT_TOP: f32 = 0.10;
/// 唇色拟合搜索区域下沿（相对嘴角宽）。
pub const LIP_FIT_BOTTOM: f32 = 0.75;
/// 唇色判定高于中位数 Cr 的最小偏移。
pub const LIP_FIT_CR_OFFSET: f32 = 4.0;
/// 唇色 Cr 权重线性归一化范围。
pub const LIP_FIT_CR_RANGE: f32 = 12.0;
/// 唇色拟合最小覆盖率。
pub const LIP_FIT_MIN_COVERAGE: f32 = 0.06;
/// 唇色拟合横向 2σ 半径系数。
pub const LIP_FIT_RX_SCALE: f32 = 2.0;
/// 唇色拟合纵向 2σ 半径系数。
pub const LIP_FIT_RY_SCALE: f32 = 2.0;
/// 唇色拟合横向最小半径（相对嘴角宽）。
pub const LIP_FIT_MIN_RX: f32 = 0.30;
/// 唇色拟合横向最大半径（相对嘴角宽）。
pub const LIP_FIT_MAX_RX: f32 = 0.90;
/// 唇色拟合纵向最小半径（相对嘴角宽）。
pub const LIP_FIT_MIN_RY: f32 = 0.10;
/// 唇色拟合纵向最大半径（相对嘴角宽）。
pub const LIP_FIT_MAX_RY: f32 = 0.45;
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
/// 双眼皮椭圆相对眼距的向上偏移。
pub const EYELID_OFFSET_Y: f32 = 0.20;
/// 双眼皮椭圆横向半径（相对眼距）。
pub const EYELID_RX: f32 = 0.30;
/// 双眼皮椭圆纵向半径（相对眼距）。
pub const EYELID_RY: f32 = 0.07;
/// 双眼皮压暗系数。
pub const EYELID_FACTOR: f32 = 0.45;
/// 眉毛椭圆相对眼距的向上偏移。
pub const BROW_OFFSET_Y: f32 = 0.34;
/// 眉毛椭圆横向半径（相对眼距）。
pub const BROW_RX: f32 = 0.36;
/// 眉毛椭圆纵向半径（相对眼距）。
pub const BROW_RY: f32 = 0.12;
/// 眉毛压暗系数。
pub const BROW_FACTOR: f32 = 0.50;
/// 鼻影椭圆相对鼻尖的横向偏移（相对眼距）。
pub const NOSE_SHADOW_OFFSET_X: f32 = 0.16;
/// 鼻影椭圆横向半径（相对眼距）。
pub const NOSE_SHADOW_RX: f32 = 0.06;
/// 鼻影椭圆纵向半径（相对眼距）。
pub const NOSE_SHADOW_RY: f32 = 0.38;
/// 鼻影压暗系数。
pub const NOSE_SHADOW_FACTOR: f32 = 0.35;
/// 发际线阴影中心相对脸框左边的比例。
pub const HAIRLINE_X: f32 = 0.50;
/// 发际线阴影中心相对脸框上边的比例。
pub const HAIRLINE_Y: f32 = 0.08;
/// 发际线阴影横向半径（相对脸宽）。
pub const HAIRLINE_RX: f32 = 0.42;
/// 发际线阴影纵向半径（相对脸高）。
pub const HAIRLINE_RY: f32 = 0.09;
/// 发际线阴影压暗系数。
pub const HAIRLINE_FACTOR: f32 = 0.35;
/// 美瞳椭圆横向半径（相对眼距）。
pub const CONTACTS_RX: f32 = 0.11;
/// 美瞳椭圆纵向半径（相对眼距）。
pub const CONTACTS_RY: f32 = 0.11;
/// 美瞳目标色（RGB）。
pub const CONTACTS_COLOR: [f32; 3] = [90.0, 110.0, 140.0];
/// 美瞳混色系数。
pub const CONTACTS_FACTOR: f32 = 0.55;
/// 暗像素权重下限：亮度不高于此值取满权重。
pub const DARK_LOW: f32 = 70.0;
/// 暗像素权重上限：亮度不低于此值取零权重。
pub const DARK_HIGH: f32 = 150.0;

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
    /// 双眼皮强度，范围 0.0..=1.0，默认 0.0；上睑褶皱线压暗。
    pub double_eyelid: f32,
    /// 眉毛强度，范围 0.0..=1.0，默认 0.0；眉毛椭圆内压暗，含暗色眉毛像素。
    pub brows: f32,
    /// 鼻影强度，范围 0.0..=1.0，默认 0.0；鼻梁两侧各一条竖向椭圆压暗。
    pub nose_shadow: f32,
    /// 发际线阴影强度，范围 0.0..=1.0，默认 0.0；额头上缘一条横向椭圆压暗。
    pub hairline_shadow: f32,
    /// 美瞳强度，范围 0.0..=1.0，默认 0.0；给暗色虹膜混入蓝灰色。
    pub contacts: f32,
}

impl Makeup {
    /// 十个参数均为 0 时为恒等操作。
    pub fn is_identity(&self) -> bool {
        self.lipstick == 0.0
            && self.blush == 0.0
            && self.eyeshadow == 0.0
            && self.contour == 0.0
            && self.highlight == 0.0
            && self.double_eyelid == 0.0
            && self.brows == 0.0
            && self.nose_shadow == 0.0
            && self.hairline_shadow == 0.0
            && self.contacts == 0.0
    }

    /// 一键妆容预设参数。
    pub fn preset() -> Self {
        Self {
            lipstick: PRESET_LIPSTICK,
            blush: PRESET_BLUSH,
            eyeshadow: PRESET_EYESHADOW,
            contour: PRESET_CONTOUR,
            highlight: PRESET_HIGHLIGHT,
            double_eyelid: PRESET_DOUBLE_EYELID,
            brows: PRESET_BROWS,
            nose_shadow: PRESET_NOSE_SHADOW,
            hairline_shadow: PRESET_HAIRLINE_SHADOW,
            contacts: PRESET_CONTACTS,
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
        || !makeup.double_eyelid.is_finite()
        || !makeup.brows.is_finite()
        || !makeup.nose_shadow.is_finite()
        || !makeup.hairline_shadow.is_finite()
        || !makeup.contacts.is_finite()
    {
        return Err("妆容参数必须是有限数值".to_string());
    }
    for (name, value) in [
        ("口红强度", makeup.lipstick),
        ("腮红强度", makeup.blush),
        ("眼影强度", makeup.eyeshadow),
        ("修容强度", makeup.contour),
        ("高光强度", makeup.highlight),
        ("双眼皮强度", makeup.double_eyelid),
        ("眉毛强度", makeup.brows),
        ("鼻影强度", makeup.nose_shadow),
        ("发际线阴影强度", makeup.hairline_shadow),
        ("美瞳强度", makeup.contacts),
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
    double_eyelid: [[f32; 4]; 2],
    brows: [[f32; 4]; 2],
    nose_shadow: [[f32; 4]; 2],
    hairline_shadow: [f32; 4],
    contacts: [[f32; 4]; 2],
}

/// 逐像素亮度（BT.601）。
fn pixel_luma(pixel: &[u8; 4]) -> f32 {
    0.299 * f32::from(pixel[0]) + 0.587 * f32::from(pixel[1]) + 0.114 * f32::from(pixel[2])
}

/// 暗像素权重：`luma <= DARK_LOW` 取 1，`luma >= DARK_HIGH` 取 0。
fn dark_weight(pixel: &[u8; 4]) -> f32 {
    ((DARK_HIGH - pixel_luma(pixel)) / (DARK_HIGH - DARK_LOW)).clamp(0.0, 1.0)
}

/// 像素 Cr（BT.601，四舍五入到 0..=255）。
fn pixel_cr(pixel: &[u8; 4]) -> f32 {
    let r = f32::from(pixel[0]);
    let g = f32::from(pixel[1]);
    let b = f32::from(pixel[2]);
    (128.0 + 0.5 * r - 0.418688 * g - 0.081312 * b)
        .round()
        .clamp(0.0, 255.0)
}

/// 按嘴部 ROI 的实际唇色（Cr 偏高像素）加权拟合口红椭圆；对比不足时回退几何椭圆。
fn fit_lipstick_ellipse(image: &RgbaImage, mouth_x: f32, mouth_y: f32, mw: f32) -> [f32; 4] {
    let fallback = [mouth_x, mouth_y, LIP_RX * mw, LIP_RY * mw];
    if mw <= 1e-3 {
        return fallback;
    }
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return fallback;
    }
    let max_x = (width - 1) as f32;
    let max_y = (height - 1) as f32;
    let x_start = (mouth_x - LIP_FIT_RX * mw).max(0.0);
    let x_end = (mouth_x + LIP_FIT_RX * mw).min(max_x);
    let y_start = (mouth_y - LIP_FIT_TOP * mw).max(0.0);
    let y_end = (mouth_y + LIP_FIT_BOTTOM * mw).min(max_y);
    if x_start > x_end || y_start > y_end {
        return fallback;
    }
    let x0 = x_start.floor() as u32;
    let x1 = x_end.ceil() as u32;
    let y0 = y_start.floor() as u32;
    let y1 = y_end.ceil() as u32;

    let mut histogram = [0u32; 256];
    for y in y0..=y1 {
        for x in x0..=x1 {
            let cr = pixel_cr(&image.get_pixel(x, y).0) as usize;
            histogram[cr.min(255)] += 1;
        }
    }
    let total = (x1 - x0 + 1) as u64 * (y1 - y0 + 1) as u64;
    let mut cumulative = 0u64;
    let mut median_cr = 0.0_f32;
    for (bucket, count) in histogram.iter().enumerate() {
        cumulative += u64::from(*count);
        if cumulative * 2 >= total {
            median_cr = bucket as f32;
            break;
        }
    }

    let mut sw = 0.0_f32;
    let mut sx = 0.0_f32;
    let mut sy = 0.0_f32;
    let mut sxx = 0.0_f32;
    let mut syy = 0.0_f32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let cr = pixel_cr(&image.get_pixel(x, y).0);
            let score = ((cr - median_cr - LIP_FIT_CR_OFFSET) / LIP_FIT_CR_RANGE).clamp(0.0, 1.0);
            if score <= 0.0 {
                continue;
            }
            let px = x as f32;
            let py = y as f32;
            sw += score;
            sx += score * px;
            sy += score * py;
            sxx += score * px * px;
            syy += score * py * py;
        }
    }
    let coverage = sw / total as f32;
    if sw <= 0.0 || coverage < LIP_FIT_MIN_COVERAGE {
        return fallback;
    }
    let cx = sx / sw;
    let cy = sy / sw;
    let vx = (sxx / sw - cx * cx).max(0.0);
    let vy = (syy / sw - cy * cy).max(0.0);
    let rx = (LIP_FIT_RX_SCALE * vx.sqrt()).clamp(LIP_FIT_MIN_RX * mw, LIP_FIT_MAX_RX * mw);
    let ry = (LIP_FIT_RY_SCALE * vy.sqrt()).clamp(LIP_FIT_MIN_RY * mw, LIP_FIT_MAX_RY * mw);
    [cx, cy, rx, ry]
}

impl FaceEllipses {
    fn from_face(face: &Face, image: &RgbaImage) -> Self {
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

        let lipstick = fit_lipstick_ellipse(image, mouth_x, mouth_y, mw);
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
        let double_eyelid = [
            [
                e0[0],
                e0[1] - EYELID_OFFSET_Y * d,
                EYELID_RX * d,
                EYELID_RY * d,
            ],
            [
                e1[0],
                e1[1] - EYELID_OFFSET_Y * d,
                EYELID_RX * d,
                EYELID_RY * d,
            ],
        ];
        let brows = [
            [
                e0[0],
                e0[1] - BROW_OFFSET_Y * d,
                BROW_RX * d,
                BROW_RY * d,
            ],
            [
                e1[0],
                e1[1] - BROW_OFFSET_Y * d,
                BROW_RX * d,
                BROW_RY * d,
            ],
        ];
        let nose_shadow_y = (e0[1] + nose[1]) * 0.5;
        let nose_shadow = [
            [
                nose[0] - NOSE_SHADOW_OFFSET_X * d,
                nose_shadow_y,
                NOSE_SHADOW_RX * d,
                NOSE_SHADOW_RY * d,
            ],
            [
                nose[0] + NOSE_SHADOW_OFFSET_X * d,
                nose_shadow_y,
                NOSE_SHADOW_RX * d,
                NOSE_SHADOW_RY * d,
            ],
        ];
        let hairline_shadow = [
            face.x + HAIRLINE_X * w,
            face.y + HAIRLINE_Y * h,
            HAIRLINE_RX * w,
            HAIRLINE_RY * h,
        ];
        let contacts = [
            [e0[0], e0[1], CONTACTS_RX * d, CONTACTS_RY * d],
            [e1[0], e1[1], CONTACTS_RX * d, CONTACTS_RY * d],
        ];
        Self {
            lipstick,
            blush,
            eyeshadow,
            contour,
            highlight,
            double_eyelid,
            brows,
            nose_shadow,
            hairline_shadow,
            contacts,
        }
    }
}

fn clamp_channel(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

/// 对图像应用妆容：恒等、无人脸或空图像时原样返回；依次叠加密容的十项效果。
pub fn apply_makeup(image: &RgbaImage, makeup: &Makeup, faces: &[Face]) -> RgbaImage {
    if makeup.is_identity() || faces.is_empty() {
        return image.clone();
    }
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return image.clone();
    }
    let geometries: Vec<FaceEllipses> = faces
        .iter()
        .map(|face| FaceEllipses::from_face(face, image))
        .collect();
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
            let dark = dark_weight(&pixel);
            let mut lipstick_w = 0.0_f32;
            let mut blush_w = 0.0_f32;
            let mut eyeshadow_w = 0.0_f32;
            let mut contour_w = 0.0_f32;
            let mut highlight_w = 0.0_f32;
            let mut double_eyelid_w = 0.0_f32;
            let mut brows_w = 0.0_f32;
            let mut nose_shadow_w = 0.0_f32;
            let mut hairline_shadow_w = 0.0_f32;
            let mut contacts_w = 0.0_f32;
            for geometry in &geometries {
                lipstick_w += ellipse_weight(px, py, geometry.lipstick);
                blush_w += max_weight(px, py, &geometry.blush);
                eyeshadow_w += max_weight(px, py, &geometry.eyeshadow);
                contour_w += max_weight(px, py, &geometry.contour);
                highlight_w += max_weight(px, py, &geometry.highlight);
                double_eyelid_w += max_weight(px, py, &geometry.double_eyelid);
                brows_w += max_weight(px, py, &geometry.brows);
                nose_shadow_w += max_weight(px, py, &geometry.nose_shadow);
                hairline_shadow_w += ellipse_weight(px, py, geometry.hairline_shadow);
                contacts_w += max_weight(px, py, &geometry.contacts);
            }
            let lipstick_w = lipstick_w.clamp(0.0, 1.0) * skin;
            let blush_w = blush_w.clamp(0.0, 1.0) * skin;
            let eyeshadow_w = eyeshadow_w.clamp(0.0, 1.0) * skin;
            let contour_w = contour_w.clamp(0.0, 1.0) * skin;
            let highlight_w = highlight_w.clamp(0.0, 1.0) * skin;
            let double_eyelid_w = double_eyelid_w.clamp(0.0, 1.0) * skin;
            let brows_w = brows_w.clamp(0.0, 1.0) * skin.max(dark);
            let nose_shadow_w = nose_shadow_w.clamp(0.0, 1.0) * skin;
            let hairline_shadow_w = hairline_shadow_w.clamp(0.0, 1.0) * skin;
            let contacts_w = contacts_w.clamp(0.0, 1.0) * dark;
            if (makeup.lipstick == 0.0 || lipstick_w <= 0.0)
                && (makeup.blush == 0.0 || blush_w <= 0.0)
                && (makeup.eyeshadow == 0.0 || eyeshadow_w <= 0.0)
                && (makeup.contour == 0.0 || contour_w <= 0.0)
                && (makeup.highlight == 0.0 || highlight_w <= 0.0)
                && (makeup.double_eyelid == 0.0 || double_eyelid_w <= 0.0)
                && (makeup.brows == 0.0 || brows_w <= 0.0)
                && (makeup.nose_shadow == 0.0 || nose_shadow_w <= 0.0)
                && (makeup.hairline_shadow == 0.0 || hairline_shadow_w <= 0.0)
                && (makeup.contacts == 0.0 || contacts_w <= 0.0)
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
            let s = makeup.double_eyelid;
            if s != 0.0 && double_eyelid_w > 0.0 {
                for channel in &mut color {
                    *channel *= 1.0 - double_eyelid_w * s * EYELID_FACTOR;
                }
            }
            let s = makeup.brows;
            if s != 0.0 && brows_w > 0.0 {
                for channel in &mut color {
                    *channel *= 1.0 - brows_w * s * BROW_FACTOR;
                }
            }
            let s = makeup.nose_shadow;
            if s != 0.0 && nose_shadow_w > 0.0 {
                for channel in &mut color {
                    *channel *= 1.0 - nose_shadow_w * s * NOSE_SHADOW_FACTOR;
                }
            }
            let s = makeup.hairline_shadow;
            if s != 0.0 && hairline_shadow_w > 0.0 {
                for channel in &mut color {
                    *channel *= 1.0 - hairline_shadow_w * s * HAIRLINE_FACTOR;
                }
            }
            let s = makeup.contacts;
            if s != 0.0 && contacts_w > 0.0 {
                for c in 0..3 {
                    color[c] += (CONTACTS_COLOR[c] - color[c]) * contacts_w * s * CONTACTS_FACTOR;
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
