use image::{Rgba, RgbaImage};
use rustps::engine::{
    EditParams, EditSession, ImageDocument, Makeup, describe_change,
};

fn solid_document(pixel: [u8; 4]) -> ImageDocument {
    ImageDocument::new(
        RgbaImage::from_pixel(4, 4, Rgba([pixel[0], pixel[1], pixel[2], pixel[3]])),
        "sample.png",
    )
}

fn sample_makeup() -> Makeup {
    Makeup {
        lipstick: 0.55,
        blush: 0.35,
        eyeshadow: 0.30,
        contour: 0.25,
        highlight: 0.30,
        double_eyelid: 0.35,
        brows: 0.30,
        nose_shadow: 0.25,
        hairline_shadow: 0.20,
        contacts: 0.30,
    }
}

#[test]
fn session_set_makeup_validates_params() {
    let mut session = EditSession::new(solid_document([210, 160, 140, 255]));
    let out_of_range = Makeup {
        lipstick: 1.5,
        ..Makeup::default()
    };
    let error = session
        .set_makeup(out_of_range)
        .expect_err("越界口红强度应返回错误");
    assert!(error.contains("口红强度"), "unexpected error: {error}");
    assert_eq!(session.params().makeup, Makeup::default());

    let negative = Makeup {
        highlight: -0.5,
        ..Makeup::default()
    };
    let error = session
        .set_makeup(negative)
        .expect_err("负数高光强度应返回错误");
    assert!(error.contains("高光强度"), "unexpected error: {error}");

    let non_finite = Makeup {
        blush: f32::NAN,
        ..Makeup::default()
    };
    assert!(session.set_makeup(non_finite).is_err());
    assert_eq!(session.params().makeup, Makeup::default());
    assert_eq!(session.history().undo_len(), 0);
    assert!(!session.can_undo());
}

#[test]
fn session_set_makeup_records_history() {
    let mut session = EditSession::new(solid_document([210, 160, 140, 255]));
    let makeup = sample_makeup();
    session.set_makeup(makeup).expect("合法妆容参数");
    assert_eq!(session.params().makeup, makeup);
    assert_eq!(session.history().undo_len(), 1);
    assert!(session.can_undo());
    let entries = session.history_entries();
    let latest = entries.last().expect("应有历史条目");
    assert_eq!(latest.label, "妆容");
}

#[test]
fn session_set_makeup_same_value_skips_history() {
    let mut session = EditSession::new(solid_document([210, 160, 140, 255]));
    session
        .set_makeup(Makeup::default())
        .expect("默认妆容参数合法");
    assert_eq!(session.history().undo_len(), 0);

    let makeup = sample_makeup();
    session.set_makeup(makeup).expect("设置妆容");
    assert_eq!(session.history().undo_len(), 1);
    session.set_makeup(makeup).expect("相同妆容");
    assert_eq!(session.history().undo_len(), 1);
    assert!(!session.can_redo());
}

#[test]
fn session_makeup_undo_redo_restores_params() {
    let mut session = EditSession::new(solid_document([210, 160, 140, 255]));
    let makeup = sample_makeup();
    session.set_makeup(makeup).expect("设置妆容");
    assert_eq!(session.params().makeup, makeup);

    assert!(session.undo());
    assert_eq!(session.params().makeup, Makeup::default());
    assert!(session.can_redo());

    assert!(session.redo());
    assert_eq!(session.params().makeup, makeup);
    assert!(!session.can_redo());
}

#[test]
fn session_restore_params_rejects_invalid_makeup() {
    let mut session = EditSession::new(solid_document([210, 160, 140, 255]));
    session.set_exposure(1.0).expect("设置曝光");
    let before = session.params();

    let invalid = EditParams {
        makeup: Makeup {
            eyeshadow: 2.0,
            ..Makeup::default()
        },
        ..EditParams::default()
    };
    let error = session
        .restore_params(invalid)
        .expect_err("非法妆容参数应被拒绝");
    assert!(error.contains("眼影强度"), "unexpected error: {error}");
    assert_eq!(session.params(), before);

    let valid = EditParams {
        makeup: sample_makeup(),
        ..EditParams::default()
    };
    session.restore_params(valid).expect("合法妆容参数应恢复成功");
    assert_eq!(session.params().makeup, sample_makeup());
}

#[test]
fn describe_change_labels_makeup() {
    let makeup = sample_makeup();
    let before = EditParams::default();
    let after = EditParams {
        makeup,
        ..EditParams::default()
    };
    assert_eq!(describe_change(&before, &after), "妆容");
    assert_eq!(describe_change(&after, &before), "妆容");
    assert_eq!(describe_change(&after, &after), "");
}
