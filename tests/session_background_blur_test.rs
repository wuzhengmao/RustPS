use image::{Rgba, RgbaImage};
use rustps::engine::{
    BackgroundBlur, EditParams, EditSession, ImageDocument, describe_change,
};

fn solid_document(pixel: [u8; 4]) -> ImageDocument {
    ImageDocument::new(
        RgbaImage::from_pixel(4, 4, Rgba([pixel[0], pixel[1], pixel[2], pixel[3]])),
        "sample.png",
    )
}

fn sample_blur() -> BackgroundBlur {
    BackgroundBlur { strength: 0.5 }
}

#[test]
fn session_set_background_blur_validates_params() {
    let mut session = EditSession::new(solid_document([210, 160, 140, 255]));
    let error = session
        .set_background_blur(BackgroundBlur { strength: 1.5 })
        .expect_err("越界虚化强度应返回错误");
    assert!(error.contains("虚化强度"), "unexpected error: {error}");
    assert_eq!(session.params().background_blur, BackgroundBlur::default());

    let negative = BackgroundBlur { strength: -0.2 };
    let error = session
        .set_background_blur(negative)
        .expect_err("负数虚化强度应返回错误");
    assert!(error.contains("虚化强度"), "unexpected error: {error}");

    let non_finite = BackgroundBlur { strength: f32::NAN };
    assert!(session.set_background_blur(non_finite).is_err());
    assert_eq!(session.params().background_blur, BackgroundBlur::default());
    assert_eq!(session.history().undo_len(), 0);
    assert!(!session.can_undo());
}

#[test]
fn session_set_background_blur_records_history() {
    let mut session = EditSession::new(solid_document([210, 160, 140, 255]));
    let blur = sample_blur();
    session
        .set_background_blur(blur)
        .expect("合法背景虚化参数");
    assert_eq!(session.params().background_blur, blur);
    assert_eq!(session.history().undo_len(), 1);
    assert!(session.can_undo());
    let entries = session.history_entries();
    let latest = entries.last().expect("应有历史条目");
    assert_eq!(latest.label, "背景虚化");
}

#[test]
fn session_set_background_blur_same_value_skips_history() {
    let mut session = EditSession::new(solid_document([210, 160, 140, 255]));
    session
        .set_background_blur(BackgroundBlur::default())
        .expect("默认背景虚化参数合法");
    assert_eq!(session.history().undo_len(), 0);

    let blur = sample_blur();
    session.set_background_blur(blur).expect("设置背景虚化");
    assert_eq!(session.history().undo_len(), 1);
    session.set_background_blur(blur).expect("相同背景虚化");
    assert_eq!(session.history().undo_len(), 1);
    assert!(!session.can_redo());
}

#[test]
fn session_background_blur_undo_redo_restores_params() {
    let mut session = EditSession::new(solid_document([210, 160, 140, 255]));
    let blur = sample_blur();
    session.set_background_blur(blur).expect("设置背景虚化");
    assert_eq!(session.params().background_blur, blur);

    assert!(session.undo());
    assert_eq!(
        session.params().background_blur,
        BackgroundBlur::default()
    );
    assert!(session.can_redo());

    assert!(session.redo());
    assert_eq!(session.params().background_blur, blur);
    assert!(!session.can_redo());
}

#[test]
fn session_restore_params_rejects_invalid_background_blur() {
    let mut session = EditSession::new(solid_document([210, 160, 140, 255]));
    session.set_exposure(1.0).expect("设置曝光");
    let before = session.params();

    let invalid = EditParams {
        background_blur: BackgroundBlur { strength: -0.1 },
        ..EditParams::default()
    };
    let error = session
        .restore_params(invalid)
        .expect_err("非法背景虚化参数应被拒绝");
    assert!(error.contains("虚化强度"), "unexpected error: {error}");
    assert_eq!(session.params(), before);

    let valid = EditParams {
        background_blur: sample_blur(),
        ..EditParams::default()
    };
    session
        .restore_params(valid)
        .expect("合法背景虚化参数应恢复成功");
    assert_eq!(session.params().background_blur, sample_blur());
}

#[test]
fn describe_change_labels_background_blur() {
    let blur = sample_blur();
    let before = EditParams::default();
    let after = EditParams {
        background_blur: blur,
        ..EditParams::default()
    };
    assert_eq!(describe_change(&before, &after), "背景虚化");
    assert_eq!(describe_change(&after, &before), "背景虚化");
    assert_eq!(describe_change(&after, &after), "");
}
