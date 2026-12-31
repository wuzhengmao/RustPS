use image::{Rgba, RgbaImage};
use rustps::engine::{EditParams, EditSession, FilterPreset, ImageDocument};

fn solid_document(width: u32, height: u32, pixel: [u8; 4]) -> ImageDocument {
    ImageDocument::new(
        RgbaImage::from_pixel(width, height, Rgba(pixel)),
        "sample.png",
    )
}

fn session() -> EditSession {
    EditSession::new(solid_document(4, 4, [220, 140, 90, 255]))
}

fn params_with(exposure: f32) -> EditParams {
    EditParams {
        exposure_ev: exposure,
        ..EditParams::default()
    }
}

fn labels(session: &EditSession) -> Vec<String> {
    session
        .history_entries()
        .into_iter()
        .map(|entry| entry.label)
        .collect()
}

#[test]
fn session_history_entries_start_with_original() {
    let session = session();
    let entries = session.history_entries();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].label, "原始");
    assert!(entries[0].is_current);
    assert_eq!(entries[0].params, EditParams::default());
    assert_eq!(entries[0].params, params_with(0.0));
    assert_eq!(session.history_index(), 0);
}

#[test]
fn session_history_entry_labels_follow_edits() {
    let mut session = session();
    session.set_exposure(1.0).unwrap();
    session.set_exposure(2.0).unwrap();
    let entries = session.history_entries();
    assert_eq!(entries.len(), 3);
    let names: Vec<&str> = entries.iter().map(|entry| entry.label.as_str()).collect();
    assert_eq!(names, ["原始", "曝光 +1.00 EV", "曝光 +2.00 EV"]);
    assert_eq!(session.history_index(), 2);
    assert!(entries.last().unwrap().is_current);
}

#[test]
fn session_jump_to_previous_state() {
    let mut session = session();
    session.set_exposure(1.0).unwrap();
    session.set_exposure(2.0).unwrap();
    assert!(session.jump_to(0));
    assert_eq!(session.params().exposure_ev, 0.0);
    assert_eq!(session.history_index(), 0);
    assert!(session.can_redo());
    let entries = session.history_entries();
    assert!(entries[0].is_current);
    assert!(!entries.last().unwrap().is_current);
}

#[test]
fn session_jump_to_future_state() {
    let mut session = session();
    session.set_exposure(1.0).unwrap();
    session.set_exposure(2.0).unwrap();
    assert!(session.jump_to(0));
    assert!(session.jump_to(2));
    assert_eq!(session.params().exposure_ev, 2.0);
    assert_eq!(session.history_index(), 2);
    assert!(!session.can_redo());
}

#[test]
fn session_jump_to_current_is_noop() {
    let mut session = session();
    session.set_exposure(1.0).unwrap();
    session.set_exposure(2.0).unwrap();
    let before_params = session.params();
    let before_undo = session.history().undo_len();
    let before_redo = session.history().redo_len();
    assert!(!session.jump_to(2));
    assert_eq!(session.params(), before_params);
    assert_eq!(session.history().undo_len(), before_undo);
    assert_eq!(session.history().redo_len(), before_redo);
}

#[test]
fn session_jump_to_out_of_range_is_noop() {
    let mut session = session();
    session.set_exposure(1.0).unwrap();
    session.set_exposure(2.0).unwrap();
    let before_params = session.params();
    let before_undo = session.history().undo_len();
    let before_redo = session.history().redo_len();
    assert!(!session.jump_to(99));
    assert_eq!(session.params(), before_params);
    assert_eq!(session.history().undo_len(), before_undo);
    assert_eq!(session.history().redo_len(), before_redo);
}

#[test]
fn session_jump_to_keeps_history_lengths() {
    let mut session = session();
    session.set_exposure(1.0).unwrap();
    session.set_exposure(2.0).unwrap();
    for target in [0usize, 1, 2] {
        assert!(session.jump_to(target));
        assert_eq!(
            session.history().undo_len() + session.history().redo_len(),
            2
        );
        assert_eq!(session.history_entries().len(), 3);
    }
}

#[test]
fn session_jump_to_after_interaction_coalesced() {
    let mut session = session();
    session.begin_interaction();
    session.set_exposure(0.5).unwrap();
    session.set_exposure(1.5).unwrap();
    session.end_interaction();
    let entries = session.history_entries();
    assert_eq!(entries.len(), 2);
    let names: Vec<&str> = entries.iter().map(|entry| entry.label.as_str()).collect();
    assert_eq!(names, ["原始", "曝光 +1.50 EV"]);

    assert!(session.jump_to(0));
    assert_eq!(session.params(), EditParams::default());
    assert!(session.jump_to(1));
    assert_eq!(session.params().exposure_ev, 1.5);
}

#[test]
fn session_history_labels_stable_after_jump() {
    let mut session = session();
    session.set_exposure(1.0).unwrap();
    session.set_filter(FilterPreset::BlackWhite).unwrap();
    session.set_rotation(90.0).unwrap();
    let snapshot = labels(&session);
    assert_eq!(snapshot.len(), 4);

    assert!(session.jump_to(1));
    assert_eq!(labels(&session), snapshot);
    assert!(session.jump_to(3));
    assert_eq!(labels(&session), snapshot);
    assert!(session.undo());
    assert_eq!(labels(&session), snapshot);
    assert!(session.redo());
    assert_eq!(labels(&session), snapshot);
}
