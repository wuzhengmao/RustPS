//! 脸型五官液化变形：按人脸关键点的位移场 + 整图 RGBA 双线性重采样。

use image::RgbaImage;
use serde::{Deserialize, Serialize};

use super::face::Face;

/// 瘦脸/大眼/瘦鼻参数的上限（范围 0..=1）。
pub const MAX_FACE_SHAPE: f32 = 1.0;

/// 大眼椭圆支撑的横向半径（相对眼距）。
pub const EYE_RADIUS_X: f32 = 0.34;
/// 大眼椭圆支撑的纵向半径（相对眼距）。
pub const EYE_RADIUS_Y: f32 = 0.30;
/// 大眼最大放大系数。
pub const EYE_AMOUNT: f32 = 0.45;
/// 瘦鼻椭圆支撑半径（相对眼距）。
pub const NOSE_RADIUS: f32 = 0.34;
/// 瘦鼻最大收缩系数。
pub const NOSE_AMOUNT: f32 = 0.50;
/// 瘦脸支撑中心相对脸框左右边界的横向外移量（相对脸宽）。
pub const SLIM_OFFSET: f32 = 0.10;
/// 瘦脸椭圆支撑的横向半径（相对脸宽）。
pub const SLIM_RADIUS_X: f32 = 0.40;
/// 瘦脸椭圆支撑的纵向半径比例（乘鼻尖到下巴线的距离）。
pub const SLIM_RADIUS_Y: f32 = 0.60;
/// 瘦脸最大内收系数（相对脸宽）。
pub const SLIM_AMOUNT: f32 = 0.05;
/// 下巴纵向门起点（相对脸框顶部，占脸高比例）。
pub const CHIN_START: f32 = 0.85;
/// 下巴纵向峰值位置（相对脸框顶部，占脸高比例）。
pub const CHIN_PEAK: f32 = 1.00;
/// 下巴纵向支撑末端（相对脸框顶部，占脸高比例）。
pub const CHIN_END: f32 = 1.50;
/// 下巴最大纵向伸缩系数（相对脸高）。
pub const CHIN_AMOUNT: f32 = 0.04;
/// 下巴横向门半宽（相对脸宽）。
pub const CHIN_HALF_WIDTH: f32 = 0.55;

/// 颧骨椭圆中心相对脸框左右边界的横向外移量（相对脸宽）。
pub const CHEEKBONE_OFFSET: f32 = 0.09;
/// 颧骨椭圆中心相对脸框顶部的纵向位置（相对脸高）。
pub const CHEEKBONE_CENTER_Y: f32 = 0.42;
/// 颧骨椭圆支撑的横向半径（相对脸宽）。
pub const CHEEKBONE_RADIUS_X: f32 = 0.28;
/// 颧骨椭圆支撑的纵向半径（相对脸高）。
pub const CHEEKBONE_RADIUS_Y: f32 = 0.12;
/// 颧骨最大横向内收系数（相对脸宽）。
pub const CHEEKBONE_AMOUNT: f32 = 0.045;

/// 人中椭圆支撑的横向半径（相对脸宽）。
pub const PHILTRUM_RADIUS_X: f32 = 0.28;
/// 人中椭圆支撑的纵向半径（相对脸高）。
pub const PHILTRUM_RADIUS_Y: f32 = 0.14;
/// 人中最大纵向伸缩系数（相对脸高）。
pub const PHILTRUM_AMOUNT: f32 = 0.02;

/// 下颌线椭圆中心相对脸框左右边界的横向外移量（相对脸宽）。
pub const JAWLINE_OFFSET: f32 = 0.06;
/// 下颌线椭圆中心相对脸框顶部的纵向位置（相对脸高）。
pub const JAWLINE_CENTER_Y: f32 = 0.72;
/// 下颌线椭圆支撑的横向半径（相对脸宽）。
pub const JAWLINE_RADIUS_X: f32 = 0.26;
/// 下颌线椭圆支撑的纵向半径（相对脸高）。
pub const JAWLINE_RADIUS_Y: f32 = 0.14;
/// 下颌线最大横向收紧系数（相对脸宽）。
pub const JAWLINE_AMOUNT: f32 = 0.04;

/// 眉形椭圆中心相对眼中心的向上偏移（相对眼距）。
pub const BROW_OFFSET: f32 = 0.22;
/// 眉形椭圆支撑的横向半径（相对眼距）。
pub const BROW_RADIUS_X: f32 = 0.30;
/// 眉形椭圆支撑的纵向半径（相对眼距）。
pub const BROW_RADIUS_Y: f32 = 0.30;
/// 眉形最大纵向抬升系数（相对眼距）。
pub const BROW_AMOUNT: f32 = 0.07;

