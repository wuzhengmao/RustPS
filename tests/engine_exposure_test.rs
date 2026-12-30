use std::path::PathBuf;

use image::{Rgba, RgbaImage};
use rustps::engine::{EditParams, EditSession, Exposure, ImageDocument, ImageOperation};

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

fn single_pixel(pixel: [u8; 4]) -> ImageDocument {
    ImageDocument::new(rgba_image(1, 1, &[pixel]), "pixel.png")
}

fn apply_ev(document: &ImageDocument, ev: f32) -> ImageDocument {
    let mut output = document.clone();
    Exposure::new(ev).apply(&mut output).unwrap();
    output
}

fn pixel_at(document: &ImageDocument, x: u32, y: u32) -> [u8; 4] {
    let pixel = document.pixels.get_pixel(x, y);
    [pixel[0], pixel[1], pixel[2], pixel[3]]
}

#[test]
fn exposure_zero_keeps_pixels_identical() {
    let pixels = [
        [1, 2, 3, 4],
        [10, 20, 30, 40],
        [255, 128, 0, 7],
        [128, 128, 128, 255],
        [0, 0, 0, 0],
        [77, 88, 99, 200],
    ];
    let original = ImageDocument::new(rgba_image(3, 2, &pixels), "test.png");

    let mut document = original.clone();
    Exposure::new(0.0).apply(&mut document).unwrap();

    assert_eq!(document.pixels, original.pixels);
    assert_eq!(document.dimensions(), (3, 2));
    assert_eq!(document.name, "test.png");
    assert_eq!(document.path, None);
}

#[test]
fn exposure_brightens_and_darkens_mid_gray() {
    let original = single_pixel([128, 128, 128, 255]);

    let bright = apply_ev(&original, 1.0);
    let [r, g, b, a] = pixel_at(&bright, 0, 0);
    assert!(
        (173..=179).contains(&r) && r == g && g == b,
        "+1.0 EV mid gray = {:?}",
        [r, g, b]
    );
    assert_eq!(a, 255);

    let dark = apply_ev(&original, -1.0);
    let [r, g, b, a] = pixel_at(&dark, 0, 0);
    assert!(
        (89..=95).contains(&r) && r == g && g == b,
        "-1.0 EV mid gray = {:?}",
        [r, g, b]
    );
    assert_eq!(a, 255);

    let brighter = pixel_at(&apply_ev(&original, 0.5), 0, 0);
    assert!(
        brighter[0] > 128 && brighter[1] > 128 && brighter[2] > 128,
        "+0.5 EV mid gray = {:?}",
        &brighter[..3]
    );

    let darker = pixel_at(&apply_ev(&original, -0.5), 0, 0);
    assert!(
        darker[0] < 128 && darker[1] < 128 && darker[2] < 128,
        "-0.5 EV mid gray = {:?}",
        &darker[..3]
    );
}

#[test]
fn exposure_preserves_alpha() {
    let original = ImageDocument::new(
        rgba_image(2, 1, &[[100, 150, 200, 42], [10, 20, 30, 0]]),
        "alpha.png",
    );

    for ev in [-2.0_f32, 2.0] {
        let output = apply_ev(&original, ev);
        assert_eq!(output.dimensions(), (2, 1));
        assert_eq!(pixel_at(&output, 0, 0)[3], 42, "ev = {ev}");
        assert_eq!(pixel_at(&output, 1, 0)[3], 0, "ev = {ev}");
    }
}

#[test]
fn exposure_clamps_at_white_and_black() {
    let white = single_pixel([255, 255, 255, 255]);
    let bright = apply_ev(&white, 5.0);
    assert_eq!(pixel_at(&bright, 0, 0), [255, 255, 255, 255]);

    let black = single_pixel([0, 0, 0, 255]);
    let dark = apply_ev(&black, -5.0);
    assert_eq!(pixel_at(&dark, 0, 0), [0, 0, 0, 255]);
}

#[test]
fn exposure_rejects_out_of_range_values() {
    let original = ImageDocument::new(
        rgba_image(
            2,
            2,
            &[
                [10, 20, 30, 40],
                [50, 60, 70, 80],
                [90, 100, 110, 120],
                [130, 140, 150, 160],
            ],
        ),
        "range.png",
    );

    for ev in [5.01_f32, -5.01, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut document = original.clone();
        assert!(
            Exposure::new(ev).apply(&mut document).is_err(),
            "ev = {ev} should be rejected"
        );
        assert_eq!(document.pixels, original.pixels, "ev = {ev}");
        assert_eq!(document.dimensions(), original.dimensions());
        assert_eq!(document.name, original.name);
        assert_eq!(document.path, original.path);
    }

    for ev in [-5.0_f32, 5.0] {
        let mut document = original.clone();
        assert!(Exposure::new(ev).apply(&mut document).is_ok(), "ev = {ev}");
    }
}

#[test]
fn edit_session_applies_latest_exposure_without_accumulating() {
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
    assert_eq!(session.params(), EditParams::default());
    assert_eq!(session.params().exposure_ev, 0.0);

    let mut expected_one = original.clone();
    Exposure::new(1.0).apply(&mut expected_one).unwrap();
    session.set_exposure(1.0).unwrap();
    let rendered = session.render();
    assert_eq!(rendered.pixels, expected_one.pixels);
    assert_eq!(rendered.name, original.name);
    assert_eq!(rendered.path, original.path);

    session.set_exposure(0.0).unwrap();
    let rendered = session.render();
    assert_eq!(rendered.pixels, original.pixels);
    assert_eq!(rendered.name, original.name);
    assert_eq!(rendered.path, original.path);

    let mut expected_two = original.clone();
    Exposure::new(2.0).apply(&mut expected_two).unwrap();
    session.set_exposure(1.0).unwrap();
    session.set_exposure(2.0).unwrap();
    let rendered = session.render();
    assert_eq!(rendered.pixels, expected_two.pixels);
    assert_eq!(rendered.name, original.name);
    assert_eq!(rendered.path, original.path);

    assert!(session.set_exposure(6.0).is_err());
    assert_eq!(session.params().exposure_ev, 2.0);
    let rendered_after_error = session.render();
    assert_eq!(rendered_after_error.pixels, expected_two.pixels);

    assert_eq!(session.original().pixels, original.pixels);
    assert_eq!(session.original().name, original.name);
}
