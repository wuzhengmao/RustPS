use image::{Rgba, RgbaImage};
use rustps::engine::ImageDocument;
use rustps::engine::levels::{Levels, apply_levels, validate_levels};

fn gray_row(values: &[u8]) -> RgbaImage {
    let mut image = RgbaImage::new(values.len() as u32, 1);
    for (x, value) in values.iter().enumerate() {
        image.put_pixel(x as u32, 0, Rgba([*value, *value, *value, 255]));
    }
    image
}

#[test]
fn levels_default_is_identity_and_preserves_pixels() {
    let default = Levels::default();
    assert_eq!(default.black_point, 0.0);
    assert_eq!(default.white_point, 255.0);
    assert_eq!(default.gamma, 1.0);
    assert!(default.is_identity());

    let image = RgbaImage::from_fn(3, 2, |x, y| {
        Rgba([
            (x * 70) as u8,
            (y * 90 + 20) as u8,
            (x * 30 + y * 40) as u8,
            (50 + x * 60 + y * 25) as u8,
        ])
    });
    let output = apply_levels(&image, &default);
    assert_eq!(output.dimensions(), image.dimensions());
    assert_eq!(output.as_raw(), image.as_raw());
}

#[test]
fn levels_black_point_clips_dark_pixels() {
    let values = [0u8, 64, 100, 128, 192, 255];
    let image = gray_row(&values);
    let levels = Levels {
        black_point: 100.0,
        white_point: 255.0,
        gamma: 1.0,
    };
    let output = apply_levels(&image, &levels);
    for (index, value) in values.iter().enumerate() {
        let expected = if *value <= 100 {
            0u8
        } else {
            (((f32::from(*value) - 100.0) / 155.0 * 255.0).round()) as u8
        };
        let pixel = output.get_pixel(index as u32, 0);
        assert_eq!(pixel[0], expected, "value {value}");
        assert_eq!(pixel[1], expected, "value {value}");
        assert_eq!(pixel[2], expected, "value {value}");
        assert_eq!(pixel[3], 255);
    }
}

#[test]
fn levels_white_point_clips_bright_pixels() {
    let values = [0u8, 100, 128, 200, 255];
    let expected = [0u8, 128, 163, 255, 255];
    let image = gray_row(&values);
    let levels = Levels {
        black_point: 0.0,
        white_point: 200.0,
        gamma: 1.0,
    };
    let output = apply_levels(&image, &levels);
    for (index, (value, expected)) in values.iter().zip(expected).enumerate() {
        let pixel = output.get_pixel(index as u32, 0);
        assert_eq!(pixel[0], expected, "value {value}");
        assert_eq!(pixel[1], expected, "value {value}");
        assert_eq!(pixel[2], expected, "value {value}");
        assert_eq!(pixel[3], 255);
    }
}

#[test]
fn levels_gamma_brightens_or_darkens_midtones() {
    let image = gray_row(&[128]);

    let bright = apply_levels(
        &image,
        &Levels {
            black_point: 0.0,
            white_point: 255.0,
            gamma: 2.0,
        },
    );
    let bright_value = bright.get_pixel(0, 0)[0];
    assert!(
        (i32::from(bright_value) - 181).abs() <= 1,
        "gamma 2.0 expected ~181, got {bright_value}"
    );

    let dark = apply_levels(
        &image,
        &Levels {
            black_point: 0.0,
            white_point: 255.0,
            gamma: 0.5,
        },
    );
    let dark_value = dark.get_pixel(0, 0)[0];
    assert!(
        (i32::from(dark_value) - 64).abs() <= 1,
        "gamma 0.5 expected ~64, got {dark_value}"
    );
}

