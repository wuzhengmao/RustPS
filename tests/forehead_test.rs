//! 发际线与额头（额头高度/发际线/太阳穴/颅顶高度）引擎契约测试（v0.2.19）。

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

const FOREGROUND_POINTS: [(f32, f32, &str); 9] = [
    (24.0, 20.0, "左眼"),
    (40.0, 20.0, "右眼"),
    (32.0, 26.0, "鼻尖"),
    (26.0, 38.0, "左嘴角"),
    (38.0, 38.0, "右嘴角"),
    (32.0, 38.0, "嘴中点"),
    (32.0, 48.0, "下巴"),
    (24.0, 16.48, "左眉"),
    (40.0, 16.48, "右眉"),
];

#[test]
fn forehead_fields_default_to_identity_and_serde_default() {
    let shape = FaceShape::default();
    assert_eq!(shape.forehead_height, 0.0);
    assert_eq!(shape.hairline, 0.0);
    assert_eq!(shape.temples, 0.0);
    assert_eq!(shape.crown, 0.0);
    assert!(shape.is_identity());

    // 旧草稿/旧配方 JSON 缺少新字段时按 0 恢复。
    let restored: FaceShape =
        serde_json::from_str(r#"{"slim_face":0.5,"lips":0.25}"#).expect("反序列化");
    assert_eq!(restored.slim_face, 0.5);
    assert_eq!(restored.lips, 0.25);
    assert_eq!(restored.forehead_height, 0.0);
    assert_eq!(restored.hairline, 0.0);
    assert_eq!(restored.temples, 0.0);
    assert_eq!(restored.crown, 0.0);

    let image = black_image(64, 64);
    let output = apply_face_shape(&image, &shape, &[FACE]);
    assert_eq!(output.as_raw(), image.as_raw());
}

#[test]
fn forehead_validate_rejects_out_of_range_and_non_finite() {
    let cases = [
        (
            FaceShape {
                forehead_height: 1.5,
                ..FaceShape::default()
            },
            "额头高度强度",
        ),
        (
            FaceShape {
                hairline: -1.5,
                ..FaceShape::default()
            },
            "发际线强度",
        ),
        (
            FaceShape {
                temples: 1.5,
                ..FaceShape::default()
            },
            "太阳穴强度",
        ),
        (
            FaceShape {
                crown: -1.5,
                ..FaceShape::default()
            },
            "颅顶高度强度",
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
            forehead_height: sign,
            hairline: sign,
            temples: sign,
            crown: sign,
            ..FaceShape::default()
        };
        assert!(validate_face_shape(&edge).is_ok(), "±1 应被接受：{edge:?}");
    }

    // 非有限值统一由整体检查拦截。
    for shape in [
        FaceShape {
            forehead_height: f32::NAN,
            ..FaceShape::default()
        },
        FaceShape {
            hairline: f32::INFINITY,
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
fn forehead_height_raises_and_lowers() {
    let raised = FaceShape {
        forehead_height: 1.0,
        ..FaceShape::default()
    };
    let peak = disp(&raised, 32.0, 9.6);
    assert!(peak[0].abs() < 1e-6, "额头高度不应产生横向位移：{peak:?}");
    close(peak[1], -1.6, "额头高度 +1 前额峰应上移");
    close(disp(&raised, 32.0, 8.0)[1], -1.552959, "额头高度 +1 前额上部位移");
    close(disp(&raised, 32.0, 12.0)[1], -1.09375, "额头高度 +1 前额下部位移");
    close(disp(&raised, 32.0, 15.0)[1], -0.104980, "额头高度 +1 下缘位移");
    close(disp(&raised, 16.0, 9.6)[1], -0.594141, "额头高度 +1 横向边缘位移");
    for (x, y) in [(32.0, 16.0), (32.0, -6.0)] {
        let [dx, dy] = disp(&raised, x, y);
        assert!(
            dx.abs() < 1e-6 && dy.abs() < 1e-6,
            "额头高度纵向支撑之外应为 0：({x}, {y}) -> ({dx}, {dy})"
        );
    }

    let lowered = FaceShape {
        forehead_height: -1.0,
        ..FaceShape::default()
    };
    close(disp(&lowered, 32.0, 9.6)[1], 1.6, "额头高度 -1 前额峰应下移");
    close(disp(&lowered, 32.0, 8.0)[1], 1.552959, "额头高度 -1 前额上部位移");
    close(disp(&lowered, 32.0, 12.0)[1], 1.09375, "额头高度 -1 前额下部位移");
    close(disp(&lowered, 16.0, 9.6)[1], 0.594141, "额头高度 -1 横向边缘位移");
}

#[test]
fn hairline_moves_hairline_band() {
    let raised = FaceShape {
        hairline: 1.0,
        ..FaceShape::default()
    };
    let center = disp(&raised, 32.0, 10.4);
    assert!(center[0].abs() < 1e-6, "发际线不应产生横向位移：{center:?}");
    close(center[1], -0.8, "发际线 +1 中心应上移");
    close(disp(&raised, 32.0, 11.4)[1], -0.675, "发际线 +1 下侧带位移");
    close(disp(&raised, 32.0, 9.4)[1], -0.675, "发际线 +1 上侧带位移");
    close(disp(&raised, 32.0, 12.4)[1], -0.4, "发际线 +1 边缘位移");
    close(disp(&raised, 14.08, 10.4)[1], -0.10368, "发际线 +1 横向边缘位移");
    for (x, y) in [(32.0, 14.4), (32.0, 6.4)] {
        let [dx, dy] = disp(&raised, x, y);
        assert!(
            dx.abs() < 1e-6 && dy.abs() < 1e-6,
            "发际线窄带之外应为 0：({x}, {y}) -> ({dx}, {dy})"
        );
    }

    let lowered = FaceShape {
        hairline: -1.0,
        ..FaceShape::default()
    };
    close(disp(&lowered, 32.0, 10.4)[1], 0.8, "发际线 -1 中心应下移");
    close(disp(&lowered, 32.0, 11.4)[1], 0.675, "发际线 -1 下侧带位移");
    close(disp(&lowered, 32.0, 12.4)[1], 0.4, "发际线 -1 边缘位移");
}

#[test]
fn temples_squeeze_and_widen() {
    let squeezed = FaceShape {
        temples: 1.0,
        ..FaceShape::default()
    };
    let left = disp(&squeezed, 14.08, 17.6);
    close(left[0], 1.28, "太阳穴 +1 左侧应内收");
    assert!(left[1].abs() < 1e-6, "太阳穴不应产生纵向位移：{left:?}");
    let right = disp(&squeezed, 49.92, 17.6);
    close(right[0], -1.28, "太阳穴 +1 右侧应内收");
    close(disp(&squeezed, 14.08, 20.4)[0], 0.72, "太阳穴 +1 左下位移");
    close(disp(&squeezed, 17.28, 17.6)[0], 0.72, "太阳穴 +1 内侧位移");
    close(disp(&squeezed, 49.92, 20.4)[0], -0.72, "太阳穴 +1 右下位移");

    let widened = FaceShape {
        temples: -1.0,
        ..FaceShape::default()
    };
    close(disp(&widened, 14.08, 17.6)[0], -1.28, "太阳穴 -1 左侧应外扩");
    close(disp(&widened, 49.92, 17.6)[0], 1.28, "太阳穴 -1 右侧应外扩");
    close(disp(&widened, 14.08, 20.4)[0], -0.72, "太阳穴 -1 左下位移");
}

#[test]
fn crown_raises_and_lowers() {
    let raised = FaceShape {
        crown: 1.0,
        ..FaceShape::default()
    };
    let peak = disp(&raised, 32.0, 0.8);
    assert!(peak[0].abs() < 1e-6, "颅顶高度不应产生横向位移：{peak:?}");
    close(peak[1], -1.8, "颅顶高度 +1 顶点应上移");
    close(disp(&raised, 32.0, 4.0)[1], -0.9, "颅顶高度 +1 中部位移");
    close(disp(&raised, 32.0, 6.0)[1], -0.166113, "颅顶高度 +1 下缘位移");
    close(disp(&raised, 32.0, -6.0)[1], -0.815735, "颅顶高度 +1 上部位移");
    close(disp(&raised, 16.0, 0.8)[1], -0.431820, "颅顶高度 +1 横向边缘位移");
    for (x, y) in [(32.0, 7.2), (32.0, -12.0)] {
        let [dx, dy] = disp(&raised, x, y);
        assert!(
            dx.abs() < 1e-6 && dy.abs() < 1e-6,
            "颅顶纵向支撑之外应为 0：({x}, {y}) -> ({dx}, {dy})"
        );
    }

    let lowered = FaceShape {
        crown: -1.0,
        ..FaceShape::default()
    };
    close(disp(&lowered, 32.0, 0.8)[1], 1.8, "颅顶高度 -1 顶点应下移");
    close(disp(&lowered, 32.0, 4.0)[1], 0.9, "颅顶高度 -1 中部位移");
    close(disp(&lowered, 32.0, 6.0)[1], 0.166113, "颅顶高度 -1 下缘位移");
    close(disp(&lowered, 16.0, 0.8)[1], 0.431820, "颅顶高度 -1 横向边缘位移");
}

#[test]
fn forehead_isolate_from_other_features() {
    let fields: [(&str, fn(&mut FaceShape, f32)); 4] = [
        ("额头高度", |s, v| s.forehead_height = v),
        ("发际线", |s, v| s.hairline = v),
        ("太阳穴", |s, v| s.temples = v),
        ("颅顶高度", |s, v| s.crown = v),
    ];
    for (name, set) in fields {
        for sign in [1.0_f32, -1.0] {
            let mut shape = FaceShape::default();
            set(&mut shape, sign);
            for &(x, y, label) in FOREGROUND_POINTS.iter() {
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

    // 多项叠加按线性相加：太阳穴 + 额头高度。
    let both = FaceShape {
        temples: 1.0,
        forehead_height: 1.0,
        ..FaceShape::default()
    };
    let only_temples = FaceShape {
        temples: 1.0,
        ..FaceShape::default()
    };
    let only_forehead = FaceShape {
        forehead_height: 1.0,
        ..FaceShape::default()
    };
    for (x, y) in [(16.0, 15.0), (32.0, 10.0), (14.08, 17.6)] {
        let a = disp(&both, x, y);
        let t = disp(&only_temples, x, y);
        let f = disp(&only_forehead, x, y);
        close(a[0], t[0] + f[0], "叠加横向位移应相加");
        close(a[1], t[1] + f[1], "叠加纵向位移应相加");
    }
}

#[test]
fn forehead_degenerate_eye_distance_keeps_working() {
    let degenerate = Face {
        landmarks: [
            [32.0, 20.0],
            [32.0, 20.0],
            [32.0, 26.0],
            [26.0, 38.0],
            [38.0, 38.0],
        ],
        ..FACE
    };
    let forehead = FaceShape {
        forehead_height: 1.0,
        ..FaceShape::default()
    };
    let [dx, dy] = face_warp_displacement(32.0, 9.6, &forehead, &[degenerate]);
    assert!(dx.is_finite() && dy.is_finite(), "退化眼距不应产生 NaN");
    assert!(dx.abs() < 1e-6, "额头高度不应产生横向位移：{dx}");
    close(dy, -1.6, "退化眼距时额头高度仍应生效");

    let temples = FaceShape {
        temples: 1.0,
        ..FaceShape::default()
    };
    let [dx, dy] = face_warp_displacement(14.08, 17.6, &temples, &[degenerate]);
    assert!(dx.is_finite() && dy.is_finite(), "退化眼距不应产生 NaN");
    close(dx, 1.28, "退化眼距时太阳穴仍应生效");
    assert!(dy.abs() < 1e-6, "太阳穴不应产生纵向位移：{dy}");

    // 依赖眼距的既有项目在退化眼距下仍为 0。
    let eyes = FaceShape {
        big_eyes: 1.0,
        ..FaceShape::default()
    };
    let [dx, dy] = face_warp_displacement(24.0, 20.0, &eyes, &[degenerate]);
    assert!(
        dx.abs() < 1e-6 && dy.abs() < 1e-6,
        "退化眼距下大眼应为 0：({dx}, {dy})"
    );
}

#[test]
fn forehead_warp_is_bounded_monotone_and_zero_outside_support() {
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
    let head4 = |sign: f32| FaceShape {
        forehead_height: sign,
        hairline: sign,
        temples: sign,
        crown: sign,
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

        // 发际线与额头 4 项 ±1：支撑之外为零；0.5 像素网格逆映射严格单调。
        let shape = head4(sign);
        for (x, y) in [
            (0.0, 0.0),
            (63.0, 63.0),
            (0.0, 63.0),
            (63.0, 5.0),
            (2.0, 30.0),
            (61.0, 30.0),
        ] {
            let [dx, dy] = disp(&shape, x, y);
            assert!(
                dx.abs() < 1e-6 && dy.abs() < 1e-6,
                "支撑之外不应有位移：({x}, {y}) -> ({dx}, {dy})"
            );
        }
        for y in [
            0.0_f32, 2.0, 4.0, 6.0, 8.0, 9.0, 9.6, 10.0, 10.4, 11.0, 12.0, 13.0, 14.0, 15.0,
            16.0, 17.0, 17.6, 18.0, 20.0, 22.0,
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
            8.0_f32, 10.0, 12.0, 14.0, 16.0, 20.0, 24.0, 28.0, 32.0, 36.0, 40.0, 44.0, 48.0,
            50.0, 54.0, 56.0,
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
fn forehead_apply_preserves_alpha_and_identity() {
    let shape = FaceShape {
        forehead_height: 1.0,
        hairline: 1.0,
        temples: 1.0,
        crown: 1.0,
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
