use rustps::engine::{Face, FaceShape, face_warp_displacement};

fn sample_face() -> Face {
    Face {
        x: 16.0,
        y: 8.0,
        width: 32.0,
        height: 40.0,
        confidence: 0.99,
        landmarks: [[24.0, 20.0], [40.0, 20.0], [32.0, 26.0], [26.0, 38.0], [38.0, 38.0]],
    }
}

fn disp(shape: FaceShape, x: f32, y: f32) -> [f32; 2] {
    face_warp_displacement(x, y, &shape, &[sample_face()])
}

#[test]
fn chin_warp_starts_below_mouth_line() {
    let up = FaceShape {
        chin: 1.0,
        ..FaceShape::default()
    };
    // 纵向门起点 y_start = face.y + 0.85 * h = 8 + 34 = 42，嘴线 (y=38) 及以下到 42 不动。
    for y in [0.0, 20.0, 38.0, 40.0, 42.0] {
        assert_eq!(disp(up, 32.0, y)[1], 0.0, "y={y} 不应位移");
    }
    assert!(disp(up, 32.0, 43.0)[1] > 0.05, "起点下方开始拉长");
    assert_eq!(disp(up, 26.0, 38.0)[1], 0.0, "嘴角不动");

    let down = FaceShape {
        chin: -1.0,
        ..FaceShape::default()
    };
    assert_eq!(disp(down, 32.0, 38.0)[1], 0.0);
    assert!(disp(down, 32.0, 43.0)[1] < -0.05, "起点下方开始收短");
}

#[test]
fn chin_warp_source_slope_stays_gentle() {
    // 逆映射 y_src = y - dy 的斜率必须保持在 0.55..=1.45，避免局部拉伸/压缩过度造成变形。
    let step = 0.25_f32;
    for chin in [1.0_f32, -1.0] {
        let shape = FaceShape {
            chin,
            ..FaceShape::default()
        };
        for x in [20.0_f32, 24.0, 32.0, 40.0] {
            for index in 0..=104 {
                let y = 38.0 + index as f32 * step;
                let a = disp(shape, x, y)[1];
                let b = disp(shape, x, y + step)[1];
                let source_step = (y + step - b) - (y - a);
                let slope = source_step / step;
                assert!(
                    (0.55..=1.45).contains(&slope),
                    "x={x} y={y} chin={chin} slope={slope}"
                );
            }
        }
    }
}

#[test]
fn chin_warp_amplitude_within_four_percent() {
    let h = 40.0_f32;
    for chin in [1.0_f32, -1.0] {
        let shape = FaceShape {
            chin,
            ..FaceShape::default()
        };
        let mut max_abs = 0.0_f32;
        for yi in 0..=63 {
            for xi in 0..=63 {
                let dy = disp(shape, xi as f32, yi as f32)[1].abs();
                max_abs = max_abs.max(dy);
            }
        }
        assert!(
            max_abs <= 0.04 * h + 1e-3,
            "chin={chin} 最大位移 {max_abs} 超过 0.04h"
        );
        assert!(
            (disp(shape, 32.0, 48.0)[1] - chin * 1.6).abs() < 1e-2,
            "chin={chin} 峰值位移应为 ±0.04h"
        );
    }
}

#[test]
fn big_eyes_and_slim_nose_strength_meets_design() {
    let eyes = FaceShape {
        big_eyes: 1.0,
        ..FaceShape::default()
    };
    let eye = disp(eyes, 26.0, 20.0);
    assert!(eye[0] > 0.6, "大眼强度不足：{eye:?}");
    assert!(eye[1].abs() < 1e-4, "大眼不应有纵向分量：{eye:?}");
    assert_eq!(disp(eyes, 24.0, 14.0), [0.0, 0.0], "眉毛不应被大眼带动");
    assert_eq!(disp(eyes, 32.0, 26.0), [0.0, 0.0], "鼻梁不应被大眼带动");

    let nose = FaceShape {
        slim_nose: 1.0,
        ..FaceShape::default()
    };
    let side = disp(nose, 29.0, 26.0);
    assert!(side[0] > 0.65, "瘦鼻强度不足：{side:?}");
    assert!(side[1].abs() < 1e-4, "瘦鼻不应有纵向分量：{side:?}");
    assert_eq!(disp(nose, 32.0, 26.0), [0.0, 0.0], "鼻尖中轴不动");
}
