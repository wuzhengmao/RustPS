//! 妆容增强（双眼皮/眉毛/鼻影/发际线阴影/美瞳）引擎契约测试（v0.2.21）。

use image::{Rgba, RgbaImage};
use rustps::engine::{Face, Makeup, apply_makeup, validate_makeup};

const FACE: Face = Face {
    x: 20.0,
    y: 10.0,
    width: 40.0,
    height: 48.0,
    confidence: 0.99,
    landmarks: [
        [30.0, 30.0],
        [50.0, 30.0],
        [40.0, 38.0],
        [33.0, 50.0],
        [47.0, 50.0],
    ],
};

const SKIN: [u8; 4] = [210, 160, 140, 255];

fn skin_image(width: u32, height: u32) -> RgbaImage {
    RgbaImage::from_pixel(width, height, Rgba(SKIN))
}

fn pixel(image: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
    image.get_pixel(x, y).0
}

fn luma(pixel: [u8; 4]) -> f32 {
    0.299 * f32::from(pixel[0]) + 0.587 * f32::from(pixel[1]) + 0.114 * f32::from(pixel[2])
}

fn image_with_iris() -> RgbaImage {
    let mut image = skin_image(100, 100);
    for (cx, cy) in [(30_u32, 30_u32), (50, 30)] {
        for dy in 0..3 {
            for dx in 0..3 {
                image.put_pixel(cx + dx - 1, cy + dy - 1, Rgba([40, 30, 25, 255]));
            }
        }
    }
    image.put_pixel(32, 30, Rgba([240, 240, 240, 255]));
    image.put_pixel(52, 30, Rgba([240, 240, 240, 255]));
    image
}

