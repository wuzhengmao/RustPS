use image::{Rgba, RgbaImage};
use rustps::engine::{
    BackgroundBlur, apply_background_blur, blur_radius, validate_background_blur,
};

fn checkerboard(width: u32, height: u32) -> RgbaImage {
    let mut image = RgbaImage::new(width, height);
    for y in 0..height {
        for x in 0..width {
            let value = if (x + y) % 2 == 0 { 255 } else { 0 };
            image.put_pixel(x, y, Rgba([value, value, value, 255]));
        }
    }
    image
}

fn luma_value(pixel: [u8; 4]) -> u32 {
    (299 * u32::from(pixel[0]) + 587 * u32::from(pixel[1]) + 114 * u32::from(pixel[2])) / 1000
}

/// 相邻像素亮度差总和：衡量画面的高频细节多少。
fn variation(image: &RgbaImage) -> u64 {
    let (width, height) = image.dimensions();
    let mut total = 0_u64;
    for y in 0..height {
        for x in 0..width.saturating_sub(1) {
            let left = luma_value(image.get_pixel(x, y).0);
            let right = luma_value(image.get_pixel(x + 1, y).0);
            total += u64::from(left.abs_diff(right));
        }
    }
    total
}

#[test]
fn background_blur_default_is_identity() {
    let blur = BackgroundBlur::default();
    assert!(blur.is_identity());
    assert_eq!(blur, BackgroundBlur { strength: 0.0 });
    assert!(validate_background_blur(&blur).is_ok());

    let image = checkerboard(32, 32);
    let mask = vec![0.0_f32; 32 * 32];
    let output = apply_background_blur(&image, &blur, &mask);
    assert_eq!(output.dimensions(), image.dimensions());
    assert_eq!(output.as_raw(), image.as_raw());
}

#[test]
fn background_blur_validate_rejects_non_finite() {
    for blur in [
        BackgroundBlur { strength: f32::NAN },
        BackgroundBlur {
            strength: f32::INFINITY,
        },
        BackgroundBlur {
            strength: f32::NEG_INFINITY,
        },
    ] {
        assert_eq!(
            validate_background_blur(&blur),
            Err("背景虚化参数必须是有限数值".to_string())
        );
    }
}

#[test]
fn background_blur_validate_rejects_out_of_range() {
    assert_eq!(
        validate_background_blur(&BackgroundBlur { strength: 1.1 }).expect_err("越界应被拒绝"),
        "虚化强度 1.1 超出允许范围 [0, 1]"
    );
    assert_eq!(
        validate_background_blur(&BackgroundBlur { strength: -0.1 }).expect_err("越界应被拒绝"),
        "虚化强度 -0.1 超出允许范围 [0, 1]"
    );
}

#[test]
fn background_blur_radius_scales_with_strength_and_size() {
    assert_eq!(blur_radius(100, 100, 1.0), 2);
    assert_eq!(blur_radius(1000, 1000, 1.0), 20);
    assert_eq!(blur_radius(1000, 1000, 0.5), 10);
    assert_eq!(blur_radius(4000, 4000, 1.0), 24, "半径应封顶到最大值 24");
    assert_eq!(blur_radius(16, 16, 1.0), 0, "小图取整后半径为零");
    assert_eq!(blur_radius(100, 100, 0.0), 0);
    assert_eq!(blur_radius(100, 100, f32::NAN), 0);
    assert_eq!(blur_radius(0, 100, 1.0), 0);
}

#[test]
fn background_blur_smooths_background_pixels() {
    let image = checkerboard(100, 100);
    let mask = vec![0.0_f32; 100 * 100];
    let blur = BackgroundBlur { strength: 1.0 };
    let output = apply_background_blur(&image, &blur, &mask);

    assert_eq!(output.dimensions(), image.dimensions());
    // 角点由 255 被平滑为中间值。
    let corner = output.get_pixel(0, 0).0[0];
    assert!(
        (60..=200).contains(&corner),
        "背景角点应被平滑成中间亮度：{corner}"
    );
    let before = variation(&image);
    let after = variation(&output);
    assert!(
        before > 0 && after < before / 2,
        "背景虚化应显著降低高频细节：{before} -> {after}"
    );
}

#[test]
fn background_blur_preserves_person_pixels() {
    let image = checkerboard(64, 64);
    let mask = vec![1.0_f32; 64 * 64];
    let blur = BackgroundBlur { strength: 1.0 };
    let output = apply_background_blur(&image, &blur, &mask);
    assert_eq!(
        output.as_raw(),
        image.as_raw(),
        "人像蒙版为 1 的区域必须逐字节保持不变"
    );
}

#[test]
fn background_blur_preserves_dimensions_and_alpha() {
    let mut image = RgbaImage::new(64, 64);
    for y in 0..64 {
        for x in 0..64 {
            let alpha = (100 + (x + y) % 128) as u8;
            image.put_pixel(x, y, Rgba([200, 100, 50, alpha]));
        }
    }
    let mask = vec![0.0_f32; 64 * 64];
    let output = apply_background_blur(&image, &BackgroundBlur { strength: 1.0 }, &mask);
    assert_eq!(output.dimensions(), image.dimensions());
    for (x, y) in [(0, 0), (10, 20), (63, 63), (32, 32)] {
        assert_eq!(
            output.get_pixel(x, y).0[3],
            image.get_pixel(x, y).0[3],
            "alpha 通道应保持不变 ({x}, {y})"
        );
    }
}

#[test]
fn background_blur_bad_mask_returns_clone() {
    let image = checkerboard(32, 32);
    let blur = BackgroundBlur { strength: 1.0 };
    let empty = apply_background_blur(&image, &blur, &[]);
    assert_eq!(empty.as_raw(), image.as_raw());
    let short = apply_background_blur(&image, &blur, &[0.0_f32; 4]);
    assert_eq!(short.as_raw(), image.as_raw());

    let zero = BackgroundBlur { strength: 0.0 };
    let mask = vec![0.0_f32; 32 * 32];
    let identity = apply_background_blur(&image, &zero, &mask);
    assert_eq!(identity.as_raw(), image.as_raw());
}
