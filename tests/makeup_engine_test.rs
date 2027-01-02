use image::{Rgba, RgbaImage};
use rustps::engine::{Face, Makeup, apply_makeup, validate_makeup};

/// 样例人脸：眼距 20、嘴角宽 14，覆盖传统五关键点布局。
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

#[test]
fn makeup_default_is_identity() {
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

    let image = skin_image(100, 100);
    let output = apply_makeup(&image, &makeup, &[FACE]);
    assert_eq!(output.dimensions(), image.dimensions());
    assert_eq!(output.as_raw(), image.as_raw());
}

#[test]
fn makeup_validate_rejects_non_finite() {
    for makeup in [
        Makeup {
            lipstick: f32::NAN,
            ..Makeup::default()
        },
        Makeup {
            blush: f32::INFINITY,
            ..Makeup::default()
        },
        Makeup {
            eyeshadow: f32::NEG_INFINITY,
            ..Makeup::default()
        },
        Makeup {
            contour: f32::NAN,
            ..Makeup::default()
        },
        Makeup {
            highlight: f32::INFINITY,
            ..Makeup::default()
        },
    ] {
        assert_eq!(
            validate_makeup(&makeup),
            Err("妆容参数必须是有限数值".to_string())
        );
    }
}

#[test]
fn makeup_validate_rejects_out_of_range() {
    let cases = [
        (
            Makeup {
                lipstick: 1.1,
                ..Makeup::default()
            },
            "口红强度 1.1 超出允许范围 [0, 1]",
        ),
        (
            Makeup {
                blush: -0.1,
                ..Makeup::default()
            },
            "腮红强度 -0.1 超出允许范围 [0, 1]",
        ),
        (
            Makeup {
                eyeshadow: 1.5,
                ..Makeup::default()
            },
            "眼影强度 1.5 超出允许范围 [0, 1]",
        ),
        (
            Makeup {
                contour: -2.0,
                ..Makeup::default()
            },
            "修容强度 -2 超出允许范围 [0, 1]",
        ),
        (
            Makeup {
                highlight: 2.0,
                ..Makeup::default()
            },
            "高光强度 2 超出允许范围 [0, 1]",
        ),
    ];
    for (makeup, expected) in cases {
        assert_eq!(
            validate_makeup(&makeup).expect_err("越界应被拒绝"),
            expected
        );
    }
}

#[test]
fn makeup_no_faces_returns_clone() {
    let image = skin_image(100, 100);
    let preset = Makeup::preset();
    let no_face = apply_makeup(&image, &preset, &[]);
    assert_eq!(no_face.as_raw(), image.as_raw());
    let identity = apply_makeup(&image, &Makeup::default(), &[FACE]);
    assert_eq!(identity.as_raw(), image.as_raw());
}

#[test]
fn makeup_lipstick_tints_mouth() {
    let image = skin_image(100, 100);
    let makeup = Makeup {
        lipstick: 1.0,
        ..Makeup::default()
    };
    let output = apply_makeup(&image, &makeup, &[FACE]);
    let mouth = pixel(&output, 40, 50);
    assert!(
        mouth[1] < 120 && mouth[2] < 120,
        "口红应给嘴部着上红色调：{mouth:?}"
    );
    // 眼线与背景区域不受影响。
    assert_eq!(pixel(&output, 40, 30), SKIN);
    assert_eq!(pixel(&output, 5, 5), SKIN);
}

#[test]
fn makeup_blush_tints_cheeks() {
    let image = skin_image(100, 100);
    let makeup = Makeup {
        blush: 1.0,
        ..Makeup::default()
    };
    let output = apply_makeup(&image, &makeup, &[FACE]);
    for (x, y) in [(28, 48), (52, 48)] {
        let cheek = pixel(&output, x, y);
        assert_ne!(cheek, SKIN, "腮红应作用于脸颊 ({x}, {y})：{cheek:?}");
        assert!(cheek[0] > SKIN[0], "腮红应提升红通道：{cheek:?}");
    }
    // 嘴部位于腮红椭圆之外，不应改动。
    assert_eq!(pixel(&output, 40, 50), SKIN);
    assert_eq!(pixel(&output, 5, 5), SKIN);
}

