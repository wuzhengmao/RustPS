use std::path::PathBuf;

use image::{Rgba, RgbaImage};
use rustps::engine::white_balance::gains;
use rustps::engine::{
    Crop, EditParams, EditSession, Exposure, ImageDocument, ImageOperation, Rotation, WhiteBalance,
};

fn rgba_image(width: u32, height: u32, pixels: &[[u8; 4]]) -> RgbaImage {
    assert_eq!(pixels.len(), (width * height) as usize);
    let mut image = RgbaImage::new(width, height);
    for (index, pixel) in pixels.iter().enumerate() {
        let x = index as u32 % width;
        let y = index as u32 / width;
        image.put_pixel(x, y, Rgba(*pixel));
    }
    image
}

fn solid_document(width: u32, height: u32, pixel: [u8; 4], name: &str) -> ImageDocument {
    let pixels = vec![pixel; (width * height) as usize];
    let mut document = ImageDocument::new(rgba_image(width, height, &pixels), name);
    document.path = Some(PathBuf::from(format!("/tmp/{name}")));
    document
}

fn pixel_at(document: &ImageDocument, x: u32, y: u32) -> [u8; 4] {
    let pixel = document.pixels.get_pixel(x, y);
    [pixel[0], pixel[1], pixel[2], pixel[3]]
}

fn apply_white_balance(document: &ImageDocument, temperature_k: f32, tint: f32) -> ImageDocument {
    let mut output = document.clone();
    WhiteBalance::new(temperature_k, tint)
        .apply(&mut output)
        .unwrap();
    output
}

fn channel_means(document: &ImageDocument) -> (f32, f32, f32) {
    let mut sums = [0.0_f64; 3];
    let mut count = 0.0_f64;
    for pixel in document.pixels.as_raw().chunks_exact(4) {
        sums[0] += f64::from(pixel[0]);
        sums[1] += f64::from(pixel[1]);
        sums[2] += f64::from(pixel[2]);
        count += 1.0;
    }
    (
        (sums[0] / count) as f32,
        (sums[1] / count) as f32,
        (sums[2] / count) as f32,
    )
}

#[test]
fn white_balance_neutral_keeps_pixels_identical() {
    let pixels = [
        [100, 150, 200, 255],
        [10, 20, 30, 0],
        [255, 255, 255, 255],
        [0, 0, 0, 255],
    ];
    let original = ImageDocument::new(rgba_image(2, 2, &pixels), "neutral.png");
    let mut document = original.clone();

    WhiteBalance::new(6500.0, 0.0).apply(&mut document).unwrap();

    assert_eq!(document.pixels.as_raw(), original.pixels.as_raw());
    assert_eq!(gains(6500.0, 0.0), [1.0, 1.0, 1.0]);
}

#[test]
fn white_balance_warm_and_cool_shift_channels() {
    let original = solid_document(2, 2, [128, 128, 128, 255], "gray.png");

    let warm = apply_white_balance(&original, 8000.0, 0.0);
    let [r, g, b, _] = pixel_at(&warm, 0, 0);
    assert!(r > 128, "8000K red = {r}");
    assert_eq!(g, 128);
    assert!(b < 128, "8000K blue = {b}");

    let cool = apply_white_balance(&original, 5000.0, 0.0);
    let [r, g, b, _] = pixel_at(&cool, 0, 0);
    assert!(r < 128, "5000K red = {r}");
    assert_eq!(g, 128);
    assert!(b > 128, "5000K blue = {b}");

    let hotter = apply_white_balance(&original, 10000.0, 0.0);
    let [hot_r, _, hot_b, _] = pixel_at(&hotter, 0, 0);
    let [warm_r, _, warm_b, _] = pixel_at(&warm, 0, 0);
    assert!(hot_r > warm_r, "10000K red {hot_r} > 8000K red {warm_r}");
    assert!(hot_b < warm_b, "10000K blue {hot_b} < 8000K blue {warm_b}");
}

