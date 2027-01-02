use image::{Rgba, RgbaImage};
use rustps::engine::{
    BodyShape, EditParams, EditSession, ImageDocument, describe_change,
};

fn solid_document(pixel: [u8; 4]) -> ImageDocument {
    ImageDocument::new(
        RgbaImage::from_pixel(4, 4, Rgba([pixel[0], pixel[1], pixel[2], pixel[3]])),
        "sample.png",
    )
}

fn sample_shape() -> BodyShape {
    BodyShape {
        slim_body: 0.5,
        slim_waist: 0.4,
        slim_legs: 0.3,
        long_legs: 0.2,
        neck: 0.0,
        shoulders: 0.0,
        trapezius: 0.0,
        arms: 0.0,
    }
}

#[test]
fn session_set_body_validates_params() {
    let mut session = EditSession::new(solid_document([210, 160, 140, 255]));
    let out_of_range = BodyShape {
        slim_body: 1.5,
        ..BodyShape::default()
    };
    let error = session
        .set_body(out_of_range)
        .expect_err("越界瘦身强度应返回错误");
    assert!(error.contains("瘦身强度"), "unexpected error: {error}");
    assert_eq!(session.params().body, BodyShape::default());

    let negative = BodyShape {
        long_legs: -0.5,
        ..BodyShape::default()
    };
    let error = session.set_body(negative).expect_err("负数长腿应返回错误");
    assert!(error.contains("长腿强度"), "unexpected error: {error}");

    let non_finite = BodyShape {
        slim_waist: f32::NAN,
        ..BodyShape::default()
    };
    assert!(session.set_body(non_finite).is_err());
    assert_eq!(session.params().body, BodyShape::default());
    assert_eq!(session.history().undo_len(), 0);
    assert!(!session.can_undo());
}

#[test]
fn session_set_body_records_history() {
    let mut session = EditSession::new(solid_document([210, 160, 140, 255]));
    let shape = sample_shape();
    session.set_body(shape).expect("合法美体参数");
    assert_eq!(session.params().body, shape);
    assert_eq!(session.history().undo_len(), 1);
    assert!(session.can_undo());
    let entries = session.history_entries();
    let latest = entries.last().expect("应有历史条目");
    assert_eq!(latest.label, "美体");
}

#[test]
fn session_set_body_same_value_skips_history() {
    let mut session = EditSession::new(solid_document([210, 160, 140, 255]));
    session
        .set_body(BodyShape::default())
        .expect("默认美体参数合法");
    assert_eq!(session.history().undo_len(), 0);

    let shape = sample_shape();
    session.set_body(shape).expect("设置美体");
    assert_eq!(session.history().undo_len(), 1);
    session.set_body(shape).expect("相同美体");
    assert_eq!(session.history().undo_len(), 1);
    assert!(!session.can_redo());
}

#[test]
fn session_body_undo_redo_restores_params() {
    let mut session = EditSession::new(solid_document([210, 160, 140, 255]));
    let shape = sample_shape();
    session.set_body(shape).expect("设置美体");
    assert_eq!(session.params().body, shape);

    assert!(session.undo());
    assert_eq!(session.params().body, BodyShape::default());
    assert!(session.can_redo());

    assert!(session.redo());
    assert_eq!(session.params().body, shape);
    assert!(!session.can_redo());
}

#[test]
fn session_restore_params_rejects_invalid_body() {
    let mut session = EditSession::new(solid_document([210, 160, 140, 255]));
    session.set_exposure(1.0).expect("设置曝光");
    let before = session.params();

    let invalid = EditParams {
        body: BodyShape {
            slim_legs: 2.0,
            ..BodyShape::default()
        },
        ..EditParams::default()
    };
    let error = session
        .restore_params(invalid)
        .expect_err("非法美体参数应被拒绝");
    assert!(error.contains("瘦腿强度"), "unexpected error: {error}");
    assert_eq!(session.params(), before);

    let valid = EditParams {
        body: sample_shape(),
        ..EditParams::default()
    };
    session.restore_params(valid).expect("合法美体参数应恢复成功");
    assert_eq!(session.params().body, sample_shape());
}

#[test]
fn describe_change_labels_body() {
    let body = BodyShape {
        slim_body: 0.5,
        slim_waist: 0.4,
        slim_legs: 0.3,
        long_legs: 0.2,
        neck: 0.0,
        shoulders: 0.0,
        trapezius: 0.0,
        arms: 0.0,
    };
    let before = EditParams::default();
    let after = EditParams {
        body,
        ..EditParams::default()
    };
    assert_eq!(describe_change(&before, &after), "美体");
    assert_eq!(describe_change(&after, &before), "美体");
    assert_eq!(describe_change(&after, &after), "");
}
