use image::{Rgba, RgbaImage};
use rustps::engine::detail::{Detail, apply_detail, validate_detail};

/// 独立参考实现：3×3 钳制邻域均值。
fn reference_mean(image: &RgbaImage, x: u32, y: u32, channel: usize) -> f32 {
    let width = image.width() as i64;
    let height = image.height() as i64;
    let mut sum = 0u32;
    for dy in -1i64..=1 {
        for dx in -1i64..=1 {
            let sx = (x as i64 + dx).clamp(0, width - 1) as u32;
            let sy = (y as i64 + dy).clamp(0, height - 1) as u32;
            sum += u32::from(image.get_pixel(sx, sy)[channel]);
        }
    }
    sum as f32 / 9.0
}

fn clamp_channel(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

fn reference_denoise(image: &RgbaImage, strength: f32) -> RgbaImage {
    let mut output = image.clone();
    for y in 0..image.height() {
        for x in 0..image.width() {
            for channel in 0..3 {
                let value = f32::from(image.get_pixel(x, y)[channel]);
                let mean = reference_mean(image, x, y, channel);
                let target = clamp_channel(value + (mean - value) * strength);
                output.get_pixel_mut(x, y)[channel] = target;
            }
        }
    }
    output
}

fn reference_sharpen(image: &RgbaImage, amount: f32) -> RgbaImage {
    let mut output = image.clone();
    for y in 0..image.height() {
        for x in 0..image.width() {
            for channel in 0..3 {
                let value = f32::from(image.get_pixel(x, y)[channel]);
                let mean = reference_mean(image, x, y, channel);
                let target = clamp_channel(value + amount * (value - mean));
                output.get_pixel_mut(x, y)[channel] = target;
            }
        }
    }
    output
}

fn patterned_image() -> RgbaImage {
    RgbaImage::from_fn(5, 4, |x, y| {
        let v = ((x * 53 + y * 97 + (x * y) * 31) % 256) as u8;
        Rgba([
            v,
            255u8.wrapping_sub(v.wrapping_mul(3)),
            v.wrapping_add(17),
            40 + ((x * 41 + y * 23) % 200) as u8,
        ])
    })
}

#[test]
fn detail_default_is_identity_and_preserves_pixels() {
    let default = Detail::default();
    assert_eq!(default.sharpen_amount, 0.0);
    assert_eq!(default.denoise_strength, 0.0);
    assert!(default.is_identity());

    let image = patterned_image();
    let output = apply_detail(&image, &default);
    assert_eq!(output.dimensions(), image.dimensions());
    assert_eq!(output.as_raw(), image.as_raw());
}

#[test]
fn detail_validation_rejects_out_of_range() {
    assert_eq!(
        validate_detail(f32::NAN, 0.0).unwrap_err(),
        "细节参数必须是有限数值"
    );
    assert_eq!(
        validate_detail(0.0, f32::INFINITY).unwrap_err(),
        "细节参数必须是有限数值"
    );
    assert_eq!(
        validate_detail(f32::NEG_INFINITY, 0.0).unwrap_err(),
        "细节参数必须是有限数值"
    );

    assert_eq!(
        validate_detail(4.0, 0.5).unwrap_err(),
        "锐化强度 4 超出允许范围 [0, 3]"
    );
    assert!(
        validate_detail(-0.1, 0.5)
            .unwrap_err()
            .contains("锐化强度")
    );
    assert_eq!(
        validate_detail(0.0, 1.5).unwrap_err(),
        "降噪强度 1.5 超出允许范围 [0, 1]"
    );
    assert!(
        validate_detail(0.0, -0.01)
            .unwrap_err()
            .contains("降噪强度")
    );

    assert!(Detail::new(0.0, 0.0).is_ok());
    assert!(Detail::new(3.0, 1.0).is_ok());
}

#[test]
fn denoise_blends_pixel_toward_neighbor_average() {
    let mut image = RgbaImage::from_pixel(3, 3, Rgba([0, 0, 0, 255]));
    image.put_pixel(1, 1, Rgba([255, 255, 255, 255]));

    let output = apply_detail(
        &image,
        &Detail {
            sharpen_amount: 0.0,
            denoise_strength: 1.0,
        },
    );
    // 中心像素邻域均值 (255 + 8*0)/9 = 28.33 → 28；其余像素邻域同样各含一次中心值。
    assert_eq!(output.get_pixel(1, 1)[0], 28);
    for pixel in output.pixels() {
        assert_eq!(pixel[0], 28);
        assert_eq!(pixel[1], 28);
        assert_eq!(pixel[2], 28);
        assert_eq!(pixel[3], 255);
    }

    let expected = reference_denoise(&image, 1.0);
    assert_eq!(output.as_raw(), expected.as_raw());

    // 部分强度与参考公式逐字节一致。
    let partial = apply_detail(
        &image,
        &Detail {
            sharpen_amount: 0.0,
            denoise_strength: 0.4,
        },
    );
    assert_eq!(partial.as_raw(), reference_denoise(&image, 0.4).as_raw());
}

#[test]
fn denoise_zero_is_identity() {
    let image = patterned_image();
    let output = apply_detail(
        &image,
        &Detail {
            sharpen_amount: 0.0,
            denoise_strength: 0.0,
        },
    );
    assert_eq!(output.as_raw(), image.as_raw());
}

#[test]
fn sharpen_boosts_edge_contrast() {
    // 左暗右亮，中间有竖直边界。
    let mut image = RgbaImage::new(4, 3);
    for y in 0..3 {
        for x in 0..4 {
            let value = if x < 2 { 60u8 } else { 200u8 };
            image.put_pixel(x, y, Rgba([value, value, value, 255]));
        }
    }

    let detail = Detail {
        sharpen_amount: 1.0,
        denoise_strength: 0.0,
    };
    let output = apply_detail(&image, &detail);

    let dark_edge = output.get_pixel(1, 1)[0];
    let bright_edge = output.get_pixel(2, 1)[0];
    assert!(dark_edge < 60, "dark edge should darken: {dark_edge}");
    assert!(bright_edge > 200, "bright edge should brighten: {bright_edge}");

    let expected = reference_sharpen(&image, 1.0);
    assert_eq!(output.as_raw(), expected.as_raw());
}

#[test]
fn sharpen_zero_is_identity() {
    let image = patterned_image();
    let output = apply_detail(
        &image,
        &Detail {
            sharpen_amount: 0.0,
            denoise_strength: 0.0,
        },
    );
    assert_eq!(output.as_raw(), image.as_raw());
}

#[test]
fn detail_preserves_size_and_alpha() {
    let image = patterned_image();
    let output = apply_detail(
        &image,
        &Detail {
            sharpen_amount: 1.0,
            denoise_strength: 0.5,
        },
    );
    assert_eq!(output.dimensions(), image.dimensions());
    for (source, target) in image.pixels().zip(output.pixels()) {
        assert_eq!(source[3], target[3]);
    }
    assert_ne!(output.as_raw(), image.as_raw(), "RGB should change");
}

#[test]
fn detail_applies_denoise_before_sharpen() {
    let image = RgbaImage::from_fn(4, 4, |x, y| {
        let value = ((x * 67 + y * 113 + x * y * 29) % 256) as u8;
        Rgba([value, value / 2, 255 - value, 255])
    });
    let detail = Detail {
        sharpen_amount: 1.0,
        denoise_strength: 1.0,
    };
    let output = apply_detail(&image, &detail);

    // 先仅降噪，再对降噪图按锐化公式（使用降噪图的邻域均值）计算期望。
    let denoised = apply_detail(
        &image,
        &Detail {
            sharpen_amount: 0.0,
            denoise_strength: 1.0,
        },
    );
    let expected = reference_sharpen(&denoised, 1.0);
    assert_eq!(output.as_raw(), expected.as_raw());

    // 若先锐化后降噪结果不同，可证明实现顺序为降噪后锐化。
    let reversed = reference_denoise(&reference_sharpen(&image, 1.0), 1.0);
    assert_ne!(output.as_raw(), reversed.as_raw());
}