#[test]
fn white_balance_tint_shifts_red_and_blue_relative_to_green() {
    let original = solid_document(2, 2, [128, 128, 128, 255], "gray.png");

    let magenta = apply_white_balance(&original, 6500.0, 0.5);
    let [r, g, b, _] = pixel_at(&magenta, 0, 0);
    assert!(r > 128, "tint +0.5 red = {r}");
    assert!(b > 128, "tint +0.5 blue = {b}");
    assert_eq!(g, 128, "tint +0.5 green = {g}");

    let green = apply_white_balance(&original, 6500.0, -0.5);
    let [r, g, b, _] = pixel_at(&green, 0, 0);
    assert!(r < 128, "tint -0.5 red = {r}");
    assert!(b < 128, "tint -0.5 blue = {b}");
    assert_eq!(g, 128, "tint -0.5 green = {g}");
}

#[test]
fn white_balance_preserves_alpha() {
    let mut original = ImageDocument::new(
        rgba_image(2, 1, &[[100, 150, 200, 42], [10, 20, 30, 0]]),
        "alpha.png",
    );
    original.path = Some(PathBuf::from("/tmp/alpha.png"));

    for (temperature_k, tint) in [(8000.0_f32, 0.3_f32), (3000.0, -0.4)] {
        let output = apply_white_balance(&original, temperature_k, tint);
        assert_eq!(output.dimensions(), (2, 1));
        assert_eq!(pixel_at(&output, 0, 0)[3], 42);
        assert_eq!(pixel_at(&output, 1, 0)[3], 0);
        assert_eq!(output.name, original.name);
        assert_eq!(output.path, original.path);
    }
}

#[test]
fn white_balance_extremes_do_not_overflow() {
    let white = solid_document(2, 2, [255, 255, 255, 255], "white.png");
    let mut bright = white.clone();
    assert!(WhiteBalance::new(50000.0, 1.0).apply(&mut bright).is_ok());
    for pixel in bright.pixels.as_raw().chunks_exact(4) {
        for channel in &pixel[..3] {
            assert!(u16::from(*channel) <= 255);
        }
        assert_eq!(pixel[3], 255);
    }

    let black = solid_document(2, 2, [0, 0, 0, 255], "black.png");
    let mut dark = black.clone();
    assert!(WhiteBalance::new(2000.0, -1.0).apply(&mut dark).is_ok());
    for pixel in dark.pixels.as_raw().chunks_exact(4) {
        assert_eq!(&pixel[..3], &[0, 0, 0]);
        assert_eq!(pixel[3], 255);
    }
}

#[test]
fn white_balance_rejects_invalid_parameters() {
    let original = ImageDocument::new(
        rgba_image(
            2,
            1,
            &[[10, 20, 30, 40], [200, 150, 100, 255]],
        ),
        "invalid.png",
    );

    let invalid = [
        (1999.0_f32, 0.0_f32),
        (50001.0, 0.0),
        (f32::NAN, 0.0),
        (f32::INFINITY, 0.0),
        (f32::NEG_INFINITY, 0.0),
        (6500.0, 1.01),
        (6500.0, -1.01),
        (6500.0, f32::NAN),
    ];
    for (temperature_k, tint) in invalid {
        let mut document = original.clone();
        assert!(
            WhiteBalance::new(temperature_k, tint)
                .apply(&mut document)
                .is_err(),
            "({temperature_k}, {tint}) should be rejected"
        );
        assert_eq!(document.pixels.as_raw(), original.pixels.as_raw());
        assert_eq!(document.dimensions(), original.dimensions());
        assert_eq!(document.name, original.name);
        assert_eq!(document.path, original.path);
    }

    for (temperature_k, tint) in [(2000.0_f32, -1.0_f32), (50000.0, 1.0)] {
        let mut document = original.clone();
        assert!(
            WhiteBalance::new(temperature_k, tint)
                .apply(&mut document)
                .is_ok(),
            "({temperature_k}, {tint}) should be accepted"
        );
    }
}

