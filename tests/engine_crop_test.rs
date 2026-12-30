use std::path::PathBuf;

use image::{Rgba, RgbaImage, imageops};
use rustps::engine::{Crop, EditSession, Exposure, ImageDocument, ImageOperation, Rotation};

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

fn pixel_at(document: &ImageDocument, x: u32, y: u32) -> [u8; 4] {
    let pixel = document.pixels.get_pixel(x, y);
    [pixel[0], pixel[1], pixel[2], pixel[3]]
}

fn pattern_document(width: u32, height: u32, name: &str) -> ImageDocument {
    let mut pixels = Vec::new();
    for y in 0..height {
        for x in 0..width {
            pixels.push([
                (x * 50 + 3) as u8,
                (y * 80 + 5) as u8,
                ((x + y) * 7 + 11) as u8,
                255,
            ]);
        }
    }
    let mut document = ImageDocument::new(rgba_image(width, height, &pixels), name);
    document.path = Some(PathBuf::from(format!("/tmp/{name}")));
    document
}

#[test]
fn crop_extracts_exact_region() {
    let mut pixels = Vec::new();
    for y in 0..2 {
        for x in 0..3 {
            pixels.push([(x * 50) as u8, (y * 80) as u8, 7, 255]);
        }
    }
    let mut original = ImageDocument::new(rgba_image(3, 2, &pixels), "crop.png");
    original.path = Some(PathBuf::from("/tmp/crop.png"));

    let mut cropped = original.clone();
    Crop::new(1, 0, 2, 2).apply(&mut cropped).unwrap();

    assert_eq!(cropped.dimensions(), (2, 2));
    for y in 0..2 {
        for x in 0..2 {
            assert_eq!(pixel_at(&cropped, x, y), pixel_at(&original, x + 1, y));
        }
    }
    assert_eq!(pixel_at(&cropped, 1, 1), pixel_at(&original, 2, 1));
    assert_eq!(cropped.name, original.name);
    assert_eq!(cropped.path, original.path);
}

#[test]
fn crop_rejects_out_of_bounds() {
    let original = pattern_document(4, 3, "bounds.png");
    let invalid = [
        Crop::new(0, 0, 0, 1),
        Crop::new(0, 0, 1, 0),
        Crop::new(3, 0, 2, 1),
        Crop::new(0, 2, 1, 2),
        Crop::new(0, 0, 5, 3),
        Crop::new(u32::MAX, 0, 2, 2),
    ];
    for crop in invalid {
        let mut document = original.clone();
        assert!(
            crop.apply(&mut document).is_err(),
            "crop {crop:?} should be rejected"
        );
        assert_eq!(document.pixels, original.pixels, "crop {crop:?}");
        assert_eq!(document.dimensions(), original.dimensions());
        assert_eq!(document.name, original.name);
        assert_eq!(document.path, original.path);
    }

    let mut full = original.clone();
    Crop::new(0, 0, 4, 3).apply(&mut full).unwrap();
    assert_eq!(full.pixels, original.pixels);
    assert_eq!(full.dimensions(), (4, 3));

    let mut single = original.clone();
    Crop::new(3, 2, 1, 1).apply(&mut single).unwrap();
    assert_eq!(single.dimensions(), (1, 1));
    assert_eq!(pixel_at(&single, 0, 0), pixel_at(&original, 3, 2));
}

#[test]
fn rotation_multiple_of_90_matches_imageops() {
    let original = pattern_document(3, 2, "rotate.png");
    for degrees in [0.0_f32, 90.0, 180.0, 270.0, 360.0, -90.0, 450.0] {
        let normalized = degrees.rem_euclid(360.0);
        let expected = if normalized == 0.0 {
            original.pixels.clone()
        } else if (normalized - 90.0).abs() < 1e-6 {
            imageops::rotate90(&original.pixels)
        } else if (normalized - 180.0).abs() < 1e-6 {
            imageops::rotate180(&original.pixels)
        } else {
            imageops::rotate270(&original.pixels)
        };

        let mut document = original.clone();
        Rotation::new(degrees).apply(&mut document).unwrap();
        assert_eq!(
            document.dimensions(),
            (expected.width(), expected.height()),
            "degrees = {degrees}"
        );
        assert_eq!(document.pixels, expected, "degrees = {degrees}");
        assert_eq!(document.name, original.name);
        assert_eq!(document.path, original.path);
    }

    let mut rotated = original.clone();
    Rotation::new(90.0).apply(&mut rotated).unwrap();
    assert_eq!(rotated.dimensions(), (2, 3));
}

