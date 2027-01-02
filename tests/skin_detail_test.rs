//! v0.2.22 皮肤细节引擎测试（黑眼圈、法令纹、颈纹、肤色均匀、油光控制）。

use image::{Rgba, RgbaImage};
use rustps::engine::{Face, SkinBeauty, apply_beauty, validate_beauty};

const FACE: Face = Face {
    x: 16.0,
    y: 8.0,
    width: 32.0,
    height: 40.0,
    confidence: 0.99,
    landmarks: [
        [24.0, 20.0],
        [40.0, 20.0],
        [32.0, 26.0],
        [26.0, 38.0],
        [38.0, 38.0],
    ],
};

const SKIN_DARK: [u8; 4] = [160, 120, 100, 255];
const SKIN_BRIGHT: [u8; 4] = [210, 160, 140, 255];

fn dark_image() -> RgbaImage {
    RgbaImage::from_pixel(64, 64, Rgba(SKIN_DARK))
}

fn bright_image() -> RgbaImage {
    RgbaImage::from_pixel(64, 64, Rgba(SKIN_BRIGHT))
}

fn pixel(image: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
    image.get_pixel(x, y).0
}

fn luma(pixel: [u8; 4]) -> f32 {
    0.299 * f32::from(pixel[0]) + 0.587 * f32::from(pixel[1]) + 0.114 * f32::from(pixel[2])
}

fn chroma_cb(pixel: [u8; 4]) -> f32 {
    128.0 - 0.168736 * f32::from(pixel[0]) - 0.331264 * f32::from(pixel[1]) + 0.5 * f32::from(pixel[2])
}

fn chroma_cr(pixel: [u8; 4]) -> f32 {
    128.0 + 0.5 * f32::from(pixel[0]) - 0.418688 * f32::from(pixel[1]) - 0.081312 * f32::from(pixel[2])
}

