use image::{Rgba, RgbaImage};
use rustps::engine::detail::{Detail, apply_detail};
use rustps::engine::filter::apply_filter;
use rustps::engine::levels::apply_levels;
use rustps::engine::{EditSession, Exposure, FilterPreset, ImageDocument, ImageOperation, Levels};

fn solid_document(width: u32, height: u32, pixel: [u8; 4]) -> ImageDocument {
    ImageDocument::new(
        RgbaImage::from_pixel(width, height, Rgba([pixel[0], pixel[1], pixel[2], pixel[3]])),
        "sample.png",
    )
}

fn colored_document() -> ImageDocument {
    let image = RgbaImage::from_fn(4, 3, |x, y| {
        Rgba([
            (30 + x * 50 + y * 20) as u8,
            (60 + x * 30 + y * 60) as u8,
            (90 + x * 40 + y * 10) as u8,
            255,
        ])
    });
    ImageDocument::new(image, "colored.png")
}

#[test]
fn session_detail_default_and_no_history() {
    let mut session = EditSession::new(solid_document(2, 2, [128, 128, 128, 255]));
    assert_eq!(session.params().detail, Detail::default());
    assert!(!session.can_undo());

    session
        .set_detail(Detail::default())
        .expect("default detail should be valid");
    assert!(!session.can_undo());
    assert_eq!(session.history().undo_len(), 0);
    assert_eq!(session.params().detail, Detail::default());
}

#[test]
fn session_set_detail_changes_render_and_can_undo() {
    let mut image = RgbaImage::new(4, 1);
    for (x, value) in [40u8, 40, 200, 200].iter().enumerate() {
        image.put_pixel(x as u32, 0, Rgba([*value, *value, *value, 255]));
    }
    let original = ImageDocument::new(image, "sample.png");
    let original_raw = original.pixels.as_raw().clone();
    let mut session = EditSession::new(original);

    let detail = Detail {
        sharpen_amount: 2.0,
        denoise_strength: 0.0,
    };
    session.set_detail(detail).expect("valid detail");
    assert_eq!(session.params().detail, detail);
    assert!(session.can_undo());
    assert_ne!(session.render().pixels.as_raw(), &original_raw);

    assert!(session.undo());
    assert_eq!(session.params().detail, Detail::default());
    assert_eq!(session.render().pixels.as_raw(), &original_raw);

    assert!(session.redo());
    assert_eq!(session.params().detail, detail);
    assert_ne!(session.render().pixels.as_raw(), &original_raw);

    let undo_len = session.history().undo_len();
    let redo_len = session.history().redo_len();
    let invalid = Detail {
        sharpen_amount: 4.0,
        denoise_strength: 0.0,
    };
    assert!(session.set_detail(invalid).is_err());
    assert_eq!(session.params().detail, detail);
    assert_eq!(session.history().undo_len(), undo_len);
    assert_eq!(session.history().redo_len(), redo_len);
}

#[test]
fn session_detail_can_be_undone_and_redone() {
    let mut session = EditSession::new(solid_document(2, 2, [128, 128, 128, 255]));
    assert!(!session.undo(), "无历史时 undo 应返回 false 且不 panic");

    let a = Detail {
        sharpen_amount: 1.0,
        denoise_strength: 0.2,
    };
    let b = Detail {
        sharpen_amount: 2.5,
        denoise_strength: 0.8,
    };
    session.set_detail(a).expect("A valid");
    session.set_detail(b).expect("B valid");

    assert!(session.undo());
    assert_eq!(session.params().detail, a);
    assert!(session.undo());
    assert_eq!(session.params().detail, Detail::default());
    assert!(!session.undo());

    assert!(session.redo());
    assert_eq!(session.params().detail, a);
    assert!(session.redo());
    assert_eq!(session.params().detail, b);
    assert!(!session.redo());
}

#[test]
fn session_detail_applies_after_filter_and_levels() {
    let original = colored_document();
    let mut session = EditSession::new(original.clone());

    let levels = Levels {
        black_point: 20.0,
        white_point: 230.0,
        gamma: 1.2,
    };
    let filter = FilterPreset::Sepia;
    let detail = Detail {
        sharpen_amount: 1.0,
        denoise_strength: 0.5,
    };

    session.set_exposure(0.7).expect("exposure valid");
    session.set_levels(levels).expect("levels valid");
    session.set_filter(filter).expect("filter valid");
    session.set_detail(detail).expect("detail valid");

    let mut expected = original.clone();
    Exposure::new(0.7).apply(&mut expected).expect("exposure apply");
    let expected_pixels = apply_levels(&expected.pixels, &levels);
    let expected_pixels = apply_filter(&expected_pixels, filter);
    let expected_pixels = apply_detail(&expected_pixels, &detail);

    let rendered = session.render();
    assert_eq!(rendered.pixels.as_raw(), expected_pixels.as_raw());
}

#[test]
fn session_detail_persist_through_rotation() {
    let mut session = EditSession::new(colored_document());
    let detail = Detail {
        sharpen_amount: 1.5,
        denoise_strength: 0.3,
    };
    session.set_detail(detail).expect("detail valid");
    session.set_rotation(90.0).expect("rotation valid");
    assert_eq!(session.params().detail, detail);

    let rendered = session.render();
    assert_eq!(rendered.dimensions(), (3, 4));

    assert!(session.undo());
    assert_eq!(session.params().rotation_degrees, 0.0);
    assert_eq!(session.params().detail, detail);
    let unrotated = session.render();
    assert_eq!(unrotated.dimensions(), (4, 3));
}
