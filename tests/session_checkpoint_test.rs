use image::{Rgba, RgbaImage};
use rustps::engine::{Curve, Detail, EditParams, EditSession, ImageDocument, Levels};

fn session() -> EditSession {
    let document = ImageDocument::new(
        RgbaImage::from_pixel(4, 4, Rgba([220, 140, 90, 255])),
        "sample.png",
    );
    EditSession::new(document)
}

#[test]
fn checkpoint_restores_params_and_history() {
    let mut session = session();
    session.set_exposure(1.0).unwrap();
    let checkpoint = session.checkpoint();

    session
        .set_detail(Detail {
            sharpen_amount: 1.0,
            denoise_strength: 0.5,
        })
        .unwrap();
    session
        .set_levels(Levels {
            black_point: 10.0,
            white_point: 240.0,
            gamma: 1.2,
        })
        .unwrap();
    assert_eq!(session.params().exposure_ev, 1.0);
    assert_eq!(session.params().detail.sharpen_amount, 1.0);
    assert_eq!(session.history().undo_len(), 3);

    session.restore_checkpoint(checkpoint);
    assert_eq!(session.params().exposure_ev, 1.0);
    assert_eq!(session.params().detail, Detail::default());
    assert_eq!(session.params().levels, Levels::default());
    assert_eq!(session.history().undo_len(), 1);
    assert!(session.can_undo());
    assert!(!session.can_redo());
}

#[test]
fn checkpoint_restore_replays_undo_and_redo() {
    let mut session = session();
    session.set_exposure(1.0).unwrap();
    session.set_exposure(2.0).unwrap();
    let checkpoint = session.checkpoint();

    session.set_exposure(-1.0).unwrap();
    session.set_exposure(-2.0).unwrap();
    session.restore_checkpoint(checkpoint);
    assert_eq!(session.params().exposure_ev, 2.0);

    // 恢复后的历史栈可继续撤销/重做。
    assert!(session.undo());
    assert_eq!(session.params().exposure_ev, 1.0);
    assert!(session.undo());
    assert_eq!(session.params().exposure_ev, 0.0);
    assert!(!session.undo());

    assert!(session.redo());
    assert_eq!(session.params().exposure_ev, 1.0);
    assert!(session.redo());
    assert_eq!(session.params().exposure_ev, 2.0);
    assert!(!session.redo());
}

#[test]
fn checkpoint_ignores_later_edits() {
    let mut session = session();
    let initial = session.checkpoint();

    session.set_exposure(1.5).unwrap();
    session
        .set_curve(Curve {
            shadows: 40.0,
            midtones: 128.0,
            highlights: 200.0,
        })
        .unwrap();
    // 撤销一步后再取一次状态，也不影响此前保存的快照。
    assert!(session.undo());
    session.restore_checkpoint(initial);
    assert_eq!(session.params(), EditParams::default());
    assert!(!session.can_undo());
    assert!(!session.can_redo());
    assert_eq!(session.history().undo_len(), 0);
}

#[test]
fn checkpoint_survives_render_and_interaction_state() {
    let mut session = session();
    session.set_exposure(0.5).unwrap();
    let checkpoint = session.checkpoint();
    let clone = checkpoint.clone();

    // 渲染不改变参数与快照。
    let rendered = session.render();
    assert_eq!(rendered.dimensions(), (4, 4));
    assert_eq!(session.params().exposure_ev, 0.5);

    // 中途开始交互（拖动）并继续编辑，恢复后交互态一并回到快照时刻（未在交互中）。
    session.begin_interaction();
    session.set_exposure(0.75).unwrap();
    session.set_exposure(1.5).unwrap();
    let _ = session.render();
    assert_eq!(session.params().exposure_ev, 1.5);
    assert_eq!(session.history().undo_len(), 1);

    session.restore_checkpoint(checkpoint);
    assert_eq!(session.params().exposure_ev, 0.5);
    assert_eq!(session.history().undo_len(), 1);

    // 快照可重复使用（克隆后再次恢复）。
    session.set_exposure(2.0).unwrap();
    assert_eq!(session.history().undo_len(), 2);
    session.restore_checkpoint(clone);
    assert_eq!(session.params().exposure_ev, 0.5);
    assert_eq!(session.history().undo_len(), 1);
}
