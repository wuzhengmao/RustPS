use image::{Rgba, RgbaImage};
use rustps::engine::cutout::Cutout;
use rustps::engine::{EditParams, EditSession, ImageDocument, describe_change};

fn solid_document(width: u32, height: u32, pixel: [u8; 4]) -> ImageDocument {
    ImageDocument::new(
        RgbaImage::from_pixel(
            width,
            height,
            Rgba([pixel[0], pixel[1], pixel[2], pixel[3]]),
        ),
        "sample.png",
    )
}

fn cutout_document() -> ImageDocument {
    let mut image = RgbaImage::from_pixel(5, 5, Rgba([20, 40, 60, 255]));
    for y in 1..4 {
        for x in 1..4 {
            image.put_pixel(x, y, Rgba([200, 220, 240, 255]));
        }
    }
    ImageDocument::new(image, "cutout.png")
}

#[test]
fn session_set_cutout_validates_params() {
    let mut session = EditSession::new(solid_document(4, 4, [100, 100, 100, 255]));
    let invalid_tolerance = Cutout {
        enabled: true,
        tolerance: 101.0,
        feather: 0.0,
    };
    assert!(session.set_cutout(invalid_tolerance).is_err());
    assert_eq!(session.params().cutout, Cutout::default());

    let invalid_feather = Cutout {
        enabled: true,
        tolerance: 30.0,
        feather: 11.0,
    };
    assert!(session.set_cutout(invalid_feather).is_err());
    assert_eq!(session.params().cutout, Cutout::default());

    let non_finite = Cutout {
        enabled: true,
        tolerance: f32::NAN,
        feather: 0.0,
    };
    assert!(session.set_cutout(non_finite).is_err());
    assert_eq!(session.params().cutout, Cutout::default());
    assert_eq!(session.history().undo_len(), 0);
    assert!(!session.can_undo());
}

#[test]
fn session_set_cutout_records_history() {
    let mut session = EditSession::new(cutout_document());
    let before_len = session.history().undo_len();
    let cutout = Cutout::new(true, 25.0, 2.0).unwrap();
    session.set_cutout(cutout).expect("valid cutout");
    assert_eq!(session.history().undo_len(), before_len + 1);
    assert!(session.can_undo());
    assert_eq!(session.params().cutout, cutout);
}

#[test]
fn session_set_cutout_same_value_skips_history() {
    let mut session = EditSession::new(cutout_document());
    session
        .set_cutout(Cutout::default())
        .expect("default cutout valid");
    assert_eq!(session.history().undo_len(), 0);

    let cutout = Cutout::new(true, 25.0, 2.0).unwrap();
    session.set_cutout(cutout).expect("valid cutout");
    assert_eq!(session.history().undo_len(), 1);
    session.set_cutout(cutout).expect("same cutout valid");
    assert_eq!(session.history().undo_len(), 1);
    assert!(!session.can_redo());
}

#[test]
fn session_cutout_undo_redo() {
    let mut session = EditSession::new(cutout_document());
    let cutout = Cutout::new(true, 25.0, 2.0).unwrap();
    session.set_cutout(cutout).expect("valid cutout");

    assert!(session.undo());
    assert_eq!(session.params().cutout, Cutout::default());
    assert!(!session.params().cutout.enabled);

    assert!(session.redo());
    assert_eq!(session.params().cutout, cutout);
    assert!(session.params().cutout.enabled);
    assert_eq!(session.params().cutout.tolerance, 25.0);
    assert_eq!(session.params().cutout.feather, 2.0);
}

#[test]
fn session_render_applies_cutout() {
    let original = cutout_document();
    let original_raw = original.pixels.as_raw().clone();
    let mut session = EditSession::new(original);
    let cutout = Cutout::new(true, 30.0, 0.0).unwrap();
    session.set_cutout(cutout).expect("valid cutout");

    let rendered = session.render();
    assert_eq!(rendered.dimensions(), (5, 5));
    for (x, y, pixel) in rendered.pixels.enumerate_pixels() {
        let is_fg = (1..4).contains(&x) && (1..4).contains(&y);
        assert_eq!(pixel[3], if is_fg { 255 } else { 0 }, "alpha at ({x}, {y})");
        let index = ((y * 5 + x) * 4) as usize;
        assert_eq!(&pixel.0[..3], &original_raw[index..index + 3]);
    }

    session
        .set_cutout(Cutout::default())
        .expect("default cutout valid");
    assert_eq!(session.render().pixels.as_raw(), &original_raw);
}

#[test]
fn describe_change_labels_cutout() {
    let default = EditParams::default();
    let enabled = EditParams {
        cutout: Cutout::new(true, 25.0, 2.0).unwrap(),
        ..EditParams::default()
    };
    assert_eq!(describe_change(&default, &enabled), "抠图");
    assert_eq!(describe_change(&enabled, &default), "关闭抠图");
    assert_eq!(describe_change(&default, &default), "");

    let disabled_custom = EditParams {
        cutout: Cutout {
            enabled: false,
            tolerance: 50.0,
            feather: 3.0,
        },
        ..EditParams::default()
    };
    assert_eq!(describe_change(&enabled, &disabled_custom), "关闭抠图");
}
