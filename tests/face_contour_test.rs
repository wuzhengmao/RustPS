//! 面部轮廓精修（颧骨/人中/下颌线/眉形）引擎契约测试。

use image::{Rgba, RgbaImage};
use rustps::engine::{Face, FaceShape, apply_face_shape, face_warp_displacement, validate_face_shape};

const FACE: Face = Face {
    x: 16.0,
    y: 8.0,
    width: 32.0,
    height: 40.0,
    confidence: 0.9,
    landmarks: [[24.0, 20.0], [40.0, 20.0], [32.0, 26.0], [26.0, 38.0], [38.0, 38.0]],
};

fn disp(shape: &FaceShape, x: f32, y: f32) -> [f32; 2] {
    face_warp_displacement(x, y, shape, &[FACE])
}

fn black_image(width: u32, height: u32) -> RgbaImage {
    RgbaImage::from_pixel(width, height, Rgba([0, 0, 0, 255]))
}

#[test]
fn contour_fields_default_to_identity_and_serde_default() {
    let shape = FaceShape::default();
    assert_eq!(shape.cheekbones, 0.0);
    assert_eq!(shape.philtrum, 0.0);
    assert_eq!(shape.jawline, 0.0);
    assert_eq!(shape.brows, 0.0);
    assert!(shape.is_identity());

    // 旧草稿/旧配方 JSON 缺少新字段时按 0 恢复。
    let restored: FaceShape = serde_json::from_str(r#"{"slim_face":0.5,"chin":-0.25}"#).expect("反序列化");
    assert_eq!(restored.slim_face, 0.5);
    assert_eq!(restored.chin, -0.25);
    assert_eq!(restored.cheekbones, 0.0);
    assert_eq!(restored.philtrum, 0.0);
    assert_eq!(restored.jawline, 0.0);
    assert_eq!(restored.brows, 0.0);

    let image = black_image(64, 64);
    let output = apply_face_shape(&image, &shape, &[FACE]);
    assert_eq!(output.as_raw(), image.as_raw());
}

#[test]
fn contour_validate_rejects_out_of_range_and_non_finite() {
    let cases = [
        (
            FaceShape {
                cheekbones: 1.5,
                ..FaceShape::default()
            },
            "颧骨强度",
        ),
        (
            FaceShape {
                cheekbones: -1.5,
                ..FaceShape::default()
            },
            "颧骨强度",
        ),
        (
            FaceShape {
                philtrum: 1.2,
                ..FaceShape::default()
            },
            "人中强度",
        ),
        (
            FaceShape {
                jawline: -2.0,
                ..FaceShape::default()
            },
            "下颌线强度",
        ),
        (
            FaceShape {
                brows: 1.05,
                ..FaceShape::default()
            },
            "眉形强度",
        ),
    ];
    for (shape, keyword) in cases {
        let error = validate_face_shape(&shape).expect_err("越界应被拒绝");
        assert!(error.contains(keyword), "{keyword} 文案不符：{error}");
        assert!(error.contains("[-1, 1]"), "{keyword} 范围文案不符：{error}");
    }

    for field in [
        FaceShape {
            cheekbones: f32::NAN,
            ..FaceShape::default()
        },
        FaceShape {
            philtrum: f32::INFINITY,
            ..FaceShape::default()
        },
        FaceShape {
            jawline: f32::NEG_INFINITY,
            ..FaceShape::default()
        },
        FaceShape {
            brows: f32::NAN,
            ..FaceShape::default()
        },
    ] {
        let error = validate_face_shape(&field).expect_err("非有限值应被拒绝");
        assert!(error.contains("脸型参数必须是有限数值"), "{error}");
    }

    // 边界值 1 与 -1 合法。
    let edge = FaceShape {
        cheekbones: 1.0,
        philtrum: -1.0,
        jawline: 1.0,
        brows: -1.0,
        ..FaceShape::default()
    };
    assert!(validate_face_shape(&edge).is_ok());
}

#[test]
fn cheekbones_move_both_sides_inward_and_reverse() {
    let inward = FaceShape {
        cheekbones: 1.0,
        ..FaceShape::default()
    };
    let left = disp(&inward, 16.0, 24.8);
    let right = disp(&inward, 48.0, 24.8);
    assert!(left[0] > 0.3 && left[0] < 2.0, "左颧骨应向右内收：{left:?}");
    assert!(right[0] < -0.3 && right[0] > -2.0, "右颧骨应向左内收：{right:?}");
    assert!((left[0] + right[0]).abs() < 1e-4, "两侧位移应大小相等：{left:?} {right:?}");
    assert!(left[1].abs() < 1e-6 && right[1].abs() < 1e-6, "颧骨不应产生纵向位移");

    let outward = FaceShape {
        cheekbones: -1.0,
        ..FaceShape::default()
    };
    let left_out = disp(&outward, 16.0, 24.8);
    let right_out = disp(&outward, 48.0, 24.8);
    assert!(left_out[0] < -0.3, "负值应外扩：{left_out:?}");
    assert!(right_out[0] > 0.3, "负值应外扩：{right_out:?}");
}

#[test]
fn cheekbones_leave_features_and_chin_untouched() {
    let shape = FaceShape {
        cheekbones: 1.0,
        ..FaceShape::default()
    };
    for (x, y, label) in [
        (24.0, 20.0, "左眼"),
        (40.0, 20.0, "右眼"),
        (32.0, 26.0, "鼻尖"),
        (26.0, 38.0, "左嘴角"),
        (38.0, 38.0, "右嘴角"),
        (32.0, 46.0, "下巴"),
    ] {
        let [dx, dy] = disp(&shape, x, y);
        assert!(
            dx.abs() < 1e-6 && dy.abs() < 1e-6,
            "{label} 处不应有颧骨位移：({x}, {y}) -> ({dx}, {dy})"
        );
    }
}

#[test]
fn jawline_tightens_lower_face_and_isolates_mouth() {
    let shape = FaceShape {
        jawline: 1.0,
        ..FaceShape::default()
    };
    let left = disp(&shape, 16.0, 36.8);
    let right = disp(&shape, 48.0, 36.8);
    assert!(left[0] > 0.3 && left[0] < 2.0, "左下颌应向右收紧：{left:?}");
    assert!(right[0] < -0.3 && right[0] > -2.0, "右下颌应向左收紧：{right:?}");
    assert!(left[1].abs() < 1e-6 && right[1].abs() < 1e-6, "下颌线不应产生纵向位移");

    let outward = FaceShape {
        jawline: -1.0,
        ..FaceShape::default()
    };
    assert!(disp(&outward, 16.0, 36.8)[0] < -0.3, "负值应外扩");
    assert!(disp(&outward, 48.0, 36.8)[0] > 0.3, "负值应外扩");

    for (x, y, label) in [
        (24.0, 20.0, "左眼"),
        (40.0, 20.0, "右眼"),
        (32.0, 26.0, "鼻尖"),
        (26.0, 38.0, "左嘴角"),
        (38.0, 38.0, "右嘴角"),
        (32.0, 46.0, "下巴"),
    ] {
        let [dx, dy] = disp(&shape, x, y);
        assert!(
            dx.abs() < 1e-6 && dy.abs() < 1e-6,
            "{label} 处不应有下颌线位移：({x}, {y}) -> ({dx}, {dy})"
        );
    }
}

#[test]
fn philtrum_shortens_and_lengthens_mouth_vertically() {
    let short = FaceShape {
        philtrum: 1.0,
        ..FaceShape::default()
    };
    let at_mouth = disp(&short, 32.0, 38.0);
    assert!(at_mouth[0].abs() < 1e-6, "人中不应产生横向位移：{at_mouth:?}");
    assert!(at_mouth[1] < -0.3, "正值应把嘴部上移：{at_mouth:?}");

    let long = FaceShape {
        philtrum: -1.0,
        ..FaceShape::default()
    };
    let reversed = disp(&long, 32.0, 38.0);
    assert!(reversed[1] > 0.3, "负值应把嘴部下移：{reversed:?}");

    // 嘴角同向上移（约为中心强度的一半），但不得横向移动。
    let corner = disp(&short, 26.0, 38.0);
    assert!(corner[0].abs() < 1e-6, "嘴角不应横向移动：{corner:?}");
    // 中心为 -0.8、嘴角约 -0.243：同为负值（同向）但嘴角幅度更小，故 corner > at_mouth。
    assert!(corner[1] < -0.1 && corner[1] > at_mouth[1], "嘴角应同向上移且弱于中心：{corner:?}");

    for (x, y, label) in [
        (32.0, 26.0, "鼻尖"),
        (32.0, 46.0, "下巴"),
        (24.0, 16.48, "眉区"),
    ] {
        let [dx, dy] = disp(&short, x, y);
        assert!(
            dx.abs() < 1e-6 && dy.abs() < 1e-6,
            "{label} 处不应有人中位移：({x}, {y}) -> ({dx}, {dy})"
        );
    }
}

#[test]
fn brows_raise_and_lower_symmetrically() {
    let raised = FaceShape {
        brows: 1.0,
        ..FaceShape::default()
    };
    let left = disp(&raised, 24.0, 16.48);
    let right = disp(&raised, 40.0, 16.48);
    assert!(left[0].abs() < 1e-6 && right[0].abs() < 1e-6, "眉形不应产生横向位移");
    assert!(left[1] < -0.3, "正值应抬高左眉：{left:?}");
    assert!(right[1] < -0.3, "正值应抬高右眉：{right:?}");
    assert!((left[1] - right[1]).abs() < 1e-4, "双侧抬升应一致：{left:?} {right:?}");

    let lowered = FaceShape {
        brows: -1.0,
        ..FaceShape::default()
    };
    assert!(disp(&lowered, 24.0, 16.48)[1] > 0.3, "负值应压低眉毛");
    assert!(disp(&lowered, 40.0, 16.48)[1] > 0.3, "负值应压低眉毛");

    for (x, y, label) in [
        (32.0, 26.0, "鼻尖"),
        (26.0, 38.0, "左嘴角"),
        (38.0, 38.0, "右嘴角"),
        (32.0, 46.0, "下巴"),
    ] {
        let [dx, dy] = disp(&raised, x, y);
        assert!(
            dx.abs() < 1e-6 && dy.abs() < 1e-6,
            "{label} 处不应有眉形位移：({x}, {y}) -> ({dx}, {dy})"
        );
    }
}

#[test]
fn contour_warp_is_bounded_monotone_and_zero_outside_support() {
    let bound = 0.08 * FACE.width.max(FACE.height);
    for sign in [1.0_f32, -1.0] {
        let shape = FaceShape {
            cheekbones: sign,
            philtrum: sign,
            jawline: sign,
            brows: sign,
            ..FaceShape::default()
        };
        for (x, y) in [(0.0, 0.0), (63.0, 63.0), (0.0, 63.0), (63.0, 5.0)] {
            let [dx, dy] = disp(&shape, x, y);
            assert!(
                dx.abs() < 1e-6 && dy.abs() < 1e-6,
                "支撑之外不应有位移：({x}, {y}) -> ({dx}, {dy})"
            );
        }
        for iy in 0..=64 {
            for ix in 0..=64 {
                let [dx, dy] = disp(&shape, ix as f32, iy as f32);
                assert!(
                    dx.abs() <= bound && dy.abs() <= bound,
                    "位移超出上限 {bound}：({ix}, {iy}) -> ({dx}, {dy})"
                );
            }
        }
        for y in [12.0_f32, 16.48, 20.0, 24.8, 32.0, 36.8, 38.0, 46.0] {
            let mut previous = f32::NEG_INFINITY;
            for step in 0..=126 {
                let x = step as f32 * 0.5;
                let source = x - disp(&shape, x, y)[0];
                assert!(
                    source - previous > 0.05,
                    "行 y={y}（sign={sign}）在 x={x} 附近发生折叠：{previous} -> {source}"
                );
                previous = source;
            }
        }
        for x in [16.0_f32, 24.0, 32.0, 40.0, 48.0] {
            let mut previous = f32::NEG_INFINITY;
            for step in 0..=126 {
                let y = step as f32 * 0.5;
                let source = y - disp(&shape, x, y)[1];
                assert!(
                    source - previous > 0.05,
                    "列 x={x}（sign={sign}）在 y={y} 附近发生折叠：{previous} -> {source}"
                );
                previous = source;
            }
        }
    }
}