/// 眼距椭圆支撑的横向半径（相对眼距）。
pub const EYE_SPACING_RADIUS_X: f32 = 0.36;
/// 眼距椭圆支撑的纵向半径（相对眼距）。
pub const EYE_SPACING_RADIUS_Y: f32 = 0.30;
/// 眼距最大横向位移系数（相对眼距）。
pub const EYE_SPACING_AMOUNT: f32 = 0.08;

/// 内眼角点相对眼中心的向内偏移（相对眼距）。
pub const INNER_CORNER_OFFSET: f32 = 0.24;
/// 内眼角圆形支撑半径（相对眼距）。
pub const INNER_CORNER_RADIUS: f32 = 0.14;
/// 开眼角最大横向位移系数（相对眼距）。
pub const INNER_CORNER_AMOUNT: f32 = 0.05;

/// 外眼角点相对眼中心的向外偏移（相对眼距）。
pub const OUTER_CORNER_OFFSET: f32 = 0.24;
/// 外眼角圆形支撑半径（相对眼距）。
pub const OUTER_CORNER_RADIUS: f32 = 0.15;
/// 眼尾最大纵向位移系数（相对眼距）。
pub const OUTER_CORNER_AMOUNT: f32 = 0.06;

/// 眼睑下至椭圆中心相对眼中心的向下偏移（相对眼距）。
pub const LOWER_LID_OFFSET: f32 = 0.22;
/// 眼睑下至椭圆支撑的横向半径（相对眼距）。
pub const LOWER_LID_RADIUS_X: f32 = 0.24;
/// 眼睑下至椭圆支撑的纵向半径（相对眼距）。
pub const LOWER_LID_RADIUS_Y: f32 = 0.12;
/// 眼睑下至最大纵向位移系数（相对眼距）。
pub const LOWER_LID_AMOUNT: f32 = 0.05;

/// 卧蚕椭圆中心相对眼中心的向下偏移（相对眼距）。
pub const AEGYO_SAL_OFFSET: f32 = 0.20;
/// 卧蚕椭圆支撑的横向半径（相对眼距）。
pub const AEGYO_SAL_RADIUS_X: f32 = 0.30;
/// 卧蚕椭圆支撑的纵向半径（相对眼距）。
pub const AEGYO_SAL_RADIUS_Y: f32 = 0.09;
/// 卧蚕最大径向扩张系数。
pub const AEGYO_SAL_AMOUNT: f32 = 0.45;

/// 眼袋椭圆中心相对眼中心的向下偏移（相对眼距）。
pub const EYE_BAGS_OFFSET: f32 = 0.32;
/// 眼袋椭圆支撑的横向半径（相对眼距）。
pub const EYE_BAGS_RADIUS_X: f32 = 0.28;
/// 眼袋椭圆支撑的纵向半径（相对眼距）。
pub const EYE_BAGS_RADIUS_Y: f32 = 0.12;
/// 眼袋最大径向收缩系数。
pub const EYE_BAGS_AMOUNT: f32 = 0.30;

/// 鼻翼椭圆中心相对鼻尖的横向偏移（相对眼距）。
pub const ALAR_OFFSET_X: f32 = 0.30;
/// 鼻翼椭圆中心相对鼻尖的纵向偏移（相对眼距）。
pub const ALAR_OFFSET_Y: f32 = 0.06;
/// 鼻翼椭圆支撑的横向半径（相对眼距）。
pub const ALAR_RADIUS_X: f32 = 0.22;
/// 鼻翼椭圆支撑的纵向半径（相对眼距）。
pub const ALAR_RADIUS_Y: f32 = 0.16;
/// 鼻翼最大横向位移系数（相对眼距）。
pub const ALAR_AMOUNT: f32 = 0.06;

/// 鼻梁椭圆支撑的横向半径（相对眼距）。
pub const NOSE_LENGTH_RADIUS_X: f32 = 0.34;
/// 鼻梁椭圆支撑的纵向半径（相对眼距）。
pub const NOSE_LENGTH_RADIUS_Y: f32 = 0.38;
/// 鼻梁最大纵向位移系数（相对眼距）。
pub const NOSE_LENGTH_AMOUNT: f32 = 0.05;