#[test]
fn levels_validation_rejects_out_of_range() {
    assert_eq!(
        validate_levels(f32::NAN, 255.0, 1.0).unwrap_err(),
        "色阶参数必须是有限数值"
    );
    assert_eq!(
        validate_levels(0.0, f32::INFINITY, 1.0).unwrap_err(),
        "色阶参数必须是有限数值"
    );
    assert_eq!(
        validate_levels(0.0, 255.0, f32::NEG_INFINITY).unwrap_err(),
        "色阶参数必须是有限数值"
    );

    assert_eq!(
        validate_levels(255.0, 255.0, 1.0).unwrap_err(),
        "黑场 255 超出允许范围 [0, 254]"
    );
    assert!(
        validate_levels(-1.0, 255.0, 1.0)
            .unwrap_err()
            .contains("黑场")
    );
    assert_eq!(
        validate_levels(0.0, 0.0, 1.0).unwrap_err(),
        "白场 0 超出允许范围 [1, 255]"
    );
    assert!(
        validate_levels(0.0, 256.0, 1.0)
            .unwrap_err()
            .contains("白场")
    );
    assert_eq!(
        validate_levels(0.0, 255.0, 0.05).unwrap_err(),
        "伽马 0.05 超出允许范围 [0.1, 10]"
    );
    assert!(
        validate_levels(0.0, 255.0, 11.0)
            .unwrap_err()
            .contains("伽马")
    );
    assert_eq!(
        validate_levels(200.0, 100.0, 1.0).unwrap_err(),
        "白场必须大于黑场"
    );
    assert_eq!(
        validate_levels(254.0, 254.5, 1.0).unwrap_err(),
        "白场必须大于黑场"
    );

    assert!(Levels::new(0.0, 255.0, 1.0).is_ok());
    assert!(Levels::new(254.0, 255.0, 10.0).is_ok());
}

#[test]
fn levels_preserves_size_and_alpha() {
    let pixels = [
        [10u8, 20, 30, 0],
        [40, 120, 200, 64],
        [60, 60, 60, 128],
        [100, 150, 250, 200],
        [255, 255, 255, 255],
        [0, 0, 0, 17],
    ];
    let mut image = RgbaImage::new(3, 2);
    for (index, pixel) in pixels.iter().enumerate() {
        image.put_pixel(index as u32 % 3, index as u32 / 3, Rgba(*pixel));
    }

    let output = apply_levels(
        &image,
        &Levels {
            black_point: 50.0,
            white_point: 255.0,
            gamma: 1.0,
        },
    );
    assert_eq!(output.dimensions(), (3, 2));
    for (index, pixel) in output.pixels().enumerate() {
        assert_eq!(pixel[3], pixels[index][3], "alpha at {index}");
    }
    assert_ne!(output.as_raw(), image.as_raw(), "RGB should change");
}

#[test]
fn auto_levels_stretches_histogram() {
    let values = [40u8, 64, 90, 120, 150, 170, 200, 210];
    let document = ImageDocument::new(gray_row(&values), "gradient.png");
    let levels = Levels::auto_from(&document).expect("auto levels should succeed");
    assert_eq!(levels.black_point, 40.0);
    assert_eq!(levels.white_point, 210.0);
    assert_eq!(levels.gamma, 1.0);

    let output = apply_levels(&document.pixels, &levels);
    let channels: Vec<u8> = output
        .pixels()
        .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]])
        .collect();
    assert_eq!(channels.iter().min().copied(), Some(0));
    assert_eq!(channels.iter().max().copied(), Some(255));
}

#[test]
fn apply_levels_matches_expected_formula() {
    let values = [32u8, 64, 128, 200, 220, 255];
    let expected = [0u8, 78, 163, 237, 255, 255];
    let image = gray_row(&values);
    let levels = Levels {
        black_point: 32.0,
        white_point: 220.0,
        gamma: 1.5,
    };
    let output = apply_levels(&image, &levels);
    for (index, (value, expected)) in values.iter().zip(expected).enumerate() {
        let pixel = output.get_pixel(index as u32, 0);
        for channel in &pixel.0[..3] {
            assert!(
                (i32::from(*channel) - i32::from(expected)).abs() <= 1,
                "value {value}: expected {expected}, got {channel}"
            );
        }
        assert_eq!(pixel[3], 255);
    }
}
