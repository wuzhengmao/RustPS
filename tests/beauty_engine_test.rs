use image::{Rgba, RgbaImage};
use rustps::engine::portrait::skin_mask;
use rustps::engine::{SkinBeauty, apply_beauty, validate_beauty};

const SKIN: [u8; 4] = [210, 160, 140, 255];

fn solid(width: u32, height: u32, pixel: [u8; 4]) -> RgbaImage {
    RgbaImage::from_pixel(width, height, Rgba(pixel))
}

fn luma(pixel: [u8; 4]) -> f32 {
    0.299 * pixel[0] as f32 + 0.587 * pixel[1] as f32 + 0.114 * pixel[2] as f32
}

fn region_stddev_luma(image: &RgbaImage, x0: u32, x1: u32, y0: u32, y1: u32) -> f32 {
    let mut sum = 0.0;
    let mut sum_sq = 0.0;
    let mut count = 0.0;
    for y in y0..y1 {
        for x in x0..x1 {
            let value = luma(image.get_pixel(x, y).0);
            sum += value;
            sum_sq += value * value;
            count += 1.0;
        }
    }
    let mean = sum / count;
    (sum_sq / count - mean * mean).max(0.0).sqrt()
}

fn region_mean_luma(image: &RgbaImage, x0: u32, x1: u32, y0: u32, y1: u32) -> f32 {
    let mut sum = 0.0;
    let mut count = 0.0;
    for y in y0..y1 {
        for x in x0..x1 {
            sum += luma(image.get_pixel(x, y).0);
            count += 1.0;
        }
    }
    sum / count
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

    let image = solid(3, 3, SKIN);
    let output = apply_beauty(&image, &default, &[]);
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
            dark_circles: 1.0,
            nasolabial: 1.0,
            neck_lines: 1.0,
            even_tone: 1.0,
            oil_control: 1.0,
        })
        .is_ok()
    );
}

#[test]
fn beauty_smoothing_blends_skin_toward_neighbors() {
    // 场景一：皮肤区的细碎噪声应被平滑掉，非皮肤区域逐字节不变。
    let mut image = RgbaImage::new(16, 16);
    for y in 0..16 {
        for x in 0..16 {
            if x < 12 {
                let pixel = if (x + y) % 2 == 0 {
                    [200, 150, 130, 255]
                } else {
                    [192, 142, 122, 255]
                };
                image.put_pixel(x, y, Rgba(pixel));
            } else {
                image.put_pixel(x, y, Rgba([128, 128, 128, 128]));
            }
        }
    }
    let output = apply_beauty(
        &image,
        &SkinBeauty {
            smooth: 1.0,
            ..SkinBeauty::default()
        },
        &[],
    );
    assert_eq!(output.dimensions(), (16, 16));
    let before = region_stddev_luma(&image, 2, 10, 2, 14);
    let after = region_stddev_luma(&output, 2, 10, 2, 14);
    assert!(before > 3.0, "测试图应带噪声，before={before}");
    assert!(
        after < before * 0.6,
        "磨皮应明显降低皮肤噪声：before={before} after={after}"
    );
    for y in 0..16 {
        for x in 12..16 {
            assert_eq!(
                output.get_pixel(x, y).0,
                [128, 128, 128, 128],
                "非皮肤像素 ({x}, {y}) 应逐字节不变"
            );
        }
    }
    for pixel in output.pixels() {
        assert!(
            pixel.0[3] == 255 || pixel.0[3] == 128,
            "alpha 应保持不变：{:?}",
            pixel.0
        );
    }

    // 场景二：两种肤色之间的边界不应被糊掉（保留大部分明暗对比）。
    let mut edge_image = solid(16, 16, [200, 150, 130, 255]);
    for y in 0..16 {
        for x in 8..16 {
            edge_image.put_pixel(x, y, Rgba([130, 100, 85, 255]));
        }
    }
    let edge_before = region_mean_luma(&edge_image, 1, 6, 0, 16) - region_mean_luma(&edge_image, 10, 15, 0, 16);
    let edge_output = apply_beauty(
        &edge_image,
        &SkinBeauty {
            smooth: 1.0,
            ..SkinBeauty::default()
        },
        &[],
    );
    let edge_after = region_mean_luma(&edge_output, 1, 6, 0, 16) - region_mean_luma(&edge_output, 10, 15, 0, 16);
    assert!(
        edge_after > edge_before * 0.7,
        "磨皮应保住肤色边界对比：before={edge_before} after={edge_after}"
    );
}

