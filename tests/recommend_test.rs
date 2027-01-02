use rustps::engine::recommend::{merge_recommendation, recommend_face_shape};
use rustps::engine::{Face, FaceShape, validate_face_shape};

const FACE: Face = Face {
    x: 20.0,
    y: 10.0,
    width: 40.0,
    height: 48.0,
    confidence: 0.99,
    landmarks: [[30.0, 30.0], [50.0, 30.0], [40.0, 38.0], [33.0, 50.0], [47.0, 50.0]],
};

fn face_with(width: f32, height: f32, landmarks: [[f32; 2]; 5]) -> Face {
    Face {
        width,
        height,
        landmarks,
        ..FACE
    }
}

fn assert_close(actual: f32, expected: f32, label: &str) {
    assert!(
        (actual - expected).abs() < 1e-4,
        "{label}: expected {expected}, got {actual}"
    );
}

const RECOMMENDED: [(&str, f32); 7] = [
    ("slim_face", 0.65),
    ("eye_spacing", -0.50),
    ("forehead_height", -0.45),
    ("chin", 0.80),
    ("nose_length", 0.60),
    ("philtrum", 0.65),
    ("lips", 0.15),
];

#[test]
fn recommend_default_face_matches_design() {
    let recommended = recommend_face_shape(&FACE);
    for (name, expected) in RECOMMENDED {
        let actual = match name {
            "slim_face" => recommended.slim_face,
            "eye_spacing" => recommended.eye_spacing,
            "forehead_height" => recommended.forehead_height,
            "chin" => recommended.chin,
            "nose_length" => recommended.nose_length,
            "philtrum" => recommended.philtrum,
            "lips" => recommended.lips,
            other => panic!("unknown field {other}"),
        };
        assert_close(actual, expected, name);
    }
    assert!(!recommended.is_identity(), "推荐结果不应全为 0");
    assert!(validate_face_shape(&recommended).is_ok(), "推荐结果应通过校验");
}

#[test]
fn recommend_values_are_snapped_to_step() {
    let recommended = recommend_face_shape(&FACE);
    let values = [
        recommended.slim_face,
        recommended.eye_spacing,
        recommended.forehead_height,
        recommended.chin,
        recommended.nose_length,
        recommended.philtrum,
        recommended.lips,
    ];
    for value in values {
        let steps = value / 0.05;
        assert!(
            (steps - steps.round()).abs() < 1e-4,
            "推荐值 {value} 应为 0.05 的整数倍"
        );
        assert!((-1.0..=1.0).contains(&value), "推荐值 {value} 越界");
    }
}

#[test]
fn recommend_aspect_ratio_drives_slim_face() {
    let wide = recommend_face_shape(&face_with(48.0, 40.0, FACE.landmarks));
    assert_close(wide.slim_face, 1.0, "宽脸 slim_face");
    let narrow = recommend_face_shape(&face_with(30.0, 48.0, FACE.landmarks));
    assert_close(narrow.slim_face, 0.0, "窄脸 slim_face");
}

#[test]
fn recommend_eye_spacing_uses_eye_distance_ratio() {
    let wide_set = face_with(
        40.0,
        48.0,
        [[22.0, 30.0], [58.0, 30.0], [40.0, 38.0], [33.0, 50.0], [47.0, 50.0]],
    );
    assert_close(
        recommend_face_shape(&wide_set).eye_spacing,
        -1.0,
        "宽眼距应有负建议",
    );
    let narrow_set = face_with(
        40.0,
        48.0,
        [[34.0, 30.0], [46.0, 30.0], [40.0, 38.0], [33.0, 50.0], [47.0, 50.0]],
    );
    assert_close(
        recommend_face_shape(&narrow_set).eye_spacing,
        0.75,
        "窄眼距应有正建议",
    );
}

#[test]
fn recommend_forehead_and_chin_use_vertical_ratios() {
    let high_eyes = face_with(
        40.0,
        48.0,
        [[30.0, 26.0], [50.0, 26.0], [40.0, 38.0], [33.0, 46.0], [47.0, 46.0]],
    );
    let recommended = recommend_face_shape(&high_eyes);
    assert_close(recommended.forehead_height, 0.20, "低额头应建议抬高");
    assert_close(recommended.chin, 0.10, "下巴比例偏长应建议拉长");
}

#[test]
fn recommend_nose_and_philtrum_use_landmarks() {
    let low_nose = face_with(
        40.0,
        48.0,
        [[30.0, 30.0], [50.0, 30.0], [40.0, 44.0], [33.0, 50.0], [47.0, 50.0]],
    );
    let recommended = recommend_face_shape(&low_nose);
    assert_close(recommended.nose_length, -0.60, "鼻梁比例偏长应建议缩短");
    assert_close(recommended.philtrum, -0.40, "人中偏短应建议拉长");
}

