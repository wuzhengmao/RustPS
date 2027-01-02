use image::{Rgba, RgbaImage};
use rustps::engine::{EditParams, EditSession, FaceShape, ImageDocument, describe_change};

fn solid_document(pixel: [u8; 4]) -> ImageDocument {
    ImageDocument::new(
        RgbaImage::from_pixel(4, 4, Rgba([pixel[0], pixel[1], pixel[2], pixel[3]])),
        "sample.png",
    )
}

#[test]
fn session_set_face_shape_validates_params() {
    let mut session = EditSession::new(solid_document([210, 160, 140, 255]));
    let out_of_range = FaceShape {
        slim_face: 1.5,
        ..FaceShape::default()
    };
    let error = session
        .set_face_shape(out_of_range)
        .expect_err("越界瘦脸强度应返回错误");
    assert!(error.contains("瘦脸强度"), "unexpected error: {error}");
    assert_eq!(session.params().face_shape, FaceShape::default());
    assert_eq!(session.history().undo_len(), 0);
}

#[test]
fn session_set_face_shape_records_history() {
    let mut session = EditSession::new(solid_document([210, 160, 140, 255]));
    let shape = FaceShape {
        slim_face: 0.5,
        ..FaceShape::default()
    };
    session.set_face_shape(shape).expect("合法脸型参数");
    assert_eq!(session.params().face_shape, shape);
    assert_eq!(session.history().undo_len(), 1);
    let entries = session.history_entries();
    let latest = entries.last().expect("应有历史条目");
    assert_eq!(latest.label, "脸型");
}

#[test]
fn session_set_face_shape_same_value_skips_history() {
    let mut session = EditSession::new(solid_document([210, 160, 140, 255]));
    let shape = FaceShape {
        slim_face: 0.5,
        ..FaceShape::default()
    };
    session.set_face_shape(shape).expect("第一次设置");
    assert_eq!(session.history().undo_len(), 1);
    session.set_face_shape(shape).expect("相同值设置");
    assert_eq!(session.history().undo_len(), 1);
}

#[test]
fn session_face_shape_undo_redo_restores_params() {
    let mut session = EditSession::new(solid_document([210, 160, 140, 255]));
    let shape = FaceShape {
        slim_face: 0.5,
        ..FaceShape::default()
    };
    session.set_face_shape(shape).expect("设置脸型");
    assert_eq!(session.params().face_shape, shape);

    assert!(session.undo());
    assert_eq!(session.params().face_shape, FaceShape::default());
    assert!(session.can_redo());

    assert!(session.redo());
    assert_eq!(session.params().face_shape, shape);
    assert!(!session.can_redo());
}

#[test]
fn describe_change_labels_face_shape() {
    let face_shape = FaceShape {
        slim_face: 0.5,
        big_eyes: 0.3,
        slim_nose: 0.2,
        chin: -0.25,
        cheekbones: 0.4,
        philtrum: -0.3,
        jawline: 0.2,
        brows: 0.1,
        eye_spacing: 0.0,
        inner_corner: 0.0,
        outer_corner: 0.0,
        lower_lid: 0.0,
        aegyo_sal: 0.0,
        eye_bags: 0.0,
        nose_width: 0.0,
        nose_length: 0.0,
        mouth_corner: 0.0,
        lips: 0.0,
        forehead_height: 0.0,
        hairline: 0.0,
        temples: 0.0,
        crown: 0.0,
    };
    let before = EditParams::default();
    let after = EditParams {
        face_shape,
        ..EditParams::default()
    };
    assert_eq!(describe_change(&before, &after), "脸型");
    assert_eq!(describe_change(&after, &before), "脸型");
    assert_eq!(describe_change(&after, &after), "");
}
