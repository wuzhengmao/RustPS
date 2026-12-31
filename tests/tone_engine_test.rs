use image::{Rgba, RgbaImage};
use rustps::engine::{ToneMapping, apply_tone_mapping, validate_tone};

fn pixel_image(pixels: &[[u8; 4]]) -> RgbaImage {
    let mut image = RgbaImage::new(pixels.len() as u32, 1);
    for (x, pixel) in pixels.iter().enumerate() {
        image.put_pixel(x as u32, 0, Rgba(*pixel));
    }
    image
}

#[test]
fn tone_default_is_identity() {
    let tone = ToneMapping::default();
    assert_eq!(tone.shadows, 0.0);
    assert_eq!(tone.highlights, 0.0);
    assert!(tone.is_identity());
    assert!(validate_tone(0.0, 0.0).is_ok());
}

#[test]
fn tone_validate_rejects_non_finite() {
    let shadows_error = validate_tone(f32::NAN, 0.0).expect_err("NaN 阴影应被拒绝");
    assert_eq!(shadows_error, "影调参数必须是有限数值");
    let highlights_error =
        validate_tone(0.0, f32::INFINITY).expect_err("无限高光应被拒绝");
    assert_eq!(highlights_error, "影调参数必须是有限数值");
}

#[test]
fn tone_validate_rejects_out_of_range() {
    for shadows in [-1.5_f32, 1.5] {
        let error = validate_tone(shadows, 0.0).expect_err("越界阴影应被拒绝");
        assert!(
            error.contains("阴影") && error.contains("超出允许范围 [-1, 1]"),
            "unexpected error: {error}"
        );
        assert_eq!(error, format!("阴影 {shadows} 超出允许范围 [-1, 1]"));
    }
    for highlights in [-1.5_f32, 1.5] {
        let error = validate_tone(0.0, highlights).expect_err("越界高光应被拒绝");
        assert!(
            error.contains("高光") && error.contains("超出允许范围 [-1, 1]"),
            "unexpected error: {error}"
        );
        assert_eq!(error, format!("高光 {highlights} 超出允许范围 [-1, 1]"));
    }
}

#[test]
fn tone_identity_returns_identical_image() {
    let mut image = RgbaImage::from_fn(4, 3, |x, y| {
        Rgba([
            (x * 37) as u8,
            (y * 61) as u8,
            ((x + y) * 53) as u8,
            (128 + x * 10) as u8,
        ])
    });
    image.put_pixel(0, 0, Rgba([0, 0, 0, 255]));
    image.put_pixel(3, 2, Rgba([255, 255, 255, 200]));
    let output = apply_tone_mapping(&image, &ToneMapping::default());
    assert_eq!(output.as_raw(), image.as_raw());
}

#[test]
fn tone_shadows_lifts_dark_pixels() {
    let image = pixel_image(&[
        [30, 30, 30, 255],
        [255, 255, 255, 255],
        [0, 0, 0, 255],
    ]);
    let output = apply_tone_mapping(&image, &ToneMapping { shadows: 1.0, highlights: 0.0 });
    let dark = output.get_pixel(0, 0);
    assert!(dark[0] > 30, "暗像素应被提亮，得到 {dark:?}");
    assert_eq!(*output.get_pixel(1, 0), Rgba([255, 255, 255, 255]));
    let black = output.get_pixel(2, 0);
    assert!(black[0] > 0, "纯黑应被提亮，得到 {black:?}");
    assert_eq!(black[0], black[1]);
    assert_eq!(black[1], black[2]);
}

#[test]
fn tone_highlights_recovers_bright_pixels() {
    let image = pixel_image(&[[230, 230, 230, 255], [0, 0, 0, 255]]);
    let output =
        apply_tone_mapping(&image, &ToneMapping { shadows: 0.0, highlights: -1.0 });
    let bright = output.get_pixel(0, 0);
    assert!(bright[0] < 230, "亮像素应被压暗，得到 {bright:?}");
    assert_eq!(*output.get_pixel(1, 0), Rgba([0, 0, 0, 255]));
}

#[test]
fn tone_preserves_alpha_and_dimensions() {
    let image = pixel_image(&[[30, 60, 90, 128], [200, 120, 40, 255], [10, 10, 10, 0]]);
    let tone = ToneMapping::new(0.5, -0.5).expect("合法影调参数");
    let output = apply_tone_mapping(&image, &tone);
    assert_eq!(output.dimensions(), image.dimensions());
    for (source, target) in image.pixels().zip(output.pixels()) {
        assert_eq!(target[3], source[3], "alpha 应保持不变");
    }
    assert_eq!(output.get_pixel(0, 0)[3], 128);
}

#[test]
fn tone_negative_shadows_darkens_dark_pixels() {
    let image = pixel_image(&[[60, 60, 60, 255]]);
    let output =
        apply_tone_mapping(&image, &ToneMapping { shadows: -1.0, highlights: 0.0 });
    let dark = output.get_pixel(0, 0);
    assert!(dark[0] < 60, "负阴影应压暗暗像素，得到 {dark:?}");
}
