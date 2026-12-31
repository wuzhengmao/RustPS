use image::{Rgba, RgbaImage};
use rustps::engine::portrait::skin_mask;
use rustps::engine::{SkinBeauty, apply_beauty, validate_beauty};

const SKIN: [u8; 4] = [210, 160, 140, 255];

fn solid(width: u32, height: u32, pixel: [u8; 4]) -> RgbaImage {
    RgbaImage::from_pixel(width, height, Rgba(pixel))
}

#[test]
fn beauty_default_is_identity() {
    let default = SkinBeauty::default();
    assert!(default.is_identity());
    assert_eq!(
        default,
        SkinBeauty {
            smooth: 0.0,
            whiten: 0.0,
            tone: 0.0,
            blemish: 0.0,
        }
    );

    let preset = SkinBeauty::preset();
    assert!(!preset.is_identity());
    assert_eq!(preset.smooth, 0.50);
    assert_eq!(preset.whiten, 0.30);
    assert_eq!(preset.tone, 0.10);
    assert_eq!(preset.blemish, 0.40);

    let image = solid(3, 3, SKIN);
    let output = apply_beauty(&image, &default);
    assert_eq!(output.dimensions(), image.dimensions());
    assert_eq!(output.as_raw(), image.as_raw());
}

#[test]
fn beauty_validate_rejects_non_finite() {
    let cases = [
        SkinBeauty {
            smooth: f32::NAN,
            ..SkinBeauty::default()
        },
        SkinBeauty {
            whiten: f32::INFINITY,
            ..SkinBeauty::default()
        },
        SkinBeauty {
            tone: f32::NEG_INFINITY,
            ..SkinBeauty::default()
        },
        SkinBeauty {
            blemish: f32::NAN,
            ..SkinBeauty::default()
        },
    ];
    for beauty in cases {
        assert_eq!(
            validate_beauty(&beauty),
            Err("美颜参数必须是有限数值".to_string())
        );
    }
}

#[test]
fn beauty_validate_rejects_out_of_range() {
    assert_eq!(
        validate_beauty(&SkinBeauty {
            smooth: 1.1,
            ..SkinBeauty::default()
        }),
        Err("磨皮强度 1.1 超出允许范围 [0, 1]".to_string())
    );
    assert_eq!(
        validate_beauty(&SkinBeauty {
            whiten: -0.1,
            ..SkinBeauty::default()
        }),
        Err("美白强度 -0.1 超出允许范围 [0, 1]".to_string())
    );
    assert_eq!(
        validate_beauty(&SkinBeauty {
            tone: 1.5,
            ..SkinBeauty::default()
        }),
        Err("肤色 1.5 超出允许范围 [-1, 1]".to_string())
    );
    assert_eq!(
        validate_beauty(&SkinBeauty {
            blemish: -1.0,
            ..SkinBeauty::default()
        }),
        Err("祛斑强度 -1 超出允许范围 [0, 1]".to_string())
    );

    assert!(validate_beauty(&SkinBeauty::default()).is_ok());
    assert!(
        validate_beauty(&SkinBeauty {
            smooth: 1.0,
            whiten: 1.0,
            tone: -1.0,
            blemish: 1.0,
        })
        .is_ok()
    );
}

#[test]
fn beauty_smoothing_blends_skin_toward_neighbors() {
    let mut image = solid(3, 3, SKIN);
    image.put_pixel(1, 1, Rgba([190, 140, 120, 255]));
    let output = apply_beauty(
        &image,
        &SkinBeauty {
            smooth: 1.0,
            ..SkinBeauty::default()
        },
    );
    assert_eq!(output.dimensions(), (3, 3));
    for pixel in output.pixels() {
        assert_eq!(pixel.0, [208, 158, 138, 255]);
    }
}

#[test]
fn beauty_whiten_lightens_skin_channels() {
    let image = solid(3, 3, SKIN);
    let output = apply_beauty(
        &image,
        &SkinBeauty {
            whiten: 1.0,
            ..SkinBeauty::default()
        },
    );
    for pixel in output.pixels() {
        assert_eq!(pixel.0, [233, 208, 198, 255]);
    }
}

#[test]
fn beauty_tone_warms_or_cools_skin() {
    let image = solid(3, 3, SKIN);
    let warm = apply_beauty(
        &image,
        &SkinBeauty {
            tone: 1.0,
            ..SkinBeauty::default()
        },
    );
    for pixel in warm.pixels() {
        assert_eq!(pixel.0, [222, 164, 132, 255]);
    }

    let cool = apply_beauty(
        &image,
        &SkinBeauty {
            tone: -1.0,
            ..SkinBeauty::default()
        },
    );
    for pixel in cool.pixels() {
        assert_eq!(pixel.0, [198, 156, 148, 255]);
    }
}

#[test]
fn beauty_blemish_lightens_dark_skin_spots() {
    let mut image = solid(7, 7, SKIN);
    image.put_pixel(3, 3, Rgba([150, 110, 100, 255]));
    let output = apply_beauty(
        &image,
        &SkinBeauty {
            blemish: 1.0,
            ..SkinBeauty::default()
        },
    );
    assert_eq!(output.get_pixel(3, 3).0, SKIN);
    for (x, y, pixel) in output.enumerate_pixels() {
        if x == 3 && y == 3 {
            continue;
        }
        assert_eq!(pixel.0, SKIN, "像素 ({x}, {y}) 不应变化");
    }
}

#[test]
fn beauty_preserves_non_skin_pixels_and_alpha() {
    let mut image = RgbaImage::new(4, 4);
    for y in 0..4 {
        for x in 0..4 {
            if x < 2 {
                image.put_pixel(x, y, Rgba([210, 160, 140, 200]));
            } else {
                image.put_pixel(x, y, Rgba([128, 128, 128, 128]));
            }
        }
    }
    let mask = skin_mask(&image);
    assert_eq!(mask[0], 255, "基础皮肤色应被识别为皮肤");
    assert_eq!(mask[3], 0, "中性灰不应被识别为皮肤");

    let output = apply_beauty(
        &image,
        &SkinBeauty {
            smooth: 1.0,
            whiten: 1.0,
            tone: 1.0,
            blemish: 1.0,
        },
    );
    assert_eq!(output.dimensions(), image.dimensions());
    for y in 0..4 {
        for x in 0..4 {
            let pixel = output.get_pixel(x, y).0;
            if x < 2 {
                assert_eq!(pixel[3], 200, "皮肤像素 alpha 应保持不变");
                assert_eq!(pixel, [245, 212, 190, 200]);
            } else {
                assert_eq!(pixel, [128, 128, 128, 128], "非皮肤像素应逐字节不变");
            }
        }
    }
}