#[test]
fn makeup_eyeshadow_tints_eye_area() {
    let image = skin_image(100, 100);
    let makeup = Makeup {
        eyeshadow: 1.0,
        ..Makeup::default()
    };
    let output = apply_makeup(&image, &makeup, &[FACE]);
    for (x, y) in [(30, 27), (50, 27)] {
        let shadow = pixel(&output, x, y);
        assert_ne!(shadow, SKIN, "眼影应作用于眼睑 ({x}, {y})：{shadow:?}");
        assert!(shadow[0] < SKIN[0], "眼影应压暗红通道：{shadow:?}");
    }
    assert_eq!(pixel(&output, 40, 50), SKIN);
    assert_eq!(pixel(&output, 5, 5), SKIN);
}

#[test]
fn makeup_contour_darkens_face_sides() {
    let image = skin_image(100, 100);
    let makeup = Makeup {
        contour: 1.0,
        ..Makeup::default()
    };
    let output = apply_makeup(&image, &makeup, &[FACE]);
    let base = luma(SKIN);
    for (x, y) in [(22, 44), (58, 44)] {
        let side = pixel(&output, x, y);
        assert!(
            luma(side) < base * 0.8,
            "修容应明显压暗脸侧 ({x}, {y})：{side:?}"
        );
    }
    assert_eq!(pixel(&output, 40, 50), SKIN);
    assert_eq!(pixel(&output, 5, 5), SKIN);
}

#[test]
fn makeup_highlight_brightens_t_zone() {
    let image = skin_image(100, 100);
    let makeup = Makeup {
        highlight: 1.0,
        ..Makeup::default()
    };
    let output = apply_makeup(&image, &makeup, &[FACE]);
    let base = luma(SKIN);
    for (x, y) in [(40, 20), (40, 34), (40, 56)] {
        let bright = pixel(&output, x, y);
        assert!(
            luma(bright) > base + 10.0,
            "高光应提亮 ({x}, {y})：{bright:?}"
        );
    }
    assert_eq!(pixel(&output, 40, 50), SKIN);
    assert_eq!(pixel(&output, 5, 5), SKIN);
}

#[test]
fn makeup_preset_applies_all_features() {
    let image = skin_image(100, 100);
    let makeup = Makeup::preset();
    assert_eq!(
        makeup,
        Makeup {
            lipstick: 0.55,
            blush: 0.35,
            eyeshadow: 0.30,
            contour: 0.25,
            highlight: 0.30,
            double_eyelid: 0.35,
            brows: 0.30,
            nose_shadow: 0.25,
            hairline_shadow: 0.20,
            contacts: 0.30,
        }
    );
    let output = apply_makeup(&image, &makeup, &[FACE]);
    assert_eq!(output.dimensions(), image.dimensions());
    // 既有的五个特征与新增的皮肤类特征各自的目标区域都应发生变化。
    for (x, y, name) in [
        (40, 50, "口红"),
        (28, 48, "腮红"),
        (30, 27, "眼影"),
        (22, 44, "修容"),
        (40, 20, "高光"),
        (30, 26, "双眼皮"),
        (30, 23, "眉毛"),
        (37, 34, "鼻影"),
        (40, 14, "发际线阴影"),
    ] {
        let pixel = output.get_pixel(x, y).0;
        assert_ne!(pixel, SKIN, "{name} 区域 ({x}, {y}) 应发生变化");
        assert_eq!(pixel[3], 255, "{name} 区域 alpha 应保持不变");
    }
    // 远离人脸的区域不受影响。
    assert_eq!(output.get_pixel(5, 5).0, SKIN);
    assert_eq!(output.get_pixel(95, 95).0, SKIN);
}

#[test]
fn makeup_preserves_non_skin_pixels_and_alpha() {
    let mut image = RgbaImage::from_pixel(100, 100, Rgba([210, 160, 140, 200]));
    // 嘴部中心放一块非皮肤灰像素：不应被化妆着色。
    image.put_pixel(40, 50, Rgba([128, 128, 128, 200]));
    let makeup = Makeup {
        lipstick: 1.0,
        ..Makeup::default()
    };
    let output = apply_makeup(&image, &makeup, &[FACE]);

    assert_eq!(pixel(&output, 40, 50), [128, 128, 128, 200]);
    assert_eq!(pixel(&output, 5, 5), [210, 160, 140, 200]);
    // 同一嘴唇区域内的皮肤像素仍会被着色。
    assert_ne!(pixel(&output, 40, 47), [210, 160, 140, 200]);
    for pixel in output.pixels() {
        assert_eq!(pixel.0[3], 200, "alpha 应保持不变：{:?}", pixel.0);
    }
}