#[test]
fn recommend_mouth_width_drives_lips() {
    let wide_mouth = face_with(
        40.0,
        48.0,
        [[30.0, 30.0], [50.0, 30.0], [40.0, 38.0], [27.0, 50.0], [47.0, 50.0]],
    );
    assert_close(
        recommend_face_shape(&wide_mouth).lips,
        -0.60,
        "宽嘴应建议减薄",
    );
}

#[test]
fn recommend_degenerate_face_is_identity() {
    let zero_width = face_with(0.0, 48.0, FACE.landmarks);
    assert!(recommend_face_shape(&zero_width).is_identity());

    let zero_eye = face_with(
        40.0,
        48.0,
        [[30.0, 30.0], [30.0, 30.0], [40.0, 38.0], [33.0, 50.0], [47.0, 50.0]],
    );
    assert!(recommend_face_shape(&zero_eye).is_identity());

    let flat_mouth = face_with(
        40.0,
        48.0,
        [[30.0, 30.0], [50.0, 30.0], [40.0, 38.0], [33.0, 30.0], [47.0, 30.0]],
    );
    assert!(recommend_face_shape(&flat_mouth).is_identity());
}

#[test]
fn recommend_extreme_face_is_clamped() {
    let extreme = face_with(
        400.0,
        10.0,
        [[22.0, 30.0], [58.0, 30.0], [40.0, 38.0], [33.0, 50.0], [47.0, 50.0]],
    );
    let recommended = recommend_face_shape(&extreme);
    assert_close(recommended.slim_face, 1.0, "slim_face");
    assert_close(recommended.eye_spacing, 1.0, "eye_spacing");
    assert_close(recommended.forehead_height, -1.0, "forehead_height");
    assert_close(recommended.chin, 1.0, "chin");
    assert_close(recommended.nose_length, 0.60, "nose_length");
    assert_close(recommended.philtrum, 1.0, "philtrum");
    assert_close(recommended.lips, 1.0, "lips");
    assert!(validate_face_shape(&recommended).is_ok(), "极端推荐仍应通过校验");
}

#[test]
fn merge_recommendation_keeps_other_fields() {
    let current = FaceShape {
        slim_face: 0.10,
        big_eyes: 0.30,
        slim_nose: 0.05,
        chin: -0.20,
        cheekbones: 0.25,
        philtrum: 0.10,
        jawline: 0.15,
        brows: 0.05,
        eye_spacing: 0.40,
        inner_corner: 0.05,
        outer_corner: 0.05,
        lower_lid: 0.05,
        aegyo_sal: 0.05,
        eye_bags: 0.05,
        nose_width: -0.10,
        nose_length: 0.20,
        mouth_corner: 0.10,
        lips: -0.20,
        forehead_height: 0.30,
        hairline: 0.20,
        temples: 0.10,
        crown: 0.15,
    };
    let recommended = recommend_face_shape(&FACE);
    let merged = merge_recommendation(current, &recommended);

    assert_close(merged.slim_face, 0.65, "slim_face 应被覆盖");
    assert_close(merged.eye_spacing, -0.50, "eye_spacing 应被覆盖");
    assert_close(merged.forehead_height, -0.45, "forehead_height 应被覆盖");
    assert_close(merged.chin, 0.80, "chin 应被覆盖");
    assert_close(merged.nose_length, 0.60, "nose_length 应被覆盖");
    assert_close(merged.philtrum, 0.65, "philtrum 应被覆盖");
    assert_close(merged.lips, 0.15, "lips 应被覆盖");

    assert_eq!(merged.big_eyes, current.big_eyes);
    assert_eq!(merged.slim_nose, current.slim_nose);
    assert_eq!(merged.cheekbones, current.cheekbones);
    assert_eq!(merged.jawline, current.jawline);
    assert_eq!(merged.brows, current.brows);
    assert_eq!(merged.inner_corner, current.inner_corner);
    assert_eq!(merged.outer_corner, current.outer_corner);
    assert_eq!(merged.lower_lid, current.lower_lid);
    assert_eq!(merged.aegyo_sal, current.aegyo_sal);
    assert_eq!(merged.eye_bags, current.eye_bags);
    assert_eq!(merged.nose_width, current.nose_width);
    assert_eq!(merged.mouth_corner, current.mouth_corner);
    assert_eq!(merged.hairline, current.hairline);
    assert_eq!(merged.temples, current.temples);
    assert_eq!(merged.crown, current.crown);
}
