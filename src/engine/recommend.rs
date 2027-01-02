//! 脸型五官推荐：按人脸框与 5 个关键点比例计算 7 项脸型建议值，量化到 0.05。

use super::face::Face;
use super::face_shape::FaceShape;

/// 推荐值量化步长。
pub const RECOMMEND_STEP: f32 = 0.05;
/// 脸型宽高比目标值与跨度（驱动瘦脸）。
pub const RECOMMEND_ASPECT_TARGET: f32 = 0.72;
pub const RECOMMEND_ASPECT_SPAN: f32 = 0.18;
/// 眼距占脸宽比目标值与跨度。
pub const RECOMMEND_EYE_SPACING_TARGET: f32 = 0.42;
pub const RECOMMEND_EYE_SPACING_SPAN: f32 = 0.16;
/// 眼线距脸顶占脸高比目标值与跨度（驱动额头高度）。
pub const RECOMMEND_EYE_HEIGHT_TARGET: f32 = 0.36;
pub const RECOMMEND_EYE_HEIGHT_SPAN: f32 = 0.12;
/// 嘴角到脸底占脸高比目标值与跨度（驱动下巴）。
pub const RECOMMEND_CHIN_TARGET: f32 = 0.26;
pub const RECOMMEND_CHIN_SPAN: f32 = 0.12;
/// 鼻尖在眼线与嘴角之间的纵向位置目标值与跨度（驱动鼻梁）。
pub const RECOMMEND_NOSE_RATIO_TARGET: f32 = 0.55;
pub const RECOMMEND_NOSE_RATIO_SPAN: f32 = 0.25;
/// 鼻尖到嘴角占脸高比目标值与跨度（驱动人中）。
pub const RECOMMEND_PHILTRUM_TARGET: f32 = 0.17;
pub const RECOMMEND_PHILTRUM_SPAN: f32 = 0.12;
/// 嘴角横向间距占脸宽比目标值与跨度（驱动唇厚）。
pub const RECOMMEND_MOUTH_WIDTH_TARGET: f32 = 0.38;
pub const RECOMMEND_MOUTH_WIDTH_SPAN: f32 = 0.20;

/// 按 0.05 步长就近取整，保留两位小数，并把 -0.0 规范为 0.0。
fn snap(value: f32) -> f32 {
    let v = (value / RECOMMEND_STEP).round() * RECOMMEND_STEP;
    let v = (v * 100.0).round() / 100.0;
    if v == 0.0 {
        0.0
    } else {
        v
    }
}

/// 按人脸框与关键点比例计算 7 项脸型建议值，其余 15 项为 0；退化人脸返回全 0。
pub fn recommend_face_shape(face: &Face) -> FaceShape {
    let [e0, e1, nose, m0, m1] = face.landmarks;
    let eye_y = (e0[1] + e1[1]) * 0.5;
    let mouth_y = (m0[1] + m1[1]) * 0.5;
    let dx = e1[0] - e0[0];
    let dy = e1[1] - e0[1];
    let d = (dx * dx + dy * dy).sqrt();
    if face.width <= 1e-3 || face.height <= 1e-3 || d <= 1e-3 || mouth_y - eye_y <= 1e-3 {
        return FaceShape::default();
    }

    let aspect = face.width / face.height;
    let eye_spacing_ratio = d / face.width;
    let eye_height = (eye_y - face.y) / face.height;
    let nose_ratio = (nose[1] - eye_y) / (mouth_y - eye_y);
    let philtrum_ratio = (mouth_y - nose[1]) / face.height;
    let chin_ratio = (face.y + face.height - mouth_y) / face.height;
    let mouth_width = (m1[0] - m0[0]).abs() / face.width;

    let slim_face = snap(
        ((aspect - RECOMMEND_ASPECT_TARGET) / RECOMMEND_ASPECT_SPAN).clamp(0.0, 1.0),
    );
    let eye_spacing = snap(
        ((RECOMMEND_EYE_SPACING_TARGET - eye_spacing_ratio) / RECOMMEND_EYE_SPACING_SPAN)
            .clamp(-1.0, 1.0),
    );
    let forehead_height = snap(
        ((RECOMMEND_EYE_HEIGHT_TARGET - eye_height) / RECOMMEND_EYE_HEIGHT_SPAN).clamp(-1.0, 1.0),
    );
    let chin = snap(
        ((RECOMMEND_CHIN_TARGET - chin_ratio) / RECOMMEND_CHIN_SPAN).clamp(-1.0, 1.0),
    );
    let nose_length = snap(
        ((RECOMMEND_NOSE_RATIO_TARGET - nose_ratio) / RECOMMEND_NOSE_RATIO_SPAN).clamp(-1.0, 1.0),
    );
    let philtrum = snap(
        ((philtrum_ratio - RECOMMEND_PHILTRUM_TARGET) / RECOMMEND_PHILTRUM_SPAN).clamp(-1.0, 1.0),
    );
    let lips = snap(
        ((RECOMMEND_MOUTH_WIDTH_TARGET - mouth_width) / RECOMMEND_MOUTH_WIDTH_SPAN)
            .clamp(-1.0, 1.0),
    );

    FaceShape {
        slim_face,
        eye_spacing,
        forehead_height,
        chin,
        nose_length,
        philtrum,
        lips,
        ..FaceShape::default()
    }
}

/// 把推荐值合并进当前脸型：只覆盖 7 个推荐字段，其余 15 个字段保持原值。
pub fn merge_recommendation(current: FaceShape, recommended: &FaceShape) -> FaceShape {
    FaceShape {
        slim_face: recommended.slim_face,
        eye_spacing: recommended.eye_spacing,
        forehead_height: recommended.forehead_height,
        chin: recommended.chin,
        nose_length: recommended.nose_length,
        philtrum: recommended.philtrum,
        lips: recommended.lips,
        ..current
    }
}