/// 嘴角圆形支撑半径（相对眼距）。
pub const MOUTH_CORNER_RADIUS: f32 = 0.20;
/// 嘴角最大纵向位移系数（相对眼距）。
pub const MOUTH_CORNER_AMOUNT: f32 = 0.05;

/// 唇部椭圆支撑的横向半径（相对眼距）。
pub const LIPS_RADIUS_X: f32 = 0.45;
/// 唇部椭圆支撑的纵向半径（相对眼距）。
pub const LIPS_RADIUS_Y: f32 = 0.14;
/// 唇部最大径向伸缩系数。
pub const LIPS_AMOUNT: f32 = 0.35;

/// 额头纵向门峰值位置（相对脸框顶部，占脸高比例）。
pub const FOREHEAD_PEAK: f32 = 0.04;
/// 额头纵向门下缘位置（相对脸框顶部，占脸高比例）。
pub const FOREHEAD_BOTTOM: f32 = 0.20;
/// 额头纵向门上缘相对脸框顶部的向上偏移（占脸高比例）。
pub const FOREHEAD_TOP: f32 = 0.35;
/// 额头横向门半宽（相对脸宽）。
pub const FOREHEAD_HALF_WIDTH: f32 = 0.80;
/// 额头最大纵向位移系数（相对脸高）。
pub const FOREHEAD_AMOUNT: f32 = 0.04;

/// 发际线窄带中心相对脸框顶部的纵向位置（占脸高比例）。
pub const HAIRLINE_CENTER_Y: f32 = 0.06;
/// 发际线窄带半高（相对脸高）。
pub const HAIRLINE_HALF_HEIGHT: f32 = 0.10;
/// 发际线横向门半宽（相对脸宽）。
pub const HAIRLINE_HALF_WIDTH: f32 = 0.70;
/// 发际线最大纵向位移系数（相对脸高）。
pub const HAIRLINE_AMOUNT: f32 = 0.02;

/// 太阳穴椭圆中心相对脸框左右边界的横向外移量（相对脸宽）。
pub const TEMPLE_OFFSET: f32 = 0.06;
/// 太阳穴椭圆中心相对脸框顶部的纵向位置（占脸高比例）。
pub const TEMPLE_CENTER_Y: f32 = 0.24;
/// 太阳穴椭圆支撑的横向半径（相对脸宽）。
pub const TEMPLE_RADIUS_X: f32 = 0.20;
/// 太阳穴椭圆支撑的纵向半径（相对脸高）。
pub const TEMPLE_RADIUS_Y: f32 = 0.14;
/// 太阳穴最大横向内收系数（相对脸宽）。
pub const TEMPLE_AMOUNT: f32 = 0.04;

/// 颅顶纵向门峰值位置（相对脸框顶部，占脸高比例）。
pub const CROWN_PEAK: f32 = 0.18;
/// 颅顶纵向门下缘位置（相对脸框顶部，占脸高比例）。
pub const CROWN_BOTTOM: f32 = 0.02;
/// 颅顶纵向门上缘相对脸框顶部的向上偏移（占脸高比例）。
pub const CROWN_TOP: f32 = 0.50;
/// 颅顶横向门半宽（相对脸宽）。
pub const CROWN_HALF_WIDTH: f32 = 0.70;
/// 颅顶最大纵向位移系数（相对脸高）。
pub const CROWN_AMOUNT: f32 = 0.045;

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
    /// 颧骨，范围 -1.0..=1.0，默认 0.0（正值内收、负值外扩）。
    pub cheekbones: f32,
    /// 人中，范围 -1.0..=1.0，默认 0.0（正值缩短、负值拉长）。
    pub philtrum: f32,
    /// 下颌线，范围 -1.0..=1.0，默认 0.0（正值收紧、负值外扩）。
    pub jawline: f32,
    /// 眉形，范围 -1.0..=1.0，默认 0.0（正值抬高、负值压低）。
    pub brows: f32,
    /// 眼距，范围 -1.0..=1.0，默认 0.0（正值拉大、负值拉近）。
    pub eye_spacing: f32,
    /// 开眼角，范围 -1.0..=1.0，默认 0.0（正值开大、负值闭合）。
    pub inner_corner: f32,
    /// 眼尾，范围 -1.0..=1.0，默认 0.0（正值上扬、负值下垂）。
    pub outer_corner: f32,
    /// 眼睑下至，范围 -1.0..=1.0，默认 0.0（正值下移、负值上提）。
    pub lower_lid: f32,
    /// 卧蚕，范围 -1.0..=1.0，默认 0.0（正值加厚、负值减薄）。
    pub aegyo_sal: f32,
    /// 眼袋，范围 -1.0..=1.0，默认 0.0（正值收紧、负值加重）。
    pub eye_bags: f32,
    /// 鼻翼，范围 -1.0..=1.0，默认 0.0（正值加宽、负值收窄）。
    pub nose_width: f32,
    /// 鼻梁，范围 -1.0..=1.0，默认 0.0（正值拉长、负值缩短）。
    pub nose_length: f32,
    /// 嘴角，范围 -1.0..=1.0，默认 0.0（正值上扬、负值下垂）。
    pub mouth_corner: f32,
    /// 唇厚，范围 -1.0..=1.0，默认 0.0（正值加厚、负值减薄）。
    pub lips: f32,
    /// 额头高度，范围 -1.0..=1.0，默认 0.0（正值抬高前额、负值压低）。
    pub forehead_height: f32,
    /// 发际线，范围 -1.0..=1.0，默认 0.0（正值上移、负值下移）。
    pub hairline: f32,
    /// 太阳穴，范围 -1.0..=1.0，默认 0.0（正值内收、负值外扩）。
    pub temples: f32,
    /// 颅顶高度，范围 -1.0..=1.0，默认 0.0（正值抬高、负值压低）。
    pub crown: f32,
}

