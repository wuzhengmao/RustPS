//! 鼻唇精修（鼻翼/鼻梁/嘴角/唇厚）引擎契约测试（v0.2.18）。

use image::{Rgba, RgbaImage};
use rustps::engine::{Face, FaceShape, apply_face_shape, face_warp_displacement, validate_face_shape};

const FACE: Face = Face {
    x: 16.0,
    y: 8.0,
    width: 32.0,
    height: 40.0,
    confidence: 0.9,
    landmarks: [
        [24.0, 20.0],
        [40.0, 20.0],
        [32.0, 26.0],
        [26.0, 38.0],
        [38.0, 38.0],
    ],
};

fn disp(shape: &FaceShape, x: f32, y: f32) -> [f32; 2] {
    face_warp_displacement(x, y, shape, &[FACE])
}

fn close(actual: f32, expected: f32, what: &str) {
    assert!(
        (actual - expected).abs() < 5e-4,
        "{what}：期望 {expected}，实际 {actual}"
    );
}

fn black_image(width: u32, height: u32) -> RgbaImage {
    RgbaImage::from_pixel(width, height, Rgba([0, 0, 0, 255]))
}

#[test]
fn nose_lip_fields_default_to_identity_and_serde_default() {
    let shape = FaceShape::default();
    assert_eq!(shape.nose_width, 0.0);
    assert_eq!(shape.nose_length, 0.0);
    assert_eq!(shape.mouth_corner, 0.0);
    assert_eq!(shape.lips, 0.0);
    assert!(shape.is_identity());

    // 旧草稿/旧配方 JSON 缺少新字段时按 0 恢复。
    let restored: FaceShape =
        serde_json::from_str(r#"{"slim_face":0.5,"eye_bags":-0.25}"#).expect("反序列化");
    assert_eq!(restored.slim_face, 0.5);
    assert_eq!(restored.eye_bags, -0.25);
    assert_eq!(restored.nose_width, 0.0);
    assert_eq!(restored.nose_length, 0.0);
    assert_eq!(restored.mouth_corner, 0.0);
    assert_eq!(restored.lips, 0.0);

    let image = black_image(64, 64);
    let output = apply_face_shape(&image, &shape, &[FACE]);
    assert_eq!(output.as_raw(), image.as_raw());
}

#[test]
fn nose_lip_validate_rejects_out_of_range_and_non_finite() {
    let cases = [
        (
            FaceShape {
                nose_width: 1.5,
                ..FaceShape::default()
            },
            "鼻翼强度",
        ),
        (
            FaceShape {
                nose_length: -1.5,
                ..FaceShape::default()
            },
            "鼻梁强度",
        ),
        (
            FaceShape {
                mouth_corner: 1.5,
                ..FaceShape::default()
            },
            "嘴角强度",
        ),
        (
            FaceShape {
                lips: -1.5,
                ..FaceShape::default()
            },
            "唇厚强度",
        ),
    ];
    for (shape, keyword) in cases {
        let error = validate_face_shape(&shape).expect_err("越界应报错");
        assert!(error.contains(keyword), "错误文案缺少「{keyword}」：{error}");
        assert!(
            error.contains("超出允许范围 [-1, 1]"),
            "错误文案缺少范围提示：{error}"
        );
    }

    // 边界值 ±1 必须接受。
    for sign in [1.0_f32, -1.0] {
        let edge = FaceShape {
            nose_width: sign,
            nose_length: sign,
            mouth_corner: sign,
            lips: sign,
            ..FaceShape::default()
        };
        assert!(validate_face_shape(&edge).is_ok(), "±1 应被接受：{edge:?}");
    }

    // 非有限值统一由整体检查拦截。
    for shape in [
        FaceShape {
            nose_width: f32::NAN,
            ..FaceShape::default()
        },
        FaceShape {
            lips: f32::INFINITY,
            ..FaceShape::default()
        },
    ] {
        let error = validate_face_shape(&shape).expect_err("非有限值应报错");
        assert!(
            error.contains("脸型参数必须是有限数值"),
            "非有限值文案不符：{error}"
        );
    }
}

#[test]
fn nose_width_widens_and_narrows() {
    let wide = FaceShape {
        nose_width: 1.0,
        ..FaceShape::default()
    };
    let left = disp(&wide, 27.2, 26.96);
    close(left[0], -0.96, "鼻翼 +1 左鼻翼应外移");
    assert!(left[1].abs() < 1e-6, "鼻翼不应产生纵向位移：{left:?}");
    let right = disp(&wide, 36.8, 26.96);
    close(right[0], 0.96, "鼻翼 +1 右鼻翼应外移");
    assert!(right[1].abs() < 1e-6, "鼻翼不应产生纵向位移：{right:?}");
    close(disp(&wide, 29.5, 27.0)[0], -0.314990, "鼻翼 +1 内侧点位移");
    // 鼻尖中线必须保持不动。
    let tip = disp(&wide, 32.0, 26.0);
    assert!(
        tip[0].abs() < 1e-6 && tip[1].abs() < 1e-6,
        "鼻尖不应被鼻翼移动：{tip:?}"
    );

    let narrow = FaceShape {
        nose_width: -1.0,
        ..FaceShape::default()
    };
    close(disp(&narrow, 27.2, 26.96)[0], 0.96, "鼻翼 -1 左鼻翼应内移");
    close(disp(&narrow, 36.8, 26.96)[0], -0.96, "鼻翼 -1 右鼻翼应内移");
    close(disp(&narrow, 29.5, 27.0)[0], 0.314990, "鼻翼 -1 内侧点位移");
}

#[test]
fn nose_length_lengthens_and_shortens() {
    let longer = FaceShape {
        nose_length: 1.0,
        ..FaceShape::default()
    };
    let tip = disp(&longer, 32.0, 26.0);
    assert!(tip[0].abs() < 1e-6, "鼻梁不应产生横向位移：{tip:?}");
    close(tip[1], 0.8, "鼻梁 +1 鼻尖应下移");
    close(disp(&longer, 32.0, 24.0)[1], 0.636237, "鼻梁 +1 鼻梁中部位移");
    close(disp(&longer, 32.0, 28.0)[1], 0.636237, "鼻梁 +1 鼻底位移");
    close(disp(&longer, 32.0, 22.0)[1], 0.257350, "鼻梁 +1 支撑边缘位移");

    let shorter = FaceShape {
        nose_length: -1.0,
        ..FaceShape::default()
    };
    close(disp(&shorter, 32.0, 26.0)[1], -0.8, "鼻梁 -1 鼻尖应上移");
    close(disp(&shorter, 32.0, 24.0)[1], -0.636237, "鼻梁 -1 鼻梁中部位移");
    close(disp(&shorter, 32.0, 28.0)[1], -0.636237, "鼻梁 -1 鼻底位移");
}

#[test]
fn mouth_corner_lifts_and_drops() {
    let lifted = FaceShape {
        mouth_corner: 1.0,
        ..FaceShape::default()
    };
    for (x, label) in [(26.0, "左嘴角"), (38.0, "右嘴角")] {
        let [dx, dy] = disp(&lifted, x, 38.0);
        assert!(dx.abs() < 1e-6, "{label} 不应横向移动：{dx}");
        close(dy, -0.8, "嘴角 +1 应上扬");
    }
    close(disp(&lifted, 28.0, 38.0)[1], -0.297070, "嘴角 +1 内侧点位移");
    let center = disp(&lifted, 32.0, 38.0);
    assert!(
        center[0].abs() < 1e-6 && center[1].abs() < 1e-6,
        "嘴中点不应被嘴角移动：{center:?}"
    );

    let dropped = FaceShape {
        mouth_corner: -1.0,
        ..FaceShape::default()
    };
    for x in [26.0, 38.0] {
        close(disp(&dropped, x, 38.0)[1], 0.8, "嘴角 -1 应下垂");
    }
    close(disp(&dropped, 28.0, 38.0)[1], 0.297070, "嘴角 -1 内侧点位移");
}

#[test]
fn lips_thicken_and_thin() {
    let thick = FaceShape {
        lips: 1.0,
        ..FaceShape::default()
    };
    let upper = disp(&thick, 32.0, 37.0);
    assert!(upper[0].abs() < 1e-6, "唇厚不应产生横向位移：{upper:?}");
    close(upper[1], -0.224393, "唇厚 +1 上唇应上移");
    let lower = disp(&thick, 32.0, 39.0);
    assert!(lower[0].abs() < 1e-6, "唇厚不应产生横向位移：{lower:?}");
    close(lower[1], 0.224393, "唇厚 +1 下唇应下移");
    close(disp(&thick, 29.0, 37.0)[1], -0.137635, "唇厚 +1 上唇外侧位移");
    for (x, y, label) in [(32.0, 38.0, "嘴中点"), (26.0, 38.0, "左嘴角"), (38.0, 38.0, "右嘴角")] {
        let [dx, dy] = disp(&thick, x, y);
        assert!(
            dx.abs() < 1e-6 && dy.abs() < 1e-6,
            "{label} 不应被唇厚移动：({dx}, {dy})"
        );
    }

    let thin = FaceShape {
        lips: -1.0,
        ..FaceShape::default()
    };
    close(disp(&thin, 32.0, 37.0)[1], 0.224393, "唇厚 -1 上唇应下移");
    close(disp(&thin, 32.0, 39.0)[1], -0.224393, "唇厚 -1 下唇应上移");
    close(disp(&thin, 29.0, 37.0)[1], 0.137635, "唇厚 -1 上唇外侧位移");
}

#[test]
fn nose_lip_isolate_from_other_features() {
    let fields: [(&str, fn(&mut FaceShape, f32), &[(f32, f32, &str)]); 4] = [
        (
            "鼻翼",
            |s, v| s.nose_width = v,
            &[
                (32.0, 26.0, "鼻尖"),
                (26.0, 38.0, "左嘴角"),
                (38.0, 38.0, "右嘴角"),
                (32.0, 38.0, "嘴中点"),
                (24.0, 20.0, "左眼"),
                (40.0, 20.0, "右眼"),
                (32.0, 48.0, "下巴"),
            ],
        ),
        (
            "鼻梁",
            |s, v| s.nose_length = v,
            &[
                (24.0, 20.0, "左眼"),
                (40.0, 20.0, "右眼"),
                (26.0, 38.0, "左嘴角"),
                (38.0, 38.0, "右嘴角"),
                (32.0, 38.0, "嘴中点"),
                (32.0, 48.0, "下巴"),
            ],
        ),
        (
            "嘴角",
            |s, v| s.mouth_corner = v,
            &[
                (32.0, 26.0, "鼻尖"),
                (32.0, 38.0, "嘴中点"),
                (24.0, 20.0, "左眼"),
                (40.0, 20.0, "右眼"),
                (32.0, 48.0, "下巴"),
            ],
        ),
        (
            "唇厚",
            |s, v| s.lips = v,
            &[
                (32.0, 26.0, "鼻尖"),
                (26.0, 38.0, "左嘴角"),
                (38.0, 38.0, "右嘴角"),
                (24.0, 20.0, "左眼"),
                (40.0, 20.0, "右眼"),
                (32.0, 48.0, "下巴"),
                (32.0, 38.0, "嘴中点"),
            ],
        ),
    ];
    for (name, set, protected) in fields {
        for sign in [1.0_f32, -1.0] {
            let mut shape = FaceShape::default();
            set(&mut shape, sign);
            for &(x, y, label) in protected {
                let [dx, dy] = disp(&shape, x, y);
                assert!(
                    dx.abs() < 1e-6 && dy.abs() < 1e-6,
                    "{name}({sign}) 不应移动{label}：({x},{y}) -> ({dx},{dy})"
                );
            }
            // 新字段为 0 时其余参数的位移结果不变。
            let mut with_zeros = FaceShape {
                big_eyes: 0.8,
                ..FaceShape::default()
            };
            set(&mut with_zeros, 0.0);
            let baseline = FaceShape {
                big_eyes: 0.8,
                ..FaceShape::default()
            };
            for (x, y) in [(24.0, 20.0), (30.0, 27.0), (32.0, 37.0)] {
                let a = disp(&with_zeros, x, y);
                let b = disp(&baseline, x, y);
                assert!(
                    (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6,
                    "{name}=0 时不应改变既有参数结果：({x},{y}) -> {a:?} vs {b:?}"
                );
            }
        }
    }

    // 多项叠加按线性相加：鼻翼 + 鼻梁。
    let both = FaceShape {
        nose_width: 1.0,
        nose_length: 1.0,
        ..FaceShape::default()
    };
    let only_width = FaceShape {
        nose_width: 1.0,
        ..FaceShape::default()
    };
    let only_length = FaceShape {
        nose_length: 1.0,
        ..FaceShape::default()
    };
    for (x, y) in [(29.5, 27.0), (32.0, 26.0), (27.2, 26.96)] {
        let a = disp(&both, x, y);
        let w = disp(&only_width, x, y);
        let l = disp(&only_length, x, y);
        close(a[0], w[0] + l[0], "叠加横向位移应相加");
        close(a[1], w[1] + l[1], "叠加纵向位移应相加");
    }
}

#[test]
fn nose_lip_degenerate_eye_distance_is_zero() {
    let degenerate = Face {
        landmarks: [
            [24.0, 20.0],
            [24.0, 20.0],
            [32.0, 26.0],
            [26.0, 38.0],
            [38.0, 38.0],
        ],
        ..FACE
    };
    let shape = FaceShape {
        nose_width: 1.0,
        nose_length: 1.0,
        mouth_corner: 1.0,
        lips: 1.0,
        ..FaceShape::default()
    };
    for (x, y) in [
        (27.2, 26.96),
        (32.0, 26.0),
        (26.0, 38.0),
        (32.0, 37.0),
        (32.0, 39.0),
        (24.0, 20.0),
    ] {
        let [dx, dy] = face_warp_displacement(x, y, &shape, &[degenerate]);
        assert!(
            dx.abs() < 1e-6 && dy.abs() < 1e-6 && dx.is_finite() && dy.is_finite(),
            "退化眼距不应产生位移或 NaN：({x}, {y}) -> ({dx}, {dy})"
        );
    }

    // 接近退化的眼距（0.0005 <= 1e-3）同样应为 0。
    let nearly = Face {
        landmarks: [
            [24.0, 20.0],
            [24.0005, 20.0],
            [32.0, 26.0],
            [26.0, 38.0],
            [38.0, 38.0],
        ],
        ..FACE
    };
    for (x, y) in [(32.0, 26.0), (26.0, 38.0)] {
        let [dx, dy] = face_warp_displacement(x, y, &shape, &[nearly]);
        assert!(
            dx.abs() < 1e-6 && dy.abs() < 1e-6,
            "近退化眼距不应产生位移：({x}, {y}) -> ({dx}, {dy})"
        );
    }
}

#[test]
fn nose_lip_warp_is_bounded_monotone_and_zero_outside_support() {
    let bound = 0.08 * FACE.width.max(FACE.height);
    let all22 = |sign: f32| FaceShape {
        slim_face: sign,
        big_eyes: sign,
        slim_nose: sign,
        chin: sign,
        cheekbones: sign,
        philtrum: sign,
        jawline: sign,
        brows: sign,
        eye_spacing: sign,
        inner_corner: sign,
        outer_corner: sign,
        lower_lid: sign,
        aegyo_sal: sign,
        eye_bags: sign,
        nose_width: sign,
        nose_length: sign,
        mouth_corner: sign,
        lips: sign,
        forehead_height: sign,
        hairline: sign,
        temples: sign,
        crown: sign,
    };
    let nose_lip4 = |sign: f32| FaceShape {
        nose_width: sign,
        nose_length: sign,
        mouth_corner: sign,
        lips: sign,
        ..FaceShape::default()
    };
    for sign in [1.0_f32, -1.0] {
        // 全部 22 项 ±1：只校验位移上界。
        let shape = all22(sign);
        for iy in 0..=64 {
            for ix in 0..=64 {
                let [dx, dy] = disp(&shape, ix as f32, iy as f32);
                assert!(
                    dx.abs() <= bound && dy.abs() <= bound,
                    "22 项叠加位移超出上限 {bound}：({ix}, {iy}) -> ({dx}, {dy})"
                );
            }
        }

        // 鼻唇 4 项 ±1：支撑之外为零；0.5 像素网格逆映射严格单调。
        let shape = nose_lip4(sign);
        for (x, y) in [(0.0, 0.0), (63.0, 63.0), (0.0, 63.0), (63.0, 5.0)] {
            let [dx, dy] = disp(&shape, x, y);
            assert!(
                dx.abs() < 1e-6 && dy.abs() < 1e-6,
                "支撑之外不应有位移：({x}, {y}) -> ({dx}, {dy})"
            );
        }
        for y in [
            18.0_f32, 20.0, 22.0, 24.0, 24.5, 25.0, 26.0, 26.5, 27.0, 28.0, 30.0, 32.0, 34.0,
            36.0, 37.0, 38.0, 39.0, 40.0, 42.0, 46.0,
        ] {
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
        for x in [
            18.0_f32, 20.0, 24.0, 26.0, 27.0, 28.0, 30.0, 32.0, 34.0, 36.0, 38.0, 40.0, 42.0,
            46.0,
        ] {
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

#[test]
fn nose_lip_apply_preserves_alpha_and_identity() {
    let shape = FaceShape {
        nose_width: 1.0,
        nose_length: 1.0,
        mouth_corner: 1.0,
        lips: 1.0,
        ..FaceShape::default()
    };
    let image = RgbaImage::from_pixel(64, 64, Rgba([120, 90, 80, 77]));
    let output = apply_face_shape(&image, &shape, &[FACE]);
    assert_eq!(output.dimensions(), image.dimensions());
    assert!(output.pixels().all(|p| p[3] == 77), "alpha 必须保持不变");

    // 恒等参数必须原样返回。
    let mut gradient = RgbaImage::new(64, 64);
    for y in 0..64 {
        for x in 0..64 {
            gradient.put_pixel(
                x,
                y,
                Rgba([(x * 3) as u8, (y * 3) as u8, 100, 200]),
            );
        }
    }
    let identity = apply_face_shape(&gradient, &FaceShape::default(), &[FACE]);
    assert_eq!(identity.as_raw(), gradient.as_raw());
}
