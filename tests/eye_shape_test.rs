//! 眼部精修（眼距/开眼角/眼尾/眼睑下至/卧蚕/眼袋）引擎契约测试（v0.2.17）。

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
fn eye_fields_default_to_identity_and_serde_default() {
    let shape = FaceShape::default();
    assert_eq!(shape.eye_spacing, 0.0);
    assert_eq!(shape.inner_corner, 0.0);
    assert_eq!(shape.outer_corner, 0.0);
    assert_eq!(shape.lower_lid, 0.0);
    assert_eq!(shape.aegyo_sal, 0.0);
    assert_eq!(shape.eye_bags, 0.0);
    assert!(shape.is_identity());

    // 旧草稿/旧配方 JSON 缺少新字段时按 0 恢复。
    let restored: FaceShape =
        serde_json::from_str(r#"{"slim_face":0.5,"chin":-0.25}"#).expect("反序列化");
    assert_eq!(restored.slim_face, 0.5);
    assert_eq!(restored.chin, -0.25);
    assert_eq!(restored.eye_spacing, 0.0);
    assert_eq!(restored.inner_corner, 0.0);
    assert_eq!(restored.outer_corner, 0.0);
    assert_eq!(restored.lower_lid, 0.0);
    assert_eq!(restored.aegyo_sal, 0.0);
    assert_eq!(restored.eye_bags, 0.0);

    let image = black_image(64, 64);
    let output = apply_face_shape(&image, &shape, &[FACE]);
    assert_eq!(output.as_raw(), image.as_raw());
}

#[test]
fn eye_validate_rejects_out_of_range_and_non_finite() {
    let cases = [
        (
            FaceShape {
                eye_spacing: 1.5,
                ..FaceShape::default()
            },
            "眼距强度",
        ),
        (
            FaceShape {
                inner_corner: -1.5,
                ..FaceShape::default()
            },
            "开眼角强度",
        ),
        (
            FaceShape {
                outer_corner: 1.5,
                ..FaceShape::default()
            },
            "眼尾强度",
        ),
        (
            FaceShape {
                lower_lid: -1.5,
                ..FaceShape::default()
            },
            "眼睑下至强度",
        ),
        (
            FaceShape {
                aegyo_sal: 1.5,
                ..FaceShape::default()
            },
            "卧蚕强度",
        ),
        (
            FaceShape {
                eye_bags: -1.5,
                ..FaceShape::default()
            },
            "眼袋强度",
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
            eye_spacing: sign,
            inner_corner: sign,
            outer_corner: sign,
            lower_lid: sign,
            aegyo_sal: sign,
            eye_bags: sign,
            ..FaceShape::default()
        };
        assert!(validate_face_shape(&edge).is_ok(), "±1 应被接受：{edge:?}");
    }

    // 非有限值统一由整体检查拦截。
    for shape in [
        FaceShape {
            eye_spacing: f32::NAN,
            ..FaceShape::default()
        },
        FaceShape {
            eye_bags: f32::INFINITY,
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
fn eye_spacing_widens_and_narrows() {
    let wide = FaceShape {
        eye_spacing: 1.0,
        ..FaceShape::default()
    };
    let left = disp(&wide, 24.0, 20.0);
    close(left[0], -1.28, "眼距 +1 左眼应外移");
    assert!(left[1].abs() < 1e-6, "眼距不应产生纵向位移：{left:?}");
    let right = disp(&wide, 40.0, 20.0);
    close(right[0], 1.28, "眼距 +1 右眼应外移");
    close(disp(&wide, 28.0, 20.0)[0], -0.343119, "眼距 +1 中线位移");

    let narrow = FaceShape {
        eye_spacing: -1.0,
        ..FaceShape::default()
    };
    close(disp(&narrow, 24.0, 20.0)[0], 1.28, "眼距 -1 左眼应内移");
    close(disp(&narrow, 40.0, 20.0)[0], -1.28, "眼距 -1 右眼应内移");
    close(disp(&narrow, 28.0, 20.0)[0], 0.343119, "眼距 -1 中线位移");
}

#[test]
fn inner_corner_opens_and_closes() {
    let open = FaceShape {
        inner_corner: 1.0,
        ..FaceShape::default()
    };
    let left = disp(&open, 27.84, 20.0);
    close(left[0], 0.8, "开眼角 +1 左内眼角外移");
    assert!(left[1].abs() < 1e-6, "开眼角不应产生纵向位移：{left:?}");
    let right = disp(&open, 36.16, 20.0);
    close(right[0], -0.8, "开眼角 +1 右内眼角外移");
    // 支撑圆半径 0.14d = 2.24，眼中心距内眼角 3.84，必须不受影响。
    for (x, label) in [(24.0, "左眼中心"), (40.0, "右眼中心")] {
        let [dx, dy] = disp(&open, x, 20.0);
        assert!(
            dx.abs() < 1e-6 && dy.abs() < 1e-6,
            "{label} 不应被开眼角移动：{dx},{dy}"
        );
    }

    let closed = FaceShape {
        inner_corner: -1.0,
        ..FaceShape::default()
    };
    close(disp(&closed, 27.84, 20.0)[0], -0.8, "开眼角 -1 左内眼角内移");
    close(disp(&closed, 36.16, 20.0)[0], 0.8, "开眼角 -1 右内眼角内移");
}

#[test]
fn outer_corner_lifts_and_drops() {
    let lifted = FaceShape {
        outer_corner: 1.0,
        ..FaceShape::default()
    };
    for (x, label) in [(20.16, "左外眼角"), (43.84, "右外眼角")] {
        let [dx, dy] = disp(&lifted, x, 20.0);
        assert!(dx.abs() < 1e-6, "{label} 不应横向移动：{dx}");
        close(dy, -0.96, "眼尾 +1 应上扬");
    }
    for (x, label) in [(24.0, "左眼中心"), (40.0, "右眼中心")] {
        let [dx, dy] = disp(&lifted, x, 20.0);
        assert!(
            dx.abs() < 1e-6 && dy.abs() < 1e-6,
            "{label} 不应被眼尾移动：{dx},{dy}"
        );
    }

    let dropped = FaceShape {
        outer_corner: -1.0,
        ..FaceShape::default()
    };
    for (x, label) in [(20.16, "左外眼角"), (43.84, "右外眼角")] {
        let [dx, dy] = disp(&dropped, x, 20.0);
        assert!(dx.abs() < 1e-6, "{label} 不应横向移动：{dx}");
        close(dy, 0.96, "眼尾 -1 应下垂");
    }
}

#[test]
fn lower_lid_pulls_band_down() {
    let down = FaceShape {
        lower_lid: 1.0,
        ..FaceShape::default()
    };
    for (x, label) in [(24.0, "左取下睑"), (40.0, "右取下睑")] {
        let [dx, dy] = disp(&down, x, 23.52);
        assert!(dx.abs() < 1e-6, "{label} 不应横向移动：{dx}");
        close(dy, 0.8, "眼睑下至 +1 应下移");
    }
    close(disp(&down, 24.0, 22.0)[1], 0.111461, "眼睑下至 +1 带上缘位移");
    for (x, label) in [(24.0, "左眼中心"), (40.0, "右眼中心")] {
        let [dx, dy] = disp(&down, x, 20.0);
        assert!(
            dx.abs() < 1e-6 && dy.abs() < 1e-6,
            "{label} 不应被眼睑下至移动：{dx},{dy}"
        );
    }

    let up = FaceShape {
        lower_lid: -1.0,
        ..FaceShape::default()
    };
    close(disp(&up, 24.0, 23.52)[1], -0.8, "眼睑下至 -1 应上提");
}

#[test]
fn aegyo_sal_thickens_and_thins() {
    let thick = FaceShape {
        aegyo_sal: 1.0,
        ..FaceShape::default()
    };
    let upper = disp(&thick, 24.0, 22.24);
    assert!(upper[0].abs() < 1e-6, "卧蚕不应横向移动：{upper:?}");
    close(upper[1], -0.133333, "卧蚕 +1 带中心上缘应上移");
    let lower = disp(&thick, 24.0, 24.16);
    close(lower[1], 0.133333, "卧蚕 +1 带中心下缘应下移");
    let center = disp(&thick, 24.0, 20.0);
    assert!(
        center[0].abs() < 1e-6 && center[1].abs() < 1e-6,
        "眼中心不应被卧蚕移动：{center:?}"
    );

    let thin = FaceShape {
        aegyo_sal: -1.0,
        ..FaceShape::default()
    };
    close(disp(&thin, 24.0, 22.24)[1], 0.133333, "卧蚕 -1 上缘应下移");
    close(disp(&thin, 24.0, 24.16)[1], -0.133333, "卧蚕 -1 下缘应上移");
}

#[test]
fn eye_bags_tightens_and_puffs() {
    let tight = FaceShape {
        eye_bags: 1.0,
        ..FaceShape::default()
    };
    let lower = disp(&tight, 24.0, 26.4);
    assert!(lower[0].abs() < 1e-6, "眼袋不应横向移动：{lower:?}");
    close(lower[1], -0.118519, "眼袋 +1 带下缘应上移收紧");
    close(disp(&tight, 24.0, 23.84)[1], 0.118519, "眼袋 +1 带上缘应下移");
    let center = disp(&tight, 24.0, 20.0);
    assert!(
        center[0].abs() < 1e-6 && center[1].abs() < 1e-6,
        "眼中心不应被眼袋移动：{center:?}"
    );

    let puffy = FaceShape {
        eye_bags: -1.0,
        ..FaceShape::default()
    };
    close(disp(&puffy, 24.0, 26.4)[1], 0.118519, "眼袋 -1 带下缘应下移");
    close(disp(&puffy, 24.0, 23.84)[1], -0.118519, "眼袋 -1 带上缘应上移");
}

#[test]
fn eye_params_isolate_from_other_features() {
    let fields: [(&str, fn(&mut FaceShape, f32)); 6] = [
        ("眼距", |s, v| s.eye_spacing = v),
        ("开眼角", |s, v| s.inner_corner = v),
        ("眼尾", |s, v| s.outer_corner = v),
        ("眼睑下至", |s, v| s.lower_lid = v),
        ("卧蚕", |s, v| s.aegyo_sal = v),
        ("眼袋", |s, v| s.eye_bags = v),
    ];
    let protected = [
        (32.0, 26.0, "鼻尖"),
        (26.0, 38.0, "左嘴角"),
        (38.0, 38.0, "右嘴角"),
        (32.0, 46.0, "下巴"),
    ];
    for (name, set) in fields {
        for sign in [1.0_f32, -1.0] {
            let mut shape = FaceShape::default();
            set(&mut shape, sign);
            for (x, y, label) in protected {
                let [dx, dy] = disp(&shape, x, y);
                assert!(
                    dx.abs() < 1e-6 && dy.abs() < 1e-6,
                    "{name}({sign}) 不应移动{label}：({x},{y}) -> ({dx},{dy})"
                );
            }
        }
    }
}

#[test]
fn eye_warp_is_bounded_monotone_and_safe() {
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
    // 全部 22 项 ±1：只校验位移上界。
    for sign in [1.0_f32, -1.0] {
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
    }

    // 眼部 6 项 ±1：0.5 像素网格逆映射严格单调，且支撑外为零。
    let eye6 = |sign: f32| FaceShape {
        eye_spacing: sign,
        inner_corner: sign,
        outer_corner: sign,
        lower_lid: sign,
        aegyo_sal: sign,
        eye_bags: sign,
        ..FaceShape::default()
    };
    for sign in [1.0_f32, -1.0] {
        let shape = eye6(sign);
        for y in [12.0_f32, 16.0, 20.0, 22.0, 24.5, 25.0, 26.4, 32.0, 38.0, 46.0] {
            let mut previous = f32::NEG_INFINITY;
            for i in 0..=126 {
                let x = i as f32 * 0.5;
                let source = x + disp(&shape, x, y)[0];
                if i > 0 {
                    assert!(
                        source - previous > 0.05,
                        "眼距/眼尾等横向映射在 ({x}, {y}) 折叠：步长 {}",
                        source - previous
                    );
                }
                previous = source;
            }
        }
        for x in [16.0_f32, 20.16, 24.0, 27.84, 28.0, 32.0, 36.16, 40.0, 43.84, 48.0] {
            let mut previous = f32::NEG_INFINITY;
            for i in 0..=126 {
                let y = i as f32 * 0.5;
                let source = y + disp(&shape, x, y)[1];
                if i > 0 {
                    assert!(
                        source - previous > 0.05,
                        "眼部纵向映射在 ({x}, {y}) 折叠：步长 {}",
                        source - previous
                    );
                }
                previous = source;
            }
        }
        for (x, y) in [(0.0, 0.0), (63.0, 63.0), (0.0, 63.0), (63.0, 5.0)] {
            let [dx, dy] = disp(&shape, x, y);
            assert!(
                dx.abs() < 1e-6 && dy.abs() < 1e-6,
                "支撑之外不应有眼部位移：({x}, {y}) -> ({dx}, {dy})"
            );
        }
    }

    // 两眼重合（退化）时眼部六项均无位移、不产生 NaN。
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
    let shape = eye6(1.0);
    for (x, y) in [(24.0, 20.0), (40.0, 20.0), (24.0, 23.52), (28.0, 20.0)] {
        let [dx, dy] = face_warp_displacement(x, y, &shape, &[degenerate]);
        assert!(
            dx.abs() < 1e-6 && dy.abs() < 1e-6 && dx.is_finite() && dy.is_finite(),
            "退化眼距不应产生位移或 NaN：({x}, {y}) -> ({dx}, {dy})"
        );
    }

    // alpha 保持。
    let image = RgbaImage::from_pixel(64, 64, Rgba([120, 90, 80, 77]));
    let output = apply_face_shape(&image, &all22(1.0), &[FACE]);
    assert!(output.pixels().all(|p| p[3] == 77), "alpha 必须保持不变");
}
