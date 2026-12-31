use image::{Rgba, RgbaImage};
use rustps::engine::{Crop, EditParams, EditSession, EraseRegion, ImageDocument, describe_change};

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

#[test]
fn session_set_erase_records_history_and_undo_restores() {
    let mut session = EditSession::new(solid_document(6, 6, [100, 100, 100, 255]));
    let region = EraseRegion::new(1, 1, 2, 2);
    session.set_erase(Some(region)).expect("valid erase region");
    assert_eq!(session.params().erase, Some(region));
    assert_eq!(session.history().undo_len(), 1);

    assert!(session.undo());
    assert_eq!(session.params().erase, None);
    assert!(session.redo());
    assert_eq!(session.params().erase, Some(region));
}

#[test]
fn session_set_erase_same_value_skips_history() {
    let mut session = EditSession::new(solid_document(6, 6, [100, 100, 100, 255]));
    let region = EraseRegion::new(1, 1, 2, 2);
    session.set_erase(Some(region)).expect("valid erase region");
    assert_eq!(session.history().undo_len(), 1);
    session.set_erase(Some(region)).expect("same erase region");
    assert_eq!(session.history().undo_len(), 1);
}

#[test]
fn session_set_erase_validates_against_rendered_dimensions() {
    let mut session = EditSession::new(solid_document(4, 4, [100, 100, 100, 255]));
    session
        .set_crop(Some(Crop::new(0, 0, 2, 2)))
        .expect("valid crop");
    let error = session
        .set_erase(Some(EraseRegion::new(1, 1, 2, 2)))
        .expect_err("超出裁剪区域应报错");
    assert!(error.contains("超出图像范围"), "{error}");
    assert_eq!(session.params().erase, None);
    session
        .set_erase(Some(EraseRegion::new(0, 0, 2, 2)))
        .expect("裁剪范围内合法");

    let mut rotated = EditSession::new(solid_document(4, 2, [100, 100, 100, 255]));
    rotated.set_rotation(90.0).expect("valid rotation");
    rotated
        .set_erase(Some(EraseRegion::new(0, 0, 2, 4)))
        .expect("旋转后尺寸 2x4 合法");
    let error = rotated
        .set_erase(Some(EraseRegion::new(1, 2, 2, 1)))
        .expect_err("旋转后越界应报错");
    assert!(error.contains("超出图像范围"), "{error}");
}

#[test]
fn session_set_rotation_clears_erase() {
    let mut session = EditSession::new(solid_document(6, 6, [100, 100, 100, 255]));
    session
        .set_erase(Some(EraseRegion::new(1, 1, 2, 2)))
        .expect("valid erase region");
    session.set_rotation(90.0).expect("valid rotation");
    assert_eq!(session.params().erase, None);
}

#[test]
fn session_set_crop_clears_erase() {
    let mut session = EditSession::new(solid_document(6, 6, [100, 100, 100, 255]));
    session
        .set_erase(Some(EraseRegion::new(1, 1, 2, 2)))
        .expect("valid erase region");
    session
        .set_crop(Some(Crop::new(0, 0, 4, 4)))
        .expect("valid crop");
    assert_eq!(session.params().erase, None);
}

#[test]
fn session_render_applies_erase_region() {
    let mut image = RgbaImage::from_pixel(6, 6, Rgba([200, 100, 50, 255]));
    for y in 2..4 {
        for x in 2..4 {
            image.put_pixel(x, y, Rgba([0, 0, 0, 255]));
        }
    }
    let mut session = EditSession::new(ImageDocument::new(image, "erase.png"));
    session
        .set_erase(Some(EraseRegion::new(2, 2, 2, 2)))
        .expect("valid erase region");
    let rendered = session.render();
    assert_eq!(rendered.dimensions(), (6, 6));
    for (x, y, pixel) in rendered.pixels.enumerate_pixels() {
        assert_eq!(
            pixel.0,
            [200, 100, 50, 255],
            "像素 ({x}, {y}) 应被填充为背景色"
        );
    }
}

#[test]
fn session_clear_erase_records_history() {
    let mut session = EditSession::new(solid_document(6, 6, [100, 100, 100, 255]));
    session
        .set_erase(Some(EraseRegion::new(1, 1, 2, 2)))
        .expect("valid erase region");
    session.set_erase(None).expect("clear erase");
    assert_eq!(session.params().erase, None);
    assert_eq!(session.history().undo_len(), 2);
    session.set_erase(None).expect("clear erase again");
    assert_eq!(session.history().undo_len(), 2);
}

#[test]
fn describe_change_erase_labels() {
    let default = EditParams::default();
    let erased = EditParams {
        erase: Some(EraseRegion::new(2, 3, 3, 2)),
        ..EditParams::default()
    };
    assert_eq!(describe_change(&default, &erased), "擦除 3×2");
    assert_eq!(describe_change(&erased, &default), "清除擦除");
    assert_eq!(describe_change(&default, &default), "");
}