#[test]
fn beauty_whiten_lightens_skin_channels() {
    let image = solid(4, 4, [190, 140, 120, 200]);
    let output = apply_beauty(
        &image,
        &SkinBeauty {
            whiten: 1.0,
            ..SkinBeauty::default()
        },
        &[],
    );
    let before = luma([190, 140, 120, 200]);
    for pixel in output.pixels() {
        assert_eq!(pixel.0[3], 200, "alpha 应保持不变");
        let after = luma(pixel.0);
        assert!(
            after > before + 10.0,
            "美白应提升亮度：before={before} after={after} pixel={:?}",
            pixel.0
        );
        assert!(
            pixel.0[0] >= pixel.0[1] && pixel.0[1] >= pixel.0[2],
            "美白应保持暖色通道顺序、不泛灰：{:?}",
            pixel.0
        );
        assert!(after < 250.0, "美白不应直接过曝到白色：{:?}", pixel.0);
    }
}

#[test]
fn beauty_tone_warms_or_cools_skin() {
    let image = solid(4, 4, [190, 140, 120, 255]);
    let base_warmth = 190 - 120;
    let warm = apply_beauty(
        &image,
        &SkinBeauty {
            tone: 1.0,
            ..SkinBeauty::default()
        },
        &[],
    );
    let cool = apply_beauty(
        &image,
        &SkinBeauty {
            tone: -1.0,
            ..SkinBeauty::default()
        },
        &[],
    );
    let warm_pixel = warm.get_pixel(0, 0).0;
    let cool_pixel = cool.get_pixel(0, 0).0;
    assert!(
        warm_pixel[0] as i32 - warm_pixel[2] as i32 > base_warmth + 4,
        "肤色 +1 应更暖：{:?}",
        warm_pixel
    );
    assert!(
        (cool_pixel[0] as i32 - cool_pixel[2] as i32) < base_warmth - 4,
        "肤色 -1 应更冷：{:?}",
        cool_pixel
    );
    for pixel in warm.pixels().chain(cool.pixels()) {
        assert_eq!(pixel.0[3], 255, "alpha 应保持不变");
    }
}

#[test]
fn beauty_blemish_lightens_dark_skin_spots() {
    let mut image = solid(16, 16, [200, 150, 130, 255]);
    for (x, y) in [(7, 7), (8, 7), (7, 8), (8, 8)] {
        image.put_pixel(x, y, Rgba([160, 118, 100, 255]));
    }
    let output = apply_beauty(
        &image,
        &SkinBeauty {
            blemish: 1.0,
            ..SkinBeauty::default()
        },
        &[],
    );
    let before = luma([160, 118, 100, 255]);
    let after = luma(output.get_pixel(7, 7).0);
    assert!(
        after > before + 5.0,
        "祛斑应提亮暗斑：before={before} after={after} pixel={:?}",
        output.get_pixel(7, 7).0
    );
    assert_eq!(output.get_pixel(7, 7).0[3], 255, "alpha 应保持不变");
    assert_eq!(
        output.get_pixel(0, 0).0,
        [200, 150, 130, 255],
        "远离暗斑的皮肤像素不应变化"
    );
    assert_eq!(
        output.get_pixel(15, 15).0,
        [200, 150, 130, 255],
        "远离暗斑的皮肤像素不应变化"
    );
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
            dark_circles: 1.0,
            nasolabial: 1.0,
            neck_lines: 1.0,
            even_tone: 1.0,
            oil_control: 1.0,
        },
        &[],
    );
    assert_eq!(output.dimensions(), image.dimensions());
    for y in 0..4 {
        for x in 0..4 {
            let pixel = output.get_pixel(x, y).0;
            if x < 2 {
                assert_eq!(pixel[3], 200, "皮肤像素 alpha 应保持不变");
                if x == 0 {
                    assert_ne!(
                        pixel,
                        [210, 160, 140, 200],
                        "皮肤像素应被美颜处理"
                    );
                }
            } else {
                assert_eq!(pixel, [128, 128, 128, 128], "非皮肤像素应逐字节不变");
            }
        }
    }
}