#[test]
fn rotation_rejects_non_finite() {
    let original = pattern_document(3, 2, "nonfinite.png");
    for degrees in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut document = original.clone();
        assert!(Rotation::new(degrees).apply(&mut document).is_err());
        assert_eq!(document.pixels, original.pixels);
        assert_eq!(document.dimensions(), original.dimensions());
        assert_eq!(document.name, original.name);
        assert_eq!(document.path, original.path);
    }
}

#[test]
fn rotation_arbitrary_angle_expands_with_transparent_padding() {
    let pixels = [[255, 0, 0, 255], [255, 0, 0, 255]];
    let original = ImageDocument::new(rgba_image(2, 1, &pixels), "red.png");

    let mut document = original.clone();
    Rotation::new(45.0).apply(&mut document).unwrap();

    assert_eq!(document.dimensions(), (3, 3));
    for (x, y) in [(0, 0), (2, 0), (0, 2), (2, 2)] {
        assert_eq!(
            pixel_at(&document, x, y)[3],
            0,
            "corner ({x}, {y}) should be transparent"
        );
    }
    let center = pixel_at(&document, 1, 1);
    assert_eq!(center[3], 255);
    assert!(center[0] > 200, "center red = {}", center[0]);
}

#[test]
fn session_render_applies_rotation_crop_exposure_in_order() {
    let original = pattern_document(4, 2, "order.png");
    let mut expected = original.clone();
    Rotation::new(90.0).apply(&mut expected).unwrap();
    Crop::new(1, 0, 1, 2).apply(&mut expected).unwrap();
    Exposure::new(1.0).apply(&mut expected).unwrap();

    let mut session = EditSession::new(original.clone());
    session.set_rotation(90.0).unwrap();
    session.set_crop(Some(Crop::new(1, 0, 1, 2))).unwrap();
    session.set_exposure(1.0).unwrap();

    let rendered = session.render();
    assert_eq!(rendered.dimensions(), (1, 2));
    assert_eq!(rendered.pixels, expected.pixels);
    assert_eq!(rendered.name, original.name);
    assert_eq!(rendered.path, original.path);
}

#[test]
fn session_rotation_change_clears_crop() {
    let original = pattern_document(4, 2, "link.png");
    let mut session = EditSession::new(original);

    session.set_rotation(90.0).unwrap();
    session.set_crop(Some(Crop::new(0, 0, 1, 2))).unwrap();
    assert_eq!(session.params().crop, Some(Crop::new(0, 0, 1, 2)));

    session.set_rotation(450.0).unwrap();
    assert_eq!(session.params().rotation_degrees, 90.0);
    assert_eq!(session.params().crop, Some(Crop::new(0, 0, 1, 2)));

    session.set_rotation(180.0).unwrap();
    assert_eq!(session.params().rotation_degrees, 180.0);
    assert_eq!(session.params().crop, None);

    session.set_crop(Some(Crop::new(0, 0, 1, 2))).unwrap();
    assert!(session.params().crop.is_some());
    session.set_rotation(0.0).unwrap();
    assert_eq!(session.params().rotation_degrees, 0.0);
    assert_eq!(session.params().crop, None);
}

#[test]
fn session_set_crop_validates_against_rotated_dimensions() {
    let original = pattern_document(4, 2, "validate.png");
    let mut session = EditSession::new(original);

    session.set_crop(Some(Crop::new(0, 0, 4, 2))).unwrap();
    assert_eq!(session.params().crop, Some(Crop::new(0, 0, 4, 2)));

    session.set_rotation(90.0).unwrap();
    assert_eq!(session.params().crop, None);
    session.set_crop(Some(Crop::new(0, 0, 2, 4))).unwrap();
    assert_eq!(session.params().crop, Some(Crop::new(0, 0, 2, 4)));

    assert!(session.set_crop(Some(Crop::new(0, 0, 3, 1))).is_err());
    assert_eq!(session.params().crop, Some(Crop::new(0, 0, 2, 4)));
    assert!(session.set_crop(Some(Crop::new(1, 100, 1, 1))).is_err());
    assert_eq!(session.params().crop, Some(Crop::new(0, 0, 2, 4)));

    session.set_crop(None).unwrap();
    assert_eq!(session.params().crop, None);

    let params_before = session.params();
    assert!(session.set_rotation(f32::NAN).is_err());
    assert_eq!(session.params(), params_before);
}