#[test]
fn makeup_enhance_defaults_preset_and_serde() {
    let makeup = Makeup::default();
    assert!(makeup.is_identity());
    assert_eq!(
        makeup,
        Makeup {
            lipstick: 0.0,
            blush: 0.0,
            eyeshadow: 0.0,
            contour: 0.0,
            highlight: 0.0,
            double_eyelid: 0.0,
            brows: 0.0,
            nose_shadow: 0.0,
            hairline_shadow: 0.0,
            contacts: 0.0,
        }
    );

    let preset = Makeup::preset();
    assert_eq!(preset.lipstick, 0.55);
    assert_eq!(preset.blush, 0.35);
    assert_eq!(preset.eyeshadow, 0.30);
    assert_eq!(preset.contour, 0.25);
    assert_eq!(preset.highlight, 0.30);
    assert_eq!(preset.double_eyelid, 0.35);
    assert_eq!(preset.brows, 0.30);
    assert_eq!(preset.nose_shadow, 0.25);
    assert_eq!(preset.hairline_shadow, 0.20);
    assert_eq!(preset.contacts, 0.30);
    assert!(!preset.is_identity());
    assert!(validate_makeup(&preset).is_ok());

    // 旧草稿/旧配方 JSON 缺少新字段时按 0 恢复。
    let restored: Makeup =
        serde_json::from_str(r#"{"lipstick":0.5,"contacts":0.25}"#).expect("反序列化");
    assert_eq!(restored.lipstick, 0.5);
    assert_eq!(restored.contacts, 0.25);
    assert_eq!(restored.double_eyelid, 0.0);
    assert_eq!(restored.brows, 0.0);
    assert_eq!(restored.nose_shadow, 0.0);
    assert_eq!(restored.hairline_shadow, 0.0);

    let image = skin_image(100, 100);
    let output = apply_makeup(&image, &makeup, &[FACE]);
    assert_eq!(output.as_raw(), image.as_raw());
}

#[test]
fn makeup_enhance_validation_rejects_out_of_range_and_non_finite() {
    let cases = [
        (
            Makeup {
                double_eyelid: 1.1,
                ..Makeup::default()
            },
            "双眼皮强度",
        ),
        (
            Makeup {
                brows: -0.1,
                ..Makeup::default()
            },
            "眉毛强度",
        ),
        (
            Makeup {
                nose_shadow: 1.5,
                ..Makeup::default()
            },
            "鼻影强度",
        ),
        (
            Makeup {
                hairline_shadow: 2.0,
                ..Makeup::default()
            },
            "发际线阴影强度",
        ),
        (
            Makeup {
                contacts: 1.01,
                ..Makeup::default()
            },
            "美瞳强度",
        ),
    ];
    for (makeup, keyword) in cases {
        let error = validate_makeup(&makeup).expect_err("越界应报错");
        assert!(error.contains(keyword), "错误文案缺少「{keyword}」：{error}");
        assert!(
            error.contains("超出允许范围 [0, 1]"),
            "错误文案缺少范围提示：{error}"
        );
    }

    for makeup in [
        Makeup {
            double_eyelid: f32::NAN,
            ..Makeup::default()
        },
        Makeup {
            contacts: f32::INFINITY,
            ..Makeup::default()
        },
    ] {
        let error = validate_makeup(&makeup).expect_err("非有限值应报错");
        assert!(
            error.contains("妆容参数必须是有限数值"),
            "非有限值文案不符：{error}"
        );
    }

    // 边界值 0 与 1 必须接受。
    let edge = Makeup {
        double_eyelid: 1.0,
        brows: 1.0,
        nose_shadow: 1.0,
        hairline_shadow: 1.0,
        contacts: 1.0,
        ..Makeup::default()
    };
    assert!(validate_makeup(&edge).is_ok());
}

#[test]
fn makeup_double_eyelid_darkens_eyelid_crease() {
    let image = skin_image(100, 100);
    let makeup = Makeup {
        double_eyelid: 1.0,
        ..Makeup::default()
    };
    let output = apply_makeup(&image, &makeup, &[FACE]);
    let base = luma(SKIN);
    for (x, y) in [(30_u32, 26_u32), (50, 26)] {
        let p = pixel(&output, x, y);
        assert_ne!(p, SKIN, "双眼皮应作用于上睑 ({x}, {y})：{p:?}");
        assert!(
            luma(p) < base * 0.7,
            "双眼皮应压暗上睑 ({x}, {y})：{p:?}"
        );
        assert_eq!(p[3], 255);
    }
    for (x, y) in [(40_u32, 50_u32), (30, 30), (5, 5)] {
        assert_eq!(pixel(&output, x, y), SKIN, "({x}, {y}) 不应被双眼皮改动");
    }
}

#[test]
fn makeup_brows_darken_skin_and_brow_hair() {
    let mut image = skin_image(100, 100);
    image.put_pixel(30, 23, Rgba([60, 45, 35, 255]));
    image.put_pixel(50, 23, Rgba([60, 45, 35, 255]));
    let makeup = Makeup {
        brows: 1.0,
        ..Makeup::default()
    };
    let output = apply_makeup(&image, &makeup, &[FACE]);
    let hair_luma = luma([60, 45, 35, 255]);
    for (x, y) in [(30_u32, 23_u32), (50, 23)] {
        let p = pixel(&output, x, y);
        assert!(
            luma(p) < hair_luma * 0.75,
            "眉毛应加深暗色眉毛像素 ({x}, {y})：{p:?}"
        );
    }
    let skin = pixel(&output, 30, 24);
    assert!(
        luma(skin) < luma(SKIN) * 0.8,
        "眉毛椭圆内皮肤也应被压暗：{skin:?}"
    );
    for (x, y) in [(40_u32, 50_u32), (30, 26), (30, 30)] {
        assert_eq!(pixel(&output, x, y), SKIN, "({x}, {y}) 不应被眉毛改动");
    }
}

#[test]
fn makeup_nose_shadow_darkens_sides_not_bridge() {
    let image = skin_image(100, 100);
    let makeup = Makeup {
        nose_shadow: 1.0,
        ..Makeup::default()
    };
    let output = apply_makeup(&image, &makeup, &[FACE]);
    let base = luma(SKIN);
    for (x, y) in [(37_u32, 34_u32), (43, 34)] {
        let p = pixel(&output, x, y);
        assert_ne!(p, SKIN, "鼻影应作用于鼻梁侧 ({x}, {y})：{p:?}");
        assert!(luma(p) < base * 0.8, "鼻影应压暗鼻梁侧 ({x}, {y})：{p:?}");
    }
    for (x, y) in [(40_u32, 34_u32), (40, 38), (40, 50), (30, 26), (5, 5)] {
        assert_eq!(pixel(&output, x, y), SKIN, "({x}, {y}) 不应被鼻影改动");
    }
}

#[test]
fn makeup_hairline_shadow_darkens_forehead_top() {
    let image = skin_image(100, 100);
    let makeup = Makeup {
        hairline_shadow: 1.0,
        ..Makeup::default()
    };
    let output = apply_makeup(&image, &makeup, &[FACE]);
    let base = luma(SKIN);
    for (x, y) in [(40_u32, 14_u32), (40, 13)] {
        let p = pixel(&output, x, y);
        assert_ne!(p, SKIN, "发际线阴影应作用于额头上缘 ({x}, {y})：{p:?}");
        assert!(
            luma(p) < base * 0.8,
            "发际线阴影应压暗额头上缘 ({x}, {y})：{p:?}"
        );
    }
    for (x, y) in [(40_u32, 20_u32), (40, 50), (5, 5)] {
        assert_eq!(
            pixel(&output, x, y),
            SKIN,
            "({x}, {y}) 不应被发际线阴影改动"
        );
    }
}

#[test]
fn makeup_contacts_tint_dark_iris_only() {
    let image = image_with_iris();
    let makeup = Makeup {
        contacts: 1.0,
        ..Makeup::default()
    };
    let output = apply_makeup(&image, &makeup, &[FACE]);
    for (x, y) in [(30_u32, 30_u32), (50, 30)] {
        let p = pixel(&output, x, y);
        assert_ne!(p, [40, 30, 25, 255], "美瞳应给暗虹膜上色 ({x}, {y})");
        assert!(p[2] > 40, "美瞳应把暗虹膜向蓝灰混色 ({x}, {y})：{p:?}");
        assert_eq!(p[3], 255);
    }
    // 亮像素（巩膜）与远处皮肤不变。
    for (x, y) in [(32_u32, 30_u32), (52, 30)] {
        assert_eq!(pixel(&output, x, y), [240, 240, 240, 255]);
    }
    for (x, y) in [(40_u32, 50_u32), (5, 5)] {
        assert_eq!(pixel(&output, x, y), SKIN);
    }

    // 全是皮肤的图没有暗像素，美瞳不应改动任何像素。
    let plain = skin_image(100, 100);
    let plain_out = apply_makeup(&plain, &makeup, &[FACE]);
    assert_eq!(plain_out.as_raw(), plain.as_raw());
}

#[test]
fn makeup_enhance_preset_touches_new_regions() {
    let image = image_with_iris();
    let output = apply_makeup(&image, &Makeup::preset(), &[FACE]);
    for (x, y, name) in [
        (30_u32, 26_u32, "双眼皮"),
        (30, 23, "眉毛"),
        (37, 34, "鼻影"),
        (40, 14, "发际线阴影"),
        (30, 30, "美瞳"),
    ] {
        let before = pixel(&image, x, y);
        let after = pixel(&output, x, y);
        assert_ne!(after, before, "{name} 区域 ({x}, {y}) 应发生变化");
        assert_eq!(after[3], 255, "{name} 区域 alpha 应保持不变");
    }
    assert_eq!(pixel(&output, 5, 5), SKIN);
}

#[test]
fn makeup_new_fields_zero_keep_existing_behaviour() {
    let image = image_with_iris();
    let only_lipstick = Makeup {
        lipstick: 1.0,
        ..Makeup::default()
    };
    let output = apply_makeup(&image, &only_lipstick, &[FACE]);
    // 仅打开口红时，新功能区域应保持原样。
    for (x, y, name) in [
        (30_u32, 26_u32, "双眼皮"),
        (30, 23, "眉毛"),
        (37, 34, "鼻影"),
        (40, 14, "发际线阴影"),
        (30, 30, "美瞳"),
    ] {
        assert_eq!(
            pixel(&output, x, y),
            pixel(&image, x, y),
            "{name} 在新字段为 0 时不应改变"
        );
    }
    // 既有口红仍生效。
    assert_ne!(pixel(&output, 40, 50), pixel(&image, 40, 50));
}

#[test]
fn makeup_enhance_isolation_and_alpha() {
    let image = RgbaImage::from_pixel(100, 100, Rgba([210, 160, 140, 200]));
    let cases: [(Makeup, &[(u32, u32)]); 5] = [
        (
            Makeup {
                double_eyelid: 1.0,
                ..Makeup::default()
            },
            &[(40, 50), (30, 30), (30, 23), (37, 34), (40, 14)],
        ),
        (
            Makeup {
                brows: 1.0,
                ..Makeup::default()
            },
            &[(40, 50), (30, 30), (30, 26), (37, 34), (40, 14)],
        ),
        (
            Makeup {
                nose_shadow: 1.0,
                ..Makeup::default()
            },
            &[(40, 50), (40, 34), (30, 26), (30, 23), (40, 14), (30, 30)],
        ),
        (
            Makeup {
                hairline_shadow: 1.0,
                ..Makeup::default()
            },
            &[(40, 50), (40, 20), (30, 26), (30, 23), (37, 34), (30, 30)],
        ),
        (
            Makeup {
                contacts: 1.0,
                ..Makeup::default()
            },
            &[(40, 50), (30, 26), (30, 23), (37, 34), (40, 14)],
        ),
    ];
    for (makeup, protected) in cases {
        let output = apply_makeup(&image, &makeup, &[FACE]);
        for &(x, y) in protected {
            assert_eq!(
                pixel(&output, x, y),
                [210, 160, 140, 200],
                "隔离点 ({x}, {y}) 不应被改动"
            );
        }
    }

    let all = Makeup {
        lipstick: 1.0,
        blush: 1.0,
        eyeshadow: 1.0,
        contour: 1.0,
        highlight: 1.0,
        double_eyelid: 1.0,
        brows: 1.0,
        nose_shadow: 1.0,
        hairline_shadow: 1.0,
        contacts: 1.0,
    };
    let output = apply_makeup(&image, &all, &[FACE]);
    assert!(
        output.pixels().all(|p| p[3] == 200),
        "alpha 必须保持不变"
    );

    // 无人脸与恒等参数必须原样返回。
    let no_face = apply_makeup(&image, &all, &[]);
    assert_eq!(no_face.as_raw(), image.as_raw());
    let identity = apply_makeup(&image, &Makeup::default(), &[FACE]);
    assert_eq!(identity.as_raw(), image.as_raw());
}