impl FaceShape {
    /// 二十二个参数均为 0 时为恒等操作。
    pub fn is_identity(&self) -> bool {
        self.slim_face == 0.0
            && self.big_eyes == 0.0
            && self.slim_nose == 0.0
            && self.chin == 0.0
            && self.cheekbones == 0.0
            && self.philtrum == 0.0
            && self.jawline == 0.0
            && self.brows == 0.0
            && self.eye_spacing == 0.0
            && self.inner_corner == 0.0
            && self.outer_corner == 0.0
            && self.lower_lid == 0.0
            && self.aegyo_sal == 0.0
            && self.eye_bags == 0.0
            && self.nose_width == 0.0
            && self.nose_length == 0.0
            && self.mouth_corner == 0.0
            && self.lips == 0.0
            && self.forehead_height == 0.0
            && self.hairline == 0.0
            && self.temples == 0.0
            && self.crown == 0.0
    }
}

/// 校验脸型参数：非有限值或超出允许范围时返回中文错误消息。
pub fn validate_face_shape(shape: &FaceShape) -> Result<(), String> {
    if !shape.slim_face.is_finite()
        || !shape.big_eyes.is_finite()
        || !shape.slim_nose.is_finite()
        || !shape.chin.is_finite()
        || !shape.cheekbones.is_finite()
        || !shape.philtrum.is_finite()
        || !shape.jawline.is_finite()
        || !shape.brows.is_finite()
        || !shape.eye_spacing.is_finite()
        || !shape.inner_corner.is_finite()
        || !shape.outer_corner.is_finite()
        || !shape.lower_lid.is_finite()
        || !shape.aegyo_sal.is_finite()
        || !shape.eye_bags.is_finite()
        || !shape.nose_width.is_finite()
        || !shape.nose_length.is_finite()
        || !shape.mouth_corner.is_finite()
        || !shape.lips.is_finite()
        || !shape.forehead_height.is_finite()
        || !shape.hairline.is_finite()
        || !shape.temples.is_finite()
        || !shape.crown.is_finite()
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
    for (name, value) in [
        ("下巴", shape.chin),
        ("颧骨强度", shape.cheekbones),
        ("人中强度", shape.philtrum),
        ("下颌线强度", shape.jawline),
        ("眉形强度", shape.brows),
        ("眼距强度", shape.eye_spacing),
        ("开眼角强度", shape.inner_corner),
        ("眼尾强度", shape.outer_corner),
        ("眼睑下至强度", shape.lower_lid),
        ("卧蚕强度", shape.aegyo_sal),
        ("眼袋强度", shape.eye_bags),
        ("鼻翼强度", shape.nose_width),
        ("鼻梁强度", shape.nose_length),
        ("嘴角强度", shape.mouth_corner),
        ("唇厚强度", shape.lips),
        ("额头高度强度", shape.forehead_height),
        ("发际线强度", shape.hairline),
        ("太阳穴强度", shape.temples),
        ("颅顶高度强度", shape.crown),
    ] {
        if !(-1.0..=1.0).contains(&value) {
            return Err(format!("{name} {value} 超出允许范围 [-1, 1]"));
        }
    }
    Ok(())
}

/// 衰减函数：`(1 − v)²`（`v < 1`），否则 0，其中 `v` 为归一化半径平方。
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