#[test]
fn skin_detail_default_preset_and_serde() {
    let default = SkinBeauty::default();
    assert!(default.is_identity());
    assert!(!default.needs_faces());
    assert_eq!(
        default,
        SkinBeauty {
            smooth: 0.0,
            whiten: 0.0,
            tone: 0.0,
            blemish: 0.0,
            dark_circles: 0.0,
            nasolabial: 0.0,
            neck_lines: 0.0,
            even_tone: 0.0,
            oil_control: 0.0,
        }
    );

    let preset = SkinBeauty::preset();
    assert!(!preset.is_identity());
    assert_eq!(preset.smooth, 0.50);
    assert_eq!(preset.whiten, 0.30);
    assert_eq!(preset.tone, 0.10);
    assert_eq!(preset.blemish, 0.40);
    assert_eq!(preset.dark_circles, 0.35);
    assert_eq!(preset.nasolabial, 0.30);
    assert_eq!(preset.neck_lines, 0.25);
    assert_eq!(preset.even_tone, 0.30);
    assert_eq!(preset.oil_control, 0.25);
    assert!(preset.needs_faces());

    let from_old_json: SkinBeauty =
        serde_json::from_str(r#"{"smooth":0.2,"whiten":0.1}"#).expect("旧参数 JSON 应可反序列化");
    assert_eq!(from_old_json.smooth, 0.2);
    assert_eq!(from_old_json.whiten, 0.1);
    assert_eq!(from_old_json.dark_circles, 0.0);
    assert_eq!(from_old_json.nasolabial, 0.0);
    assert_eq!(from_old_json.neck_lines, 0.0);
    assert_eq!(from_old_json.even_tone, 0.0);
    assert_eq!(from_old_json.oil_control, 0.0);

    let only_even = SkinBeauty {
        even_tone: 0.5,
        ..SkinBeauty::default()
    };
    assert!(!only_even.needs_faces());
    let only_dark = SkinBeauty {
        dark_circles: 0.5,
        ..SkinBeauty::default()
    };
    assert!(only_dark.needs_faces());
}

#[test]
fn skin_detail_validate_rejects_out_of_range_and_non_finite() {
    let cases = [
        (
            SkinBeauty {
                dark_circles: 1.1,
                ..SkinBeauty::default()
            },
            "黑眼圈强度 1.1 超出允许范围 [0, 1]",
        ),
        (
            SkinBeauty {
                nasolabial: -0.1,
                ..SkinBeauty::default()
            },
            "法令纹强度 -0.1 超出允许范围 [0, 1]",
        ),
        (
            SkinBeauty {
                neck_lines: 1.5,
                ..SkinBeauty::default()
            },
            "颈纹强度 1.5 超出允许范围 [0, 1]",
        ),
        (
            SkinBeauty {
                even_tone: 2.0,
                ..SkinBeauty::default()
            },
            "肤色均匀强度 2 超出允许范围 [0, 1]",
        ),
        (
            SkinBeauty {
                oil_control: 1.01,
                ..SkinBeauty::default()
            },
            "油光控制强度 1.01 超出允许范围 [0, 1]",
        ),
    ];
    for (beauty, expected) in cases {
        assert_eq!(validate_beauty(&beauty), Err(expected.to_string()));
    }

    let non_finite = SkinBeauty {
        dark_circles: f32::NAN,
        ..SkinBeauty::default()
    };
    assert_eq!(
        validate_beauty(&non_finite),
        Err("美颜参数必须是有限数值".to_string())
    );

    assert!(
        validate_beauty(&SkinBeauty {
            smooth: 1.0,
            whiten: 1.0,
            tone: -1.0,
            blemish: 1.0,
            dark_circles: 1.0,
            nasolabial: 0.0,
            neck_lines: 1.0,
            even_tone: 0.0,
            oil_control: 1.0,
        })
        .is_ok()
    );
}

#[test]
fn skin_detail_dark_circles_lighten_under_eyes() {
    let image = dark_image();
    let beauty = SkinBeauty {
        dark_circles: 1.0,
        ..SkinBeauty::default()
    };
    let out = apply_beauty(&image, &beauty, &[FACE]);
    assert_eq!(pixel(&out, 24, 24), [182, 136, 114, 255], "左眼黑眼圈中心");
    assert_eq!(pixel(&out, 40, 24), [182, 136, 114, 255], "右眼黑眼圈中心");
    assert_eq!(pixel(&out, 24, 25), [174, 130, 109, 255], "黑眼圈边缘");
    for (x, y) in [
        (24, 20),
        (40, 20),
        (32, 26),
        (26, 38),
        (38, 38),
        (32, 38),
        (32, 48),
    ] {
        assert_eq!(
            pixel(&out, x, y),
            SKIN_DARK,
            "保护点 ({x},{y}) 不应被黑眼圈带动"
        );
    }

    let half = apply_beauty(
        &image,
        &SkinBeauty {
            dark_circles: 0.5,
            ..SkinBeauty::default()
        },
        &[FACE],
    );
    assert_eq!(pixel(&half, 24, 24), [171, 128, 107, 255], "半档强度");

    let bright_out = apply_beauty(&bright_image(), &beauty, &[FACE]);
    assert_eq!(
        pixel(&bright_out, 24, 24),
        SKIN_BRIGHT,
        "亮皮肤 dark 门控为 0 不应变化"
    );
}

#[test]
fn skin_detail_nasolabial_lightens_folds() {
    let image = dark_image();
    let beauty = SkinBeauty {
        nasolabial: 1.0,
        ..SkinBeauty::default()
    };
    let out = apply_beauty(&image, &beauty, &[FACE]);
    assert_eq!(pixel(&out, 29, 32), [179, 134, 112, 255], "左侧法令纹中心");
    assert_eq!(pixel(&out, 35, 32), [179, 134, 112, 255], "右侧法令纹中心");
    assert_eq!(pixel(&out, 29, 33), [176, 132, 110, 255], "法令纹中段");
    assert_eq!(pixel(&out, 29, 34), [170, 127, 106, 255], "法令纹下段");
    assert_eq!(pixel(&out, 29, 35), [163, 122, 102, 255], "法令纹边缘");
    for (x, y) in [(32, 26), (26, 38), (38, 38), (32, 38), (24, 20), (40, 20)] {
        assert_eq!(
            pixel(&out, x, y),
            SKIN_DARK,
            "保护点 ({x},{y}) 不应被法令纹带动"
        );
    }
}

#[test]
fn skin_detail_neck_lines_lightens_neck() {
    let image = dark_image();
    let beauty = SkinBeauty {
        neck_lines: 1.0,
        ..SkinBeauty::default()
    };
    let out = apply_beauty(&image, &beauty, &[FACE]);
    assert_eq!(pixel(&out, 32, 58), [176, 132, 110, 255], "颈纹中心");
    assert_eq!(pixel(&out, 32, 56), [173, 130, 108, 255], "颈纹上缘");
    assert_eq!(pixel(&out, 24, 58), [166, 125, 104, 255], "颈纹左侧");
    for (x, y) in [(32, 48), (32, 38), (32, 26), (24, 24), (29, 32)] {
        assert_eq!(
            pixel(&out, x, y),
            SKIN_DARK,
            "保护点 ({x},{y}) 不应被颈纹带动"
        );
    }
}

#[test]
fn skin_detail_even_tone_balances_cheeks() {
    let mut image = RgbaImage::new(8, 8);
    for y in 0..8 {
        for x in 0..8 {
            let color = if x < 4 {
                [210, 160, 140, 255]
            } else {
                [200, 150, 120, 255]
            };
            image.put_pixel(x, y, Rgba(color));
        }
    }
    let out = apply_beauty(
        &image,
        &SkinBeauty {
            even_tone: 1.0,
            ..SkinBeauty::default()
        },
        &[],
    );
    let left = pixel(&out, 0, 0);
    let right = pixel(&out, 7, 7);
    assert_eq!(left, [210, 160, 138, 255]);
    assert_eq!(right, [200, 150, 122, 255]);

    let cb_before = (chroma_cb([210, 160, 140, 255]) - chroma_cb([200, 150, 120, 255])).abs();
    let cr_before = (chroma_cr([210, 160, 140, 255]) - chroma_cr([200, 150, 120, 255])).abs();
    let cb_after = (chroma_cb(left) - chroma_cb(right)).abs();
    let cr_after = (chroma_cr(left) - chroma_cr(right)).abs();
    assert!(cb_after <= cb_before * 0.65, "Cb 差应收窄：{cb_before} → {cb_after}");
    assert!(cr_after <= cr_before * 0.65, "Cr 差应收窄：{cr_before} → {cr_after}");
    assert!(
        (luma(left) - luma([210, 160, 140, 255])).abs() < 0.5,
        "亮度应基本保持不变（仅量化误差）：{}",
        luma(left)
    );
    assert!(
        (luma(right) - luma([200, 150, 120, 255])).abs() < 0.5,
        "亮度应基本保持不变（仅量化误差）：{}",
        luma(right)
    );

    // 单色图色度均值与本身相同，应无变化。
    let single = dark_image();
    let same = apply_beauty(
        &single,
        &SkinBeauty {
            even_tone: 1.0,
            ..SkinBeauty::default()
        },
        &[],
    );
    assert_eq!(pixel(&same, 24, 24), SKIN_DARK, "单色图肤色均匀应无变化");
}

#[test]
fn skin_detail_oil_control_tones_down_highlights() {
    let image = RgbaImage::from_pixel(8, 8, Rgba([250, 220, 205, 255]));
    let full = apply_beauty(
        &image,
        &SkinBeauty {
            oil_control: 1.0,
            ..SkinBeauty::default()
        },
        &[],
    );
    assert_eq!(pixel(&full, 0, 0), [225, 198, 185, 255]);

    let half = apply_beauty(
        &image,
        &SkinBeauty {
            oil_control: 0.5,
            ..SkinBeauty::default()
        },
        &[],
    );
    assert_eq!(pixel(&half, 0, 0), [238, 209, 195, 255]);

    for color in [[210, 160, 140, 255], [220, 180, 160, 255]] {
        let normal = RgbaImage::from_pixel(8, 8, Rgba(color));
        let out = apply_beauty(
            &normal,
            &SkinBeauty {
                oil_control: 1.0,
                ..SkinBeauty::default()
            },
            &[],
        );
        assert_eq!(
            pixel(&out, 0, 0),
            color,
            "未超过 190 阈值的皮肤不应被油光控制改变"
        );
    }

    let gray = RgbaImage::from_pixel(8, 8, Rgba([220, 220, 220, 255]));
    let out = apply_beauty(
        &gray,
        &SkinBeauty {
            oil_control: 1.0,
            ..SkinBeauty::default()
        },
        &[],
    );
    assert_eq!(
        pixel(&out, 0, 0),
        [220, 220, 220, 255],
        "非皮肤高亮像素不应被油光控制改变"
    );
}

#[test]
fn skin_detail_face_features_require_faces() {
    let image = dark_image();
    let beauty = SkinBeauty {
        dark_circles: 1.0,
        nasolabial: 1.0,
        neck_lines: 1.0,
        ..SkinBeauty::default()
    };
    let no_faces = apply_beauty(&image, &beauty, &[]);
    assert_eq!(
        no_faces.as_raw(),
        image.as_raw(),
        "无人脸时黑眼圈/法令纹/颈纹应跳过"
    );

    let with_face = apply_beauty(&image, &beauty, &[FACE]);
    assert_ne!(pixel(&with_face, 24, 24), SKIN_DARK, "有人脸时黑眼圈生效");
    assert_ne!(pixel(&with_face, 29, 32), SKIN_DARK, "有人脸时法令纹生效");
    assert_ne!(pixel(&with_face, 32, 58), SKIN_DARK, "有人脸时颈纹生效");

    // 无人脸时肤色均匀与油光控制不依赖人脸，照常生效。
    let mut two_tone = RgbaImage::new(8, 8);
    for y in 0..8 {
        for x in 0..8 {
            let color = if x < 4 {
                [210, 160, 140, 255]
            } else {
                [200, 150, 120, 255]
            };
            two_tone.put_pixel(x, y, Rgba(color));
        }
    }
    let even = apply_beauty(
        &two_tone,
        &SkinBeauty {
            even_tone: 1.0,
            ..SkinBeauty::default()
        },
        &[],
    );
    assert_eq!(pixel(&even, 0, 0), [210, 160, 138, 255]);
}

#[test]
fn skin_detail_preserves_non_skin_pixels_and_alpha() {
    let mut image = RgbaImage::new(64, 64);
    for y in 0..64 {
        for x in 0..64 {
            let color = if x < 32 {
                [160, 120, 100, 200]
            } else {
                [128, 128, 128, 200]
            };
            image.put_pixel(x, y, Rgba(color));
        }
    }
    let beauty = SkinBeauty {
        smooth: 0.0,
        whiten: 0.0,
        tone: 0.0,
        blemish: 0.0,
        dark_circles: 1.0,
        nasolabial: 1.0,
        neck_lines: 1.0,
        even_tone: 1.0,
        oil_control: 1.0,
    };
    let out = apply_beauty(&image, &beauty, &[FACE]);
    for y in 0..64 {
        for x in 0..64 {
            let p = pixel(&out, x, y);
            if x >= 32 {
                assert_eq!(p, [128, 128, 128, 200], "非皮肤像素 ({x},{y}) 应逐字节不变");
            } else {
                assert_eq!(p[3], 200, "皮肤像素 alpha 应保持不变");
            }
        }
    }
    assert_ne!(
        pixel(&out, 24, 24),
        [160, 120, 100, 200],
        "皮肤像素应被皮肤细节处理"
    );
}

#[test]
fn skin_detail_features_are_isolated() {
    let image = dark_image();
    let cases = [
        (
            SkinBeauty {
                dark_circles: 1.0,
                ..SkinBeauty::default()
            },
            (24, 24),
            [(29, 32), (32, 58)],
        ),
        (
            SkinBeauty {
                nasolabial: 1.0,
                ..SkinBeauty::default()
            },
            (29, 32),
            [(24, 24), (32, 58)],
        ),
        (
            SkinBeauty {
                neck_lines: 1.0,
                ..SkinBeauty::default()
            },
            (32, 58),
            [(24, 24), (29, 32)],
        ),
    ];
    for (beauty, changed, others) in cases {
        let out = apply_beauty(&image, &beauty, &[FACE]);
        assert_ne!(
            pixel(&out, changed.0, changed.1),
            SKIN_DARK,
            "特征中心应被提亮"
        );
        for (x, y) in others {
            assert_eq!(
                pixel(&out, x, y),
                SKIN_DARK,
                "其它特征中心 ({x},{y}) 不应被带动"
            );
        }
    }
}
