//! 颈肩体态（颈部 / 肩宽 / 斜方肌 / 手臂）引擎契约测试（v0.2.20）。

use image::{Rgba, RgbaImage};
use rustps::engine::{
    BodyBounds, BodyShape, Face, NeckAnchor, apply_body_shape, body_warp_displacement,
    neck_anchor, validate_body_shape,
};

/// 样例人物包围框：宽 40、高 80，中心 x = 40。
const BOUNDS: BodyBounds = BodyBounds {
    left: 20.0,
    right: 60.0,
    top: 10.0,
    bottom: 90.0,
};

/// 基准人脸框：x=32, y=10, w=16, h=20 → 脸心 (40,30)、下巴线 y=30。
const FACE: Face = Face {
    x: 32.0,
    y: 10.0,
    width: 16.0,
    height: 20.0,
    confidence: 0.95,
    landmarks: [
        [38.0, 18.0],
        [46.0, 18.0],
        [42.0, 22.0],
        [38.0, 27.0],
        [46.0, 27.0],
    ],
};

/// 由 `FACE` 推出的颈肩锚点。
const ANCHOR: NeckAnchor = NeckAnchor {
    center_x: 40.0,
    chin_y: 30.0,
    face_width: 16.0,
    face_height: 20.0,
};

fn disp(shape: &BodyShape, x: f32, y: f32) -> [f32; 2] {
    body_warp_displacement(x, y, shape, &BOUNDS, Some(ANCHOR))
}

fn disp_without_anchor(shape: &BodyShape, x: f32, y: f32) -> [f32; 2] {
    body_warp_displacement(x, y, shape, &BOUNDS, None)
}

fn close(actual: f32, expected: f32, what: &str) {
    assert!(
        (actual - expected).abs() < 5e-4,
        "{what}：期望 {expected}，实际 {actual}"
    );
}

fn assert_zero_with(shape: &BodyShape, x: f32, y: f32, label: &str, anchor: Option<NeckAnchor>) {
    let [dx, dy] = body_warp_displacement(x, y, shape, &BOUNDS, anchor);
    assert!(
        dx.abs() < 1e-6 && dy.abs() < 1e-6,
        "{label} 处不应有位移：({x}, {y}) -> ({dx}, {dy})"
    );
}

fn sample_image() -> RgbaImage {
    let mut image = RgbaImage::from_pixel(64, 64, Rgba([128, 128, 128, 77]));
    for y in 4..=59 {
        for x in 20..=43 {
            image.put_pixel(x, y, Rgba([210, 160, 140, 77]));
        }
    }
    image
}

fn sample_mask() -> Vec<f32> {
    let mut mask = vec![0.0_f32; 64 * 64];
    for y in 4..=59 {
        for x in 20..=43 {
            mask[y * 64 + x] = 1.0;
        }
    }
    mask
}