/// 把单张脸的二十二个特征位移累加到像素 `(px, py)` 的位移场 `out`。
fn face_displacement(px: f32, py: f32, shape: &FaceShape, face: &Face, out: &mut [f32; 2]) {
    let w = face.width;
    let h = face.height;
    if w <= 0.0 || h <= 0.0 {
        return;
    }

    let e0 = face.landmarks[0];
    let e1 = face.landmarks[1];
    let nose = face.landmarks[2];
    let eye_dx = e1[0] - e0[0];
    let eye_dy = e1[1] - e0[1];
    let eye_distance = (eye_dx * eye_dx + eye_dy * eye_dy).sqrt();

    if eye_distance > 1e-3 {
        // 大眼：左右眼各一个椭圆支撑，径向放大。
        if shape.big_eyes != 0.0 {
            let rx = EYE_RADIUS_X * eye_distance;
            let ry = EYE_RADIUS_Y * eye_distance;
            let amount = EYE_AMOUNT * shape.big_eyes;
            for eye in [e0, e1] {
                let ox = px - eye[0];
                let oy = py - eye[1];
                let v = (ox / rx).powi(2) + (oy / ry).powi(2);
                let weight = amount * falloff(v);
                out[0] += ox * weight;
                out[1] += oy * weight;
            }
        }

        // 瘦鼻：绕鼻尖竖轴水平收缩，中线连续无接缝。
        if shape.slim_nose != 0.0 {
            let radius = NOSE_RADIUS * eye_distance;
            let ox = px - nose[0];
            let oy = py - nose[1];
            let v = (ox / radius).powi(2) + (oy / radius).powi(2);
            out[0] += -ox * NOSE_AMOUNT * shape.slim_nose * falloff(v);
        }

        // 眉形：每眼上方各一个椭圆支撑，纵向抬升/压低。
        if shape.brows != 0.0 {
            let rx = BROW_RADIUS_X * eye_distance;
            let ry = BROW_RADIUS_Y * eye_distance;
            let amount = shape.brows * BROW_AMOUNT * eye_distance;
            for eye in [e0, e1] {
                let ox = px - eye[0];
                let oy = py - (eye[1] - BROW_OFFSET * eye_distance);
                let v = (ox / rx).powi(2) + (oy / ry).powi(2);
                out[1] += -amount * falloff(v);
            }
        }

        // 眼部六项以下列按 x 排序的左右眼为基准（正值方向见需求 §2.43）。
        let (e_l, e_r) = if e0[0] <= e1[0] { (e0, e1) } else { (e1, e0) };
        let d = eye_distance;
        let span_x = e_r[0] - e_l[0];
        let span_y = e_r[1] - e_l[1];

        // 眼距：左右两椭圆横向反向位移，正值拉大眼距。
        if shape.eye_spacing != 0.0 {
            let rx = EYE_SPACING_RADIUS_X * d;
            let ry = EYE_SPACING_RADIUS_Y * d;
            let amount = EYE_SPACING_AMOUNT * d * shape.eye_spacing;
            let v_l = ((px - e_l[0]) / rx).powi(2) + ((py - e_l[1]) / ry).powi(2);
            let v_r = ((px - e_r[0]) / rx).powi(2) + ((py - e_r[1]) / ry).powi(2);
            out[0] += amount * (falloff(v_r) - falloff(v_l));
        }

        // 开眼角：两内眼角各自圆形支撑横向位移。
        if shape.inner_corner != 0.0 {
            let i_l = [
                e_l[0] + span_x * INNER_CORNER_OFFSET,
                e_l[1] + span_y * INNER_CORNER_OFFSET,
            ];
            let i_r = [
                e_r[0] - span_x * INNER_CORNER_OFFSET,
                e_r[1] - span_y * INNER_CORNER_OFFSET,
            ];
            let radius = INNER_CORNER_RADIUS * d;
            let amount = INNER_CORNER_AMOUNT * d * shape.inner_corner;
            let v_l = ((px - i_l[0]).powi(2) + (py - i_l[1]).powi(2)) / (radius * radius);
            let v_r = ((px - i_r[0]).powi(2) + (py - i_r[1]).powi(2)) / (radius * radius);
            out[0] += amount * (falloff(v_l) - falloff(v_r));
        }

        // 眼尾：两外眼角各自圆形支撑纵向位移，正值上移。
        if shape.outer_corner != 0.0 {
            let o_l = [
                e_l[0] - span_x * OUTER_CORNER_OFFSET,
                e_l[1] - span_y * OUTER_CORNER_OFFSET,
            ];
            let o_r = [
                e_r[0] + span_x * OUTER_CORNER_OFFSET,
                e_r[1] + span_y * OUTER_CORNER_OFFSET,
            ];
            let radius = OUTER_CORNER_RADIUS * d;
            let amount = -OUTER_CORNER_AMOUNT * d * shape.outer_corner;
            let v_l = ((px - o_l[0]).powi(2) + (py - o_l[1]).powi(2)) / (radius * radius);
            let v_r = ((px - o_r[0]).powi(2) + (py - o_r[1]).powi(2)) / (radius * radius);
            out[1] += amount * (falloff(v_l) + falloff(v_r));
        }

        // 眼睑下至：每眼下睑椭圆带纵向位移，正值下移。
        if shape.lower_lid != 0.0 {
            let rx = LOWER_LID_RADIUS_X * d;
            let ry = LOWER_LID_RADIUS_Y * d;
            let amount = LOWER_LID_AMOUNT * d * shape.lower_lid;
            for eye in [e_l, e_r] {
                let ox = px - eye[0];
                let oy = py - (eye[1] + LOWER_LID_OFFSET * d);
                let v = (ox / rx).powi(2) + (oy / ry).powi(2);
                out[1] += amount * falloff(v);
            }
        }

        // 卧蚕：每眼下睑椭圆带径向向外扩张，正值加厚。
        if shape.aegyo_sal != 0.0 {
            let rx = AEGYO_SAL_RADIUS_X * d;
            let ry = AEGYO_SAL_RADIUS_Y * d;
            for eye in [e_l, e_r] {
                let ox = px - eye[0];
                let oy = py - (eye[1] + AEGYO_SAL_OFFSET * d);
                let v = (ox / rx).powi(2) + (oy / ry).powi(2);
                let k = AEGYO_SAL_AMOUNT * shape.aegyo_sal * falloff(v);
                out[0] += ox * k;
                out[1] += oy * k;
            }
        }

        // 眼袋：每眼下睑袋区椭圆径向向中心收缩，正值收紧。
        if shape.eye_bags != 0.0 {
            let rx = EYE_BAGS_RADIUS_X * d;
            let ry = EYE_BAGS_RADIUS_Y * d;
            for eye in [e_l, e_r] {
                let ox = px - eye[0];
                let oy = py - (eye[1] + EYE_BAGS_OFFSET * d);
                let v = (ox / rx).powi(2) + (oy / ry).powi(2);
                let k = -EYE_BAGS_AMOUNT * shape.eye_bags * falloff(v);
                out[0] += ox * k;
                out[1] += oy * k;
            }
        }

        // 鼻翼：左右鼻翼各一个椭圆支撑，横向反向外移/内移，正值加宽。
        if shape.nose_width != 0.0 {
            let rx = ALAR_RADIUS_X * d;
            let ry = ALAR_RADIUS_Y * d;
            let amount = ALAR_AMOUNT * d * shape.nose_width;
            let center_y = nose[1] + ALAR_OFFSET_Y * d;
            let left_x = nose[0] - ALAR_OFFSET_X * d;
            let right_x = nose[0] + ALAR_OFFSET_X * d;
            let v_l = ((px - left_x) / rx).powi(2) + ((py - center_y) / ry).powi(2);
            let v_r = ((px - right_x) / rx).powi(2) + ((py - center_y) / ry).powi(2);
            out[0] += amount * (falloff(v_r) - falloff(v_l));
        }

        // 鼻梁：鼻尖椭圆支撑纵向位移，正值下移拉长。
        if shape.nose_length != 0.0 {
            let rx = NOSE_LENGTH_RADIUS_X * d;
            let ry = NOSE_LENGTH_RADIUS_Y * d;
            let ox = px - nose[0];
            let oy = py - nose[1];
            let v = (ox / rx).powi(2) + (oy / ry).powi(2);
            out[1] += NOSE_LENGTH_AMOUNT * d * shape.nose_length * falloff(v);
        }

        // 嘴角：左右嘴角各一个圆形支撑纵向位移，正值上移上扬。
        if shape.mouth_corner != 0.0 {
            let radius = MOUTH_CORNER_RADIUS * d;
            let amount = -MOUTH_CORNER_AMOUNT * d * shape.mouth_corner;
            for corner in [face.landmarks[3], face.landmarks[4]] {
                let ox = px - corner[0];
                let oy = py - corner[1];
                let v = (ox * ox + oy * oy) / (radius * radius);
                out[1] += amount * falloff(v);
            }
        }

        // 唇厚：以嘴中点为中心的椭圆纵向径向伸缩，正值加厚。
        if shape.lips != 0.0 {
            let left_mouth = face.landmarks[3];
            let right_mouth = face.landmarks[4];
            let center_x = (left_mouth[0] + right_mouth[0]) * 0.5;
            let center_y = (left_mouth[1] + right_mouth[1]) * 0.5;
            let rx = LIPS_RADIUS_X * d;
            let ry = LIPS_RADIUS_Y * d;
            let ox = px - center_x;
            let oy = py - center_y;
            let v = (ox / rx).powi(2) + (oy / ry).powi(2);
            let k = LIPS_AMOUNT * shape.lips * falloff(v);
            out[1] += oy * k;
        }
    }

    // 瘦脸：左右脸颊外侧各一个椭圆支撑，向人脸中心内收。
    if shape.slim_face != 0.0 {
        let y_bottom = face.y + CHIN_PEAK * h;
        let y_mid = (nose[1] + y_bottom) * 0.5;
        let rx = SLIM_RADIUS_X * w;
        let ry = SLIM_RADIUS_Y * (y_bottom - nose[1]);
        let amount = SLIM_AMOUNT * w * shape.slim_face;
        let left_x = face.x - SLIM_OFFSET * w;
        let ox = px - left_x;
        let oy = py - y_mid;
        let v = (ox / rx).powi(2) + (oy / ry).powi(2);
        out[0] += amount * falloff(v);
        let right_x = face.x + (1.0 + SLIM_OFFSET) * w;
        let ox = px - right_x;
        let v = (ox / rx).powi(2) + (oy / ry).powi(2);
        out[0] -= amount * falloff(v);
    }

    // 下巴：横向门 × 纵向门，仅在下巴线下方纵向拉伸/缩短。
    if shape.chin != 0.0 {
        let center_x = face.x + 0.5 * w;
        let horizontal = falloff(((px - center_x) / (CHIN_HALF_WIDTH * w)).powi(2));
        let y_start = face.y + CHIN_START * h;
        let y_peak = face.y + CHIN_PEAK * h;
        let y_end = face.y + CHIN_END * h;
        let vertical = if py <= y_start || py >= y_end {
            0.0
        } else if py <= y_peak {
            smoothstep((py - y_start) / (y_peak - y_start))
        } else {
            1.0 - smoothstep((py - y_peak) / (y_end - y_peak))
        };
        out[1] += shape.chin * CHIN_AMOUNT * h * vertical * horizontal;
    }

    // 颧骨：左右脸侧各一个椭圆支撑，正值向脸中心内收。
    if shape.cheekbones != 0.0 {
        let rx = CHEEKBONE_RADIUS_X * w;
        let ry = CHEEKBONE_RADIUS_Y * h;
        let amount = CHEEKBONE_AMOUNT * w * shape.cheekbones;
        let y_center = face.y + CHEEKBONE_CENTER_Y * h;
        let left_x = face.x - CHEEKBONE_OFFSET * w;
        let ox = px - left_x;
        let oy = py - y_center;
        let v = (ox / rx).powi(2) + (oy / ry).powi(2);
        out[0] += amount * falloff(v);
        let right_x = face.x + (1.0 + CHEEKBONE_OFFSET) * w;
        let ox = px - right_x;
        let v = (ox / rx).powi(2) + (oy / ry).powi(2);
        out[0] -= amount * falloff(v);
    }

    // 人中：围绕嘴角中点纵向伸缩，正值上移缩短。
    if shape.philtrum != 0.0 {
        let left_mouth = face.landmarks[3];
        let right_mouth = face.landmarks[4];
        let center_x = (left_mouth[0] + right_mouth[0]) * 0.5;
        let center_y = (left_mouth[1] + right_mouth[1]) * 0.5;
        let rx = PHILTRUM_RADIUS_X * w;
        let ry = PHILTRUM_RADIUS_Y * h;
        let ox = px - center_x;
        let oy = py - center_y;
        let v = (ox / rx).powi(2) + (oy / ry).powi(2);
        out[1] += -shape.philtrum * PHILTRUM_AMOUNT * h * falloff(v);
    }

    // 下颌线：左右下颌各一个椭圆支撑，正值向脸中心收紧。
    if shape.jawline != 0.0 {
        let rx = JAWLINE_RADIUS_X * w;
        let ry = JAWLINE_RADIUS_Y * h;
        let amount = JAWLINE_AMOUNT * w * shape.jawline;
        let y_center = face.y + JAWLINE_CENTER_Y * h;
        let left_x = face.x - JAWLINE_OFFSET * w;
        let ox = px - left_x;
        let oy = py - y_center;
        let v = (ox / rx).powi(2) + (oy / ry).powi(2);
        out[0] += amount * falloff(v);
        let right_x = face.x + (1.0 + JAWLINE_OFFSET) * w;
        let ox = px - right_x;
        let v = (ox / rx).powi(2) + (oy / ry).powi(2);
        out[0] -= amount * falloff(v);
    }

    // 额头高度：横向门 × 纵向门，仅在前额区域上移/下移。
    if shape.forehead_height != 0.0 {
        let cx = face.x + 0.5 * w;
        let horizontal = falloff(((px - cx) / (FOREHEAD_HALF_WIDTH * w)).powi(2));
        let y_top = face.y - FOREHEAD_TOP * h;
        let y_peak = face.y + FOREHEAD_PEAK * h;
        let y_bottom = face.y + FOREHEAD_BOTTOM * h;
        let vertical = if py <= y_top || py >= y_bottom {
            0.0
        } else if py <= y_peak {
            smoothstep((py - y_top) / (y_peak - y_top))
        } else {
            1.0 - smoothstep((py - y_peak) / (y_bottom - y_peak))
        };
        out[1] += -shape.forehead_height * FOREHEAD_AMOUNT * h * vertical * horizontal;
    }

    // 发际线：横向门 × 窄带纵向门，沿发际线窄带上下移动。
    if shape.hairline != 0.0 {
        let cx = face.x + 0.5 * w;
        let horizontal = falloff(((px - cx) / (HAIRLINE_HALF_WIDTH * w)).powi(2));
        let cy = face.y + HAIRLINE_CENTER_Y * h;
        let half = HAIRLINE_HALF_HEIGHT * h;
        let d = (py - cy).abs();
        let vertical = if d >= half {
            0.0
        } else {
            smoothstep(1.0 - d / half)
        };
        out[1] += -shape.hairline * HAIRLINE_AMOUNT * h * vertical * horizontal;
    }

    // 太阳穴：左右太阳穴各一个椭圆支撑，正值向脸中心内收。
    if shape.temples != 0.0 {
        let rx = TEMPLE_RADIUS_X * w;
        let ry = TEMPLE_RADIUS_Y * h;
        let amount = TEMPLE_AMOUNT * w * shape.temples;
        let y_center = face.y + TEMPLE_CENTER_Y * h;
        let left_x = face.x - TEMPLE_OFFSET * w;
        let ox = px - left_x;
        let oy = py - y_center;
        let v = (ox / rx).powi(2) + (oy / ry).powi(2);
        out[0] += amount * falloff(v);
        let right_x = face.x + (1.0 + TEMPLE_OFFSET) * w;
        let ox = px - right_x;
        let v = (ox / rx).powi(2) + (oy / ry).powi(2);
        out[0] -= amount * falloff(v);
    }

    // 颅顶高度：横向门 × 头顶纵向门，仅在头顶区域上移/下移。
    if shape.crown != 0.0 {
        let cx = face.x + 0.5 * w;
        let horizontal = falloff(((px - cx) / (CROWN_HALF_WIDTH * w)).powi(2));
        let y_top = face.y - CROWN_TOP * h;
        let y_peak = face.y - CROWN_PEAK * h;
        let y_bottom = face.y - CROWN_BOTTOM * h;
        let vertical = if py <= y_top || py >= y_bottom {
            0.0
        } else if py <= y_peak {
            smoothstep((py - y_top) / (y_peak - y_top))
        } else {
            1.0 - smoothstep((py - y_peak) / (y_bottom - y_peak))
        };
        out[1] += -shape.crown * CROWN_AMOUNT * h * vertical * horizontal;
    }
}

/// 计算像素 `(px, py)` 处的脸型变形位移 `[dx, dy]`，按顺序累加所有脸。
pub fn face_warp_displacement(px: f32, py: f32, shape: &FaceShape, faces: &[Face]) -> [f32; 2] {
    let mut out = [0.0_f32; 2];
    for face in faces {
        face_displacement(px, py, shape, face, &mut out);
    }
    out
}

/// 对图像应用脸型五官变形：逐像素累加所有脸的位移场后做整图 RGBA 双线性重采样。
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
            let [dx, dy] = face_warp_displacement(px, py, shape, faces);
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
