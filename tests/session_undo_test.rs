use image::{Rgba, RgbaImage};
use rustps::engine::{Crop, EditParams, EditSession, ImageDocument};

fn solid_document(width: u32, height: u32, pixel: [u8; 4]) -> ImageDocument {
    ImageDocument::new(
        RgbaImage::from_pixel(width, height, Rgba(pixel)),
        "sample.png",
    )
}

fn session() -> EditSession {
    EditSession::new(solid_document(4, 4, [220, 140, 90, 255]))
}

#[test]
fn session_set_exposure_records_undo_entry() {
    let mut session = session();
    assert!(!session.can_undo());
    assert_eq!(session.history().undo_len(), 0);

    session.set_exposure(1.0).unwrap();
    assert!(session.can_undo());
    assert_eq!(session.history().undo_len(), 1);

    session.set_exposure(2.0).unwrap();
    assert_eq!(session.history().undo_len(), 2);

    // 相同值不重复记录，非法值不改动参数也不记录。
    session.set_exposure(2.0).unwrap();
    assert_eq!(session.history().undo_len(), 2);
    assert!(session.set_exposure(99.0).is_err());
    assert_eq!(session.history().undo_len(), 2);
    assert_eq!(session.params().exposure_ev, 2.0);
}

#[test]
fn session_undo_restores_exposure_and_redo_reapplies() {
    let mut session = session();
    session.set_exposure(1.5).unwrap();
    assert_eq!(session.params().exposure_ev, 1.5);

    assert!(session.undo());
    assert_eq!(session.params().exposure_ev, 0.0);
    assert!(session.can_redo());
    assert!(!session.can_undo());

    assert!(session.redo());
    assert_eq!(session.params().exposure_ev, 1.5);
    assert!(!session.can_redo());
}

#[test]
fn session_interaction_coalesces_multiple_changes() {
    let mut session = session();
    session.begin_interaction();
    session.set_exposure(0.5).unwrap();
    session.set_exposure(1.0).unwrap();
    session.set_exposure(1.5).unwrap();
    assert_eq!(session.history().undo_len(), 0);

    // 重复 begin 不覆盖最初的快照。
    session.begin_interaction();
    session.set_exposure(2.0).unwrap();
    session.end_interaction();

    assert_eq!(session.history().undo_len(), 1);
    assert!(session.can_undo());
    assert!(session.undo());
    assert_eq!(session.params().exposure_ev, 0.0);
    assert!(session.redo());
    assert_eq!(session.params().exposure_ev, 2.0);
}

#[test]
fn session_interaction_end_without_change_records_nothing() {
    let mut session = session();
    session.begin_interaction();
    session.end_interaction();
    assert_eq!(session.history().undo_len(), 0);
    assert!(!session.can_undo());

    session.begin_interaction();
    session.set_exposure(0.0).unwrap();
    session.end_interaction();
    assert_eq!(session.history().undo_len(), 0);

    // 未开始交互时 end_interaction 无副作用。
    session.end_interaction();
    assert_eq!(session.history().undo_len(), 0);
}

#[test]
fn session_undo_rotation_restores_previous_crop() {
    let mut session = session();
    let crop = Crop::new(0, 0, 2, 2);
    session.set_crop(Some(crop)).unwrap();
    session.set_rotation(90.0).unwrap();
    assert_eq!(session.params().rotation_degrees, 90.0);
    assert_eq!(session.params().crop, None);
    assert_eq!(session.history().undo_len(), 2);

    assert!(session.undo());
    let restored = session.params();
    assert_eq!(restored.rotation_degrees, 0.0);
    assert_eq!(restored.crop, Some(crop));

    assert!(session.redo());
    let reapplied = session.params();
    assert_eq!(reapplied.rotation_degrees, 90.0);
    assert_eq!(reapplied.crop, None);
}

#[test]
fn session_undo_crop_restores_dimensions() {
    let mut session = session();
    assert_eq!(session.render().dimensions(), (4, 4));

    session.set_crop(Some(Crop::new(1, 1, 2, 2))).unwrap();
    assert_eq!(session.render().dimensions(), (2, 2));

    assert!(session.undo());
    assert_eq!(session.params().crop, None);
    assert_eq!(session.render().dimensions(), (4, 4));

    assert!(session.redo());
    assert_eq!(session.render().dimensions(), (2, 2));
}

#[test]
fn session_undo_white_balance_and_auto() {
    let mut session = session();
    session.set_white_balance(2000.0, -1.0).unwrap();
    assert_eq!(session.history().undo_len(), 1);
    let after_manual = session.params();

    session.auto_white_balance().unwrap();
    assert_eq!(session.history().undo_len(), 2);
    assert_ne!(session.params(), after_manual);

    assert!(session.undo());
    assert_eq!(session.params(), after_manual);
    assert!(session.undo());
    assert_eq!(session.params(), EditParams::default());
    assert!(!session.undo());
}

#[test]
fn session_new_edit_after_undo_clears_redo() {
    let mut session = session();
    session.set_exposure(1.0).unwrap();
    assert!(session.undo());
    assert!(session.can_redo());
    assert_eq!(session.history().redo_len(), 1);

    session.set_exposure(2.0).unwrap();
    assert!(!session.can_redo());
    assert_eq!(session.history().redo_len(), 0);
    assert!(!session.redo());
    assert_eq!(session.params().exposure_ev, 2.0);

    assert!(session.undo());
    assert_eq!(session.params().exposure_ev, 0.0);
}

#[test]
fn session_undo_without_history_returns_false() {
    let mut session = session();
    let before = session.params();
    assert!(!session.can_undo());
    assert!(!session.can_redo());
    assert_eq!(session.history().undo_len(), 0);
    assert_eq!(session.history().redo_len(), 0);

    assert!(!session.undo());
    assert!(!session.redo());
    assert_eq!(session.params(), before);
    assert_eq!(session.params(), EditParams::default());
}
