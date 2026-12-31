use image::{Rgba, RgbaImage};
use rustps::engine::filter::{FilterPreset, apply_filter};
use rustps::engine::{Crop, EditSession, ImageDocument};

fn solid_document(width: u32, height: u32, pixel: [u8; 4]) -> ImageDocument {
    ImageDocument::new(
        RgbaImage::from_pixel(width, height, Rgba(pixel)),
        "sample.png",
    )
}

fn pixel_at(document: &ImageDocument, x: u32, y: u32) -> [u8; 4] {
    let pixel = document.pixels.get_pixel(x, y);
    [pixel[0], pixel[1], pixel[2], pixel[3]]
}

#[test]
fn session_filter_defaults_to_none_and_preserves_pixels() {
    let original = solid_document(3, 2, [200, 100, 50, 255]);
    let session = EditSession::new(original.clone());
    assert_eq!(session.params().filter, FilterPreset::None);

    let rendered = session.render();
    assert_eq!(rendered.dimensions(), original.dimensions());
    assert_eq!(rendered.pixels.as_raw(), original.pixels.as_raw());
}

#[test]
fn session_set_filter_changes_render_and_keeps_original() {
    let original = solid_document(3, 2, [200, 100, 50, 255]);
    let original_raw = original.pixels.as_raw().clone();
    let mut session = EditSession::new(original);

    session.set_filter(FilterPreset::BlackWhite).unwrap();
    assert_eq!(session.params().filter, FilterPreset::BlackWhite);

    let rendered = session.render();
    assert_eq!(rendered.dimensions(), (3, 2));
    for pixel in rendered.pixels.pixels() {
        assert_eq!(pixel[0], pixel[1]);
        assert_eq!(pixel[1], pixel[2]);
    }
    assert_eq!(session.original().pixels.as_raw(), &original_raw);
    assert_eq!(session.original().dimensions(), (3, 2));
}

#[test]
fn session_filter_can_be_undone_and_redone() {
    let mut session = EditSession::new(solid_document(2, 2, [200, 100, 50, 255]));
    session.set_filter(FilterPreset::Warm).unwrap();
    assert!(session.can_undo());

    assert!(session.undo());
    assert_eq!(session.params().filter, FilterPreset::None);
    assert!(session.can_redo());
    assert!(!session.can_undo());

    assert!(session.redo());
    assert_eq!(session.params().filter, FilterPreset::Warm);
}

#[test]
fn session_set_same_filter_records_no_history() {
    let mut session = EditSession::new(solid_document(2, 2, [200, 100, 50, 255]));
    session.set_filter(FilterPreset::None).unwrap();
    assert!(!session.can_undo());
    assert_eq!(session.history().undo_len(), 0);

    session.set_filter(FilterPreset::Vivid).unwrap();
    assert_eq!(session.history().undo_len(), 1);

    session.set_filter(FilterPreset::Vivid).unwrap();
    assert_eq!(session.history().undo_len(), 1);
}

#[test]
fn session_filter_applies_after_exposure() {
    // 灰度图：曝光先提亮，再套黑白滤镜仍为灰度且比未调整的原始像素更亮。
    let mut gray = EditSession::new(solid_document(2, 2, [100, 100, 100, 255]));
    gray.set_exposure(1.0).unwrap();
    let exposed = gray.render();
    let exposed_value = pixel_at(&exposed, 0, 0)[0];
    assert!(exposed_value > 100, "exposure should brighten: {exposed_value}");

    gray.set_filter(FilterPreset::BlackWhite).unwrap();
    let filtered = gray.render();
    let filtered_pixel = pixel_at(&filtered, 0, 0);
    assert_eq!(filtered_pixel[0], filtered_pixel[1]);
    assert_eq!(filtered_pixel[1], filtered_pixel[2]);
    assert!(filtered_pixel[0] > 100);
    assert_eq!(filtered_pixel[0], exposed_value);

    // 彩色图：结果等于「先曝光后黑白」而非「先黑白后曝光」。
    let original = solid_document(2, 2, [200, 100, 50, 255]);
    let mut color = EditSession::new(original.clone());
    color.set_exposure(1.0).unwrap();
    let exposed_color = color.render();
    color.set_filter(FilterPreset::BlackWhite).unwrap();
    let filtered_color = color.render();
    let expected = apply_filter(&exposed_color.pixels, FilterPreset::BlackWhite);
    assert_eq!(filtered_color.pixels.as_raw(), expected.as_raw());
    for pixel in filtered_color.pixels.pixels() {
        assert_eq!(pixel[0], pixel[1]);
        assert_eq!(pixel[1], pixel[2]);
    }
}

#[test]
fn session_filter_survives_crop_and_rotation() {
    let mut session = EditSession::new(solid_document(4, 2, [200, 100, 50, 255]));
    session.set_filter(FilterPreset::Sepia).unwrap();
    session.set_rotation(90.0).unwrap();
    session.set_crop(Some(Crop::new(0, 0, 2, 3))).unwrap();
    assert_eq!(session.params().filter, FilterPreset::Sepia);

    let rendered = session.render();
    assert_eq!(rendered.dimensions(), (2, 3));
    let pixel = pixel_at(&rendered, 0, 0);
    assert!(pixel[0] > pixel[1], "r {} > g {}", pixel[0], pixel[1]);
    assert!(pixel[1] > pixel[2], "g {} > b {}", pixel[1], pixel[2]);
}