#[test]
fn neck_fields_default_to_identity_and_serde_default() {
    let shape = BodyShape::default();
    assert_eq!(shape.neck, 0.0);
    assert_eq!(shape.shoulders, 0.0);
    assert_eq!(shape.trapezius, 0.0);
    assert_eq!(shape.arms, 0.0);
    assert!(shape.is_identity());
    assert!(!shape.needs_anchor(), "默认值不应要求锚点");

    // 任一颈肩字段非零即要求锚点。
    for probe in [
        BodyShape {
            neck: 0.4,
            ..BodyShape::default()
        },
        BodyShape {
            shoulders: -0.4,
            ..BodyShape::default()
        },
        BodyShape {
            trapezius: 0.1,
            ..BodyShape::default()
        },
        BodyShape {
            arms: 0.2,
            ..BodyShape::default()
        },
    ] {
        assert!(!probe.is_identity(), "非零参数不应为恒等：{probe:?}");
        assert!(probe.needs_anchor(), "颈肩参数应要求锚点：{probe:?}");
    }

    // 旧草稿/旧配方 JSON 缺少新字段时按 0 恢复。
    let restored: BodyShape =
        serde_json::from_str(r#"{"slim_body":0.5,"long_legs":0.25}"#).expect("反序列化");
    assert_eq!(restored.slim_body, 0.5);
    assert_eq!(restored.long_legs, 0.25);
    assert_eq!(restored.neck, 0.0);
    assert_eq!(restored.shoulders, 0.0);
    assert_eq!(restored.trapezius, 0.0);
    assert_eq!(restored.arms, 0.0);

    let image = sample_image();
    let output = apply_body_shape(&image, &shape, &sample_mask(), Some(ANCHOR));
    assert_eq!(output.as_raw(), image.as_raw());
}

#[test]
fn neck_validation_accepts_signed_range_and_rejects_others() {
    // 边界值 ±1 必须接受。
    for sign in [1.0_f32, -1.0] {
        let edge = BodyShape {
            neck: sign,
            shoulders: sign,
            trapezius: sign,
            arms: sign,
            ..BodyShape::default()
        };
        assert!(validate_body_shape(&edge).is_ok(), "±1 应被接受：{edge:?}");
    }

    let cases = [
        (
            BodyShape {
                neck: 1.5,
                ..BodyShape::default()
            },
            "颈部强度",
        ),
        (
            BodyShape {
                shoulders: -1.5,
                ..BodyShape::default()
            },
            "肩宽强度",
        ),
        (
            BodyShape {
                trapezius: 1.05,
                ..BodyShape::default()
            },
            "斜方肌强度",
        ),
        (
            BodyShape {
                arms: -1.05,
                ..BodyShape::default()
            },
            "手臂强度",
        ),
    ];
    for (shape, keyword) in cases {
        let error = validate_body_shape(&shape).expect_err("越界应报错");
        assert!(error.contains(keyword), "错误文案缺少「{keyword}」：{error}");
        assert!(
            error.contains("超出允许范围 [-1, 1]"),
            "错误文案缺少范围提示：{error}"
        );
    }

    // 既有四项仍用 [0, 1] 文案。
    let legacy = BodyShape {
        slim_body: 1.2,
        ..BodyShape::default()
    };
    let error = validate_body_shape(&legacy).expect_err("越界瘦身应报错");
    assert!(error.contains("超出允许范围 [0, 1]"), "旧范围文案应保持：{error}");

    // 非有限值统一由整体检查拦截。
    for shape in [
        BodyShape {
            neck: f32::NAN,
            ..BodyShape::default()
        },
        BodyShape {
            arms: f32::INFINITY,
            ..BodyShape::default()
        },
    ] {
        let error = validate_body_shape(&shape).expect_err("非有限值应报错");
        assert!(
            error.contains("美体参数必须是有限数值"),
            "非有限值文案不符：{error}"
        );
    }
}

#[test]
fn neck_anchor_is_derived_from_face_box() {
    let anchor = neck_anchor(&FACE).expect("正常人脸框应得到锚点");
    assert_eq!(anchor.center_x, 40.0);
    assert_eq!(anchor.chin_y, 30.0);
    assert_eq!(anchor.face_width, 16.0);
    assert_eq!(anchor.face_height, 20.0);
    assert_eq!(anchor, ANCHOR);

    for face in [
        Face {
            width: 0.0,
            ..FACE
        },
        Face {
            height: 0.0,
            ..FACE
        },
        Face {
            width: -8.0,
            ..FACE
        },
    ] {
        assert!(neck_anchor(&face).is_none(), "零或负尺寸人脸框不应给出锚点");
    }
}

#[test]
fn neck_slims_and_thickens() {
    let thin = BodyShape {
        neck: 1.0,
        ..BodyShape::default()
    };
    let [left_dx, left_dy] = disp(&thin, 34.56, 34.4);
    close(left_dx, 1.6, "颈部 +1 左支撑应内收");
    assert!(left_dy.abs() < 1e-6, "颈部不应产生纵向位移：{left_dy}");
    let [right_dx, right_dy] = disp(&thin, 45.44, 34.4);
    close(right_dx, -1.6, "颈部 +1 右支撑应内收");
    assert!(right_dy.abs() < 1e-6, "颈部不应产生纵向位移：{right_dy}");
    close(disp(&thin, 37.28, 34.4)[0], 0.9, "颈部 +1 半程点位移");

    // 中轴、下巴与其它特征支撑点不受颈部影响。
    for (x, y, label) in [
        (40.0, 34.4, "中轴"),
        (40.0, 30.0, "下巴"),
        (28.0, 42.4, "斜方肌支撑"),
        (21.6, 49.0, "肩宽支撑"),
        (23.2, 70.0, "手臂支撑"),
    ] {
        assert_zero_with(&thin, x, y, label, Some(ANCHOR));
    }

    let thick = BodyShape {
        neck: -1.0,
        ..BodyShape::default()
    };
    close(disp(&thick, 34.56, 34.4)[0], -1.6, "颈部 -1 左支撑应外扩");
    close(disp(&thick, 45.44, 34.4)[0], 1.6, "颈部 -1 右支撑应外扩");
    close(disp(&thick, 37.28, 34.4)[0], -0.9, "颈部 -1 半程点位移");
}

#[test]
fn shoulders_widen_and_narrow() {
    let wide = BodyShape {
        shoulders: 1.0,
        ..BodyShape::default()
    };
    let [left_dx, left_dy] = disp(&wide, 21.6, 49.0);
    close(left_dx, -3.2, "肩宽 +1 左支撑应外扩");
    assert!(left_dy.abs() < 1e-6, "肩宽不应产生纵向位移：{left_dy}");
    let [right_dx, right_dy] = disp(&wide, 58.4, 49.0);
    close(right_dx, 3.2, "肩宽 +1 右支撑应外扩");
    assert!(right_dy.abs() < 1e-6, "肩宽不应产生纵向位移：{right_dy}");
    close(disp(&wide, 26.4, 49.0)[0], -1.8, "肩宽 +1 半程点位移");

    for (x, y, label) in [
        (40.0, 49.0, "中轴"),
        (34.56, 34.4, "颈部支撑"),
        (28.0, 62.0, "斜方肌下方（支撑之外）"),
        (23.2, 70.0, "手臂支撑"),
    ] {
        assert_zero_with(&wide, x, y, label, Some(ANCHOR));
    }

    let narrow = BodyShape {
        shoulders: -1.0,
        ..BodyShape::default()
    };
    close(disp(&narrow, 21.6, 49.0)[0], 3.2, "肩宽 -1 左支撑应收窄");
    close(disp(&narrow, 58.4, 49.0)[0], -3.2, "肩宽 -1 右支撑应收窄");
    close(disp(&narrow, 26.4, 49.0)[0], 1.8, "肩宽 -1 半程点位移");
}

#[test]
fn trapezius_lowers_and_raises_shoulder_slope() {
    let down = BodyShape {
        trapezius: 1.0,
        ..BodyShape::default()
    };
    let [left_dx, left_dy] = disp(&down, 28.0, 42.4);
    assert!(left_dx.abs() < 1e-6, "斜方肌不应产生横向位移：{left_dx}");
    close(left_dy, 1.6, "斜方肌 +1 左支撑应下压");
    let [right_dx, right_dy] = disp(&down, 52.0, 42.4);
    assert!(right_dx.abs() < 1e-6, "斜方肌不应产生横向位移：{right_dx}");
    close(right_dy, 1.6, "斜方肌 +1 右支撑应下压");
    close(disp(&down, 28.0, 46.0)[1], 0.9, "斜方肌 +1 半程点位移");

    for (x, y, label) in [
        (40.0, 42.4, "中轴"),
        (34.56, 34.4, "颈部支撑"),
        (40.0, 30.0, "下巴"),
        (21.6, 49.0, "肩宽支撑"),
    ] {
        assert_zero_with(&down, x, y, label, Some(ANCHOR));
    }

    let up = BodyShape {
        trapezius: -1.0,
        ..BodyShape::default()
    };
    close(disp(&up, 28.0, 42.4)[1], -1.6, "斜方肌 -1 左支撑应上提");
    close(disp(&up, 52.0, 42.4)[1], -1.6, "斜方肌 -1 右支撑应上提");
    close(disp(&up, 28.0, 46.0)[1], -0.9, "斜方肌 -1 半程点位移");
}

#[test]
fn arms_thin_and_thicken() {
    let thin = BodyShape {
        arms: 1.0,
        ..BodyShape::default()
    };
    let [left_dx, left_dy] = disp(&thin, 23.2, 70.0);
    close(left_dx, 2.24, "手臂 +1 左支撑应内收");
    assert!(left_dy.abs() < 1e-6, "手臂不应产生纵向位移：{left_dy}");
    let [right_dx, right_dy] = disp(&thin, 56.8, 70.0);
    close(right_dx, -2.24, "手臂 +1 右支撑应内收");
    assert!(right_dy.abs() < 1e-6, "手臂不应产生纵向位移：{right_dy}");
    close(disp(&thin, 23.2, 80.5)[0], 1.26, "手臂 +1 半程点位移");

    for (x, y, label) in [
        (40.0, 70.0, "中轴"),
        (21.6, 49.0, "肩宽支撑"),
        (34.56, 34.4, "颈部支撑"),
        (28.0, 42.4, "斜方肌支撑"),
    ] {
        assert_zero_with(&thin, x, y, label, Some(ANCHOR));
    }

    let thick = BodyShape {
        arms: -1.0,
        ..BodyShape::default()
    };
    close(disp(&thick, 23.2, 70.0)[0], -2.24, "手臂 -1 左支撑应外扩");
    close(disp(&thick, 56.8, 70.0)[0], 2.24, "手臂 -1 右支撑应外扩");
    close(disp(&thick, 23.2, 80.5)[0], -1.26, "手臂 -1 半程点位移");
}

#[test]
fn neck_group_keeps_existing_four_and_degrades_without_anchor() {
    let legacy = BodyShape {
        slim_body: 0.8,
        slim_waist: 0.6,
        slim_legs: 0.4,
        long_legs: 0.2,
        ..BodyShape::default()
    };
    // 新四项为 0 时，是否提供锚点不影响既有四项结果。
    for (x, y) in [
        (25.0, 38.0),
        (55.0, 38.0),
        (25.0, 42.8),
        (25.0, 66.0),
        (40.0, 80.0),
        (40.0, 34.0),
    ] {
        let with_anchor = disp(&legacy, x, y);
        let without_anchor = disp_without_anchor(&legacy, x, y);
        close(with_anchor[0], without_anchor[0], "既有位移不应依赖锚点");
        close(with_anchor[1], without_anchor[1], "既有位移不应依赖锚点");
    }

    // 无锚点时新四项恒为 0，既有四项照常。
    let all_new = BodyShape {
        neck: 1.0,
        shoulders: 1.0,
        trapezius: 1.0,
        arms: 1.0,
        ..BodyShape::default()
    };
    for (x, y) in [
        (34.56, 34.4),
        (45.44, 34.4),
        (21.6, 49.0),
        (58.4, 49.0),
        (28.0, 42.4),
        (23.2, 70.0),
        (56.8, 70.0),
    ] {
        assert_zero_with(&all_new, x, y, "无锚点时的颈肩点", None);
    }
    // 既有四项与新四项叠加按线性相加。
    let only_shoulders = BodyShape {
        shoulders: 1.0,
        ..BodyShape::default()
    };
    let combined = BodyShape {
        slim_body: 0.8,
        slim_waist: 0.6,
        slim_legs: 0.4,
        long_legs: 0.2,
        shoulders: 1.0,
        ..BodyShape::default()
    };
    for (x, y) in [(26.4, 49.0), (25.0, 38.0), (40.0, 49.0), (23.2, 70.0)] {
        let total = disp(&combined, x, y);
        let legacy_only = disp(&legacy, x, y);
        let shoulders_only = disp(&only_shoulders, x, y);
        close(total[0], legacy_only[0] + shoulders_only[0], "叠加横向位移应相加");
        close(total[1], legacy_only[1] + shoulders_only[1], "叠加纵向位移应相加");
    }

    // 叠加按线性相加：颈部 + 肩宽。
    let both = BodyShape {
        neck: 1.0,
        shoulders: 1.0,
        ..BodyShape::default()
    };
    let only_neck = BodyShape {
        neck: 1.0,
        ..BodyShape::default()
    };
    for (x, y) in [(34.56, 34.4), (26.4, 49.0), (40.0, 49.0)] {
        let a = disp(&both, x, y);
        let n = disp(&only_neck, x, y);
        let s = disp(&only_shoulders, x, y);
        close(a[0], n[0] + s[0], "叠加横向位移应相加");
        close(a[1], n[1] + s[1], "叠加纵向位移应相加");
    }
}

#[test]
fn neck_warp_is_bounded_monotone_and_zero_outside_support() {
    let new_four = BodyShape {
        neck: 1.0,
        shoulders: 1.0,
        trapezius: 1.0,
        arms: 1.0,
        ..BodyShape::default()
    };
    let new_bound = 0.30 * FACE.width.max(FACE.height);
    let mut max_seen = 0.0_f32;
    let mut y = 0.0_f32;
    while y <= 110.0 {
        let mut x = -10.0_f32;
        while x <= 90.0 {
            let [dx, dy] = disp(&new_four, x, y);
            let magnitude = (dx * dx + dy * dy).sqrt();
            assert!(
                magnitude <= new_bound + 1e-4,
                "新四项位移超过上界 {new_bound}：({x}, {y}) -> ({dx}, {dy})"
            );
            if magnitude > max_seen {
                max_seen = magnitude;
            }
            x += 1.0;
        }
        y += 1.0;
    }
    assert!(max_seen > 2.0, "极端参数应产生可见位移：{max_seen}");

    let all_eight = BodyShape {
        slim_body: 1.0,
        slim_waist: 1.0,
        slim_legs: 1.0,
        long_legs: 1.0,
        neck: 1.0,
        shoulders: 1.0,
        trapezius: 1.0,
        arms: 1.0,
    };
    let all_bound = 0.10 * (BOUNDS.right - BOUNDS.left).max(BOUNDS.bottom - BOUNDS.top);
    let mut y = 0.0_f32;
    while y <= 110.0 {
        let mut x = -10.0_f32;
        while x <= 90.0 {
            let [dx, dy] = disp(&all_eight, x, y);
            let magnitude = (dx * dx + dy * dy).sqrt();
            assert!(
                magnitude <= all_bound + 1e-4,
                "八项位移超过上界 {all_bound}：({x}, {y}) -> ({dx}, {dy})"
            );
            x += 1.0;
        }
        y += 1.0;
    }

    // 新四项 0.5 网格逆映射单调（不折叠），正负两档都检查。
    for sign in [1.0_f32, -1.0] {
        let shape = BodyShape {
            neck: sign,
            shoulders: sign,
            trapezius: sign,
            arms: sign,
            ..BodyShape::default()
        };
        for y in [20.0_f32, 30.0, 34.0, 42.0, 49.0, 60.0, 70.0] {
            let mut previous: Option<f32> = None;
            let mut x = -20.0_f32;
            while x <= 100.0 {
                let source = x - disp(&shape, x, y)[0];
                if let Some(prev) = previous {
                    assert!(
                        source - prev > 0.05,
                        "行 y={y} 在 x={x} 处折叠：{prev} -> {source}"
                    );
                }
                previous = Some(source);
                x += 0.5;
            }
        }
        for x in [23.2_f32, 28.0, 34.56, 40.0, 45.44, 52.0, 56.8] {
            let mut previous: Option<f32> = None;
            let mut y = 0.0_f32;
            while y <= 100.0 {
                let source = y - disp(&shape, x, y)[1];
                if let Some(prev) = previous {
                    assert!(
                        source - prev > 0.05,
                        "列 x={x} 在 y={y} 处折叠：{prev} -> {source}"
                    );
                }
                previous = Some(source);
                y += 0.5;
            }
        }
    }

    // 支撑之外零位移。
    for (x, y) in [
        (40.0, 10.0),
        (40.0, 26.0),
        (70.0, 49.0),
        (-6.0, 49.0),
        (40.0, 95.0),
        (40.0, 86.0),
        (70.0, 70.0),
        (-6.0, 70.0),
        (40.0, 54.0),
        (30.0, 30.0),
    ] {
        assert_zero_with(&new_four, x, y, "支撑之外", Some(ANCHOR));
    }
}

#[test]
fn neck_apply_preserves_alpha_and_identity() {
    let image = sample_image();
    let mask = sample_mask();
    let shape = BodyShape {
        neck: 1.0,
        shoulders: 1.0,
        trapezius: 1.0,
        arms: 1.0,
        ..BodyShape::default()
    };
    let output = apply_body_shape(&image, &shape, &mask, Some(ANCHOR));
    assert_eq!(output.dimensions(), image.dimensions());
    for pixel in output.pixels() {
        assert_eq!(pixel.0[3], 77, "alpha 必须保持不变：{:?}", pixel.0);
    }
    // 远离颈肩区域（人像主体以外）的背景不变。
    assert_eq!(output.get_pixel(2, 2).0, [128, 128, 128, 77]);
    // 中轴线上位移为零，人物肤色像素保持不变。
    assert_eq!(output.get_pixel(40, 49).0, [210, 160, 140, 77]);
    // 颈肩区域确实发生变化（位移场生效）。
    assert_ne!(
        output.as_raw(),
        image.as_raw(),
        "颈肩参数应改变画面像素"
    );

    // 无锚点时新四项不生效，原样返回。
    let no_anchor = apply_body_shape(&image, &shape, &mask, None);
    assert_eq!(no_anchor.as_raw(), image.as_raw());

    // 恒等参数原样返回。
    let identity = apply_body_shape(&image, &BodyShape::default(), &mask, Some(ANCHOR));
    assert_eq!(identity.as_raw(), image.as_raw());
}