#[test]
fn edit_session_applies_white_balance_and_validates() {
    let mut original = ImageDocument::new(
        rgba_image(
            2,
            2,
            &[
                [40, 80, 120, 255],
                [128, 128, 128, 255],
                [200, 100, 50, 90],
                [200, 100, 50, 90],
            ],
        ),
        "session.png",
    );
    original.path = Some(PathBuf::from("/tmp/session.png"));

    let mut session = EditSession::new(original.clone());
    session.set_white_balance(8000.0, 0.2).unwrap();
    assert_eq!(session.params().temperature_k, 8000.0);
    assert_eq!(session.params().tint, 0.2);

    let expected = apply_white_balance(&original, 8000.0, 0.2);
    let rendered = session.render();
    assert_eq!(rendered.pixels.as_raw(), expected.pixels.as_raw());
    assert_eq!(rendered.name, original.name);
    assert_eq!(rendered.path, original.path);

    session.set_white_balance(6500.0, 0.0).unwrap();
    let rendered = session.render();
    assert_eq!(rendered.pixels.as_raw(), original.pixels.as_raw());
    assert_eq!(session.params(), EditParams::default());

    for (temperature_k, tint) in [
        (1999.0_f32, 0.0_f32),
        (6500.0, 2.0),
        (f32::NAN, 0.0),
    ] {
        assert!(
            session.set_white_balance(temperature_k, tint).is_err(),
            "({temperature_k}, {tint}) should be rejected"
        );
        assert_eq!(session.params().temperature_k, 6500.0);
        assert_eq!(session.params().tint, 0.0);
    }
    assert_eq!(session.original().pixels.as_raw(), original.pixels.as_raw());
}

#[test]
fn edit_session_render_order_includes_white_balance() {
    let mut pixels = Vec::new();
    for y in 0..4 {
        for x in 0..4 {
            pixels.push([
                (x * 55 + 5) as u8,
                (y * 60 + 3) as u8,
                ((x + y) * 17 + 11) as u8,
                255,
            ]);
        }
    }
    let mut original = ImageDocument::new(rgba_image(4, 4, &pixels), "order.png");
    original.path = Some(PathBuf::from("/tmp/order.png"));

    let mut expected = original.clone();
    Rotation::new(90.0).apply(&mut expected).unwrap();
    Crop::new(1, 0, 1, 2).apply(&mut expected).unwrap();
    Exposure::new(1.0).apply(&mut expected).unwrap();
    WhiteBalance::new(8000.0, 0.2)
        .apply(&mut expected)
        .unwrap();

    let mut session = EditSession::new(original.clone());
    session.set_rotation(90.0).unwrap();
    session.set_crop(Some(Crop::new(1, 0, 1, 2))).unwrap();
    session.set_exposure(1.0).unwrap();
    session.set_white_balance(8000.0, 0.2).unwrap();

    let rendered = session.render();
    assert_eq!(rendered.dimensions(), (1, 2));
    assert_eq!(rendered.pixels.as_raw(), expected.pixels.as_raw());
    assert_eq!(rendered.name, original.name);
    assert_eq!(rendered.path, original.path);
}

#[test]
fn edit_params_defaults_include_neutral_white_balance() {
    let params = EditParams::default();
    assert_eq!(params.temperature_k, 6500.0);
    assert_eq!(params.tint, 0.0);
    assert_eq!(params.exposure_ev, 0.0);
    assert_eq!(params.rotation_degrees, 0.0);
    assert_eq!(params.crop, None);
}

#[test]
fn auto_white_balance_neutralizes_color_cast() {
    let yellow_original = solid_document(8, 8, [200, 180, 120, 255], "yellow.png");
    let mut yellow_session = EditSession::new(yellow_original.clone());
    let before = channel_means(&yellow_original);
    let before_ratio = before.0.max(before.1).max(before.2) / before.0.min(before.1).min(before.2);
    yellow_session.auto_white_balance().unwrap();
    let yellow_rendered = yellow_session.render();
    let after = channel_means(&yellow_rendered);
    let after_ratio = after.0.max(after.1).max(after.2) / after.0.min(after.1).min(after.2);
    assert!(
        after_ratio < before_ratio,
        "yellow cast ratio before {before_ratio}, after {after_ratio}, means {:?}",
        after
    );

    let gray_original = solid_document(8, 8, [128, 128, 128, 255], "gray.png");
    let mut gray_session = EditSession::new(gray_original);
    gray_session.auto_white_balance().unwrap();
    let params = gray_session.params();
    assert!(
        (params.temperature_k - 6500.0).abs() <= 100.0,
        "gray temperature = {}",
        params.temperature_k
    );
    assert!(params.tint.abs() <= 0.05, "gray tint = {}", params.tint);

    let black_original = solid_document(8, 8, [0, 0, 0, 255], "black.png");
    let mut black_session = EditSession::new(black_original);
    black_session.set_white_balance(8000.0, 0.2).unwrap();
    let before_params = black_session.params();
    assert!(black_session.auto_white_balance().is_err());
    assert_eq!(black_session.params(), before_params);
}
