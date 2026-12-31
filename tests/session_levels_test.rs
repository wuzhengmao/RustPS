use image::{Rgba, RgbaImage};
use rustps::engine::levels::{Levels, apply_levels};
use rustps::engine::{EditSession, Exposure, ImageDocument, ImageOperation, WhiteBalance};

fn solid_document(width: u32, height: u32, pixel: [u8; 4]) -> ImageDocument {
    ImageDocument::new(
        RgbaImage::from_pixel(width, height, Rgba(pixel)),
        "sample.png",
    )
}

fn gray_document(values: &[u8]) -> ImageDocument {
    let mut image = RgbaImage::new(values.len() as u32, 1);
    for (x, value) in values.iter().enumerate() {
        image.put_pixel(x as u32, 0, Rgba([*value, *value, *value, 255]));
    }
    ImageDocument::new(image, "gradient.png")
}

#[test]
fn session_levels_default_and_no_history() {
    let mut session = EditSession::new(solid_document(2, 2, [128, 128, 128, 255]));
    assert_eq!(session.params().levels, Levels::default());
    assert!(!session.can_undo());

    session
        .set_levels(Levels::default())
        .expect("default levels should be valid");
    assert!(!session.can_undo());
    assert_eq!(session.history().undo_len(), 0);
    assert_eq!(session.params().levels, Levels::default());
}

#[test]
fn session_set_levels_changes_render_and_can_undo() {
    let mut image = RgbaImage::new(2, 1);
    image.put_pixel(0, 0, Rgba([40, 40, 40, 255]));
    image.put_pixel(1, 0, Rgba([200, 200, 200, 255]));
    let original = ImageDocument::new(image, "sample.png");
    let original_raw = original.pixels.as_raw().clone();
    let mut session = EditSession::new(original);

    let levels = Levels {
        black_point: 50.0,
        white_point: 255.0,
        gamma: 1.0,
    };
    session.set_levels(levels).expect("valid levels");
    assert_eq!(session.params().levels.black_point, 50.0);
    assert!(session.can_undo());

    let rendered = session.render();
    assert_eq!(rendered.pixels.get_pixel(0, 0)[0], 0);
    let bright = rendered.pixels.get_pixel(1, 0)[0];
    assert!((i32::from(bright) - 187).abs() <= 1, "bright {bright}");

    assert!(session.undo());
    assert_eq!(session.params().levels, Levels::default());
    assert_eq!(session.render().pixels.as_raw(), &original_raw);

    assert!(session.redo());
    assert_eq!(session.params().levels, levels);
    assert_eq!(session.render().pixels.get_pixel(0, 0)[0], 0);

    let undo_len = session.history().undo_len();
    let redo_len = session.history().redo_len();
    let invalid_gap = Levels {
        black_point: 254.0,
        white_point: 254.5,
        gamma: 1.0,
    };
    assert!(session.set_levels(invalid_gap).is_err());
    let invalid_gamma = Levels {
        black_point: 0.0,
        white_point: 255.0,
        gamma: 0.0,
    };
    assert!(session.set_levels(invalid_gamma).is_err());
    assert_eq!(session.params().levels, levels);
    assert_eq!(session.history().undo_len(), undo_len);
    assert_eq!(session.history().redo_len(), redo_len);
}

#[test]
fn session_levels_can_be_undone_and_redone() {
    let mut session = EditSession::new(solid_document(2, 2, [128, 128, 128, 255]));
    let a = Levels {
        black_point: 20.0,
        white_point: 230.0,
        gamma: 1.2,
    };
    let b = Levels {
        black_point: 40.0,
        white_point: 200.0,
        gamma: 0.8,
    };
    session.set_levels(a).expect("A valid");
    session.set_levels(b).expect("B valid");

    assert!(session.undo());
    assert_eq!(session.params().levels, a);
    assert!(session.undo());
    assert_eq!(session.params().levels, Levels::default());
    assert!(!session.undo());

    assert!(session.redo());
    assert_eq!(session.params().levels, a);
    assert!(session.redo());
    assert_eq!(session.params().levels, b);
    assert!(!session.redo());
}

#[test]
fn session_levels_applies_after_exposure_and_white_balance() {
    let mut image = RgbaImage::new(2, 1);
    image.put_pixel(0, 0, Rgba([60, 60, 60, 255]));
    image.put_pixel(1, 0, Rgba([120, 90, 60, 255]));
    let original = ImageDocument::new(image, "sample.png");
    let mut session = EditSession::new(original.clone());

    let levels = Levels {
        black_point: 100.0,
        white_point: 255.0,
        gamma: 1.0,
    };
    session.set_exposure(1.0).expect("exposure valid");
    session
        .set_white_balance(8000.0, 0.2)
        .expect("white balance valid");
    session.set_levels(levels).expect("levels valid");

    let mut expected = original.clone();
    Exposure::new(1.0).apply(&mut expected).expect("exposure apply");
    WhiteBalance::new(8000.0, 0.2)
        .apply(&mut expected)
        .expect("white balance apply");
    let expected_pixels = apply_levels(&expected.pixels, &levels);
    let rendered = session.render();
    assert_eq!(rendered.pixels.as_raw(), expected_pixels.as_raw());

    // 原图 60 经曝光提亮后仍低于黑场 100，应被色阶裁为 0；若色阶在曝光之前则不会得到该结果。
    assert_eq!(rendered.pixels.get_pixel(0, 0)[0], 0);
}

#[test]
fn session_auto_levels_sets_levels_and_errors_on_flat_image() {
    let values = [40u8, 64, 90, 120, 150, 170, 200, 210];
    let mut session = EditSession::new(gray_document(&values));
    session.auto_levels().expect("gradient auto levels");
    assert_eq!(session.params().levels.black_point, 40.0);
    assert_eq!(session.params().levels.white_point, 210.0);
    assert_eq!(session.params().levels.gamma, 1.0);
    assert!(session.can_undo());
    assert!(session.undo());
    assert_eq!(session.params().levels, Levels::default());

    let mut flat = EditSession::new(solid_document(3, 2, [128, 128, 128, 255]));
    let error = flat.auto_levels().expect_err("flat image should fail");
    assert!(error.contains("图像对比度过低"), "{error}");
    assert_eq!(flat.params().levels, Levels::default());
    assert!(!flat.can_undo());
}

#[test]
fn session_levels_persist_through_rotation() {
    let mut session = EditSession::new(solid_document(4, 2, [200, 150, 100, 255]));
    let levels = Levels {
        black_point: 50.0,
        white_point: 220.0,
        gamma: 1.2,
    };
    session.set_levels(levels).expect("levels valid");
    session.set_rotation(90.0).expect("rotation valid");
    assert_eq!(session.params().levels, levels);

    let rendered = session.render();
    assert_eq!(rendered.dimensions(), (2, 4));

    assert!(session.undo());
    assert_eq!(session.params().levels, levels);
    assert_eq!(session.params().rotation_degrees, 0.0);
    assert_eq!(session.render().dimensions(), (4, 2));
}
