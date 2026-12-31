use rustps::engine::{EditHistory, EditParams};

fn params(exposure_ev: f32) -> EditParams {
    EditParams {
        exposure_ev,
        ..EditParams::default()
    }
}

#[test]
fn edit_history_record_pushes_before_and_clears_redo() {
    let mut history = EditHistory::with_default_limit();
    assert!(history.record(params(0.0), params(1.0)));
    assert!(history.record(params(1.0), params(2.0)));
    assert_eq!(history.undo_len(), 2);
    assert_eq!(history.redo_len(), 0);

    assert_eq!(history.undo(params(2.0)), Some(params(1.0)));
    assert_eq!(history.undo_len(), 1);
    assert_eq!(history.redo_len(), 1);
    assert!(history.can_redo());

    assert!(history.record(params(1.0), params(3.0)));
    assert_eq!(history.redo_len(), 0);
    assert!(!history.can_redo());
    assert_eq!(history.undo_len(), 2);
    assert_eq!(history.undo(params(3.0)), Some(params(1.0)));
}

#[test]
fn edit_history_record_ignores_noop() {
    let mut history = EditHistory::new(4);
    assert!(!history.record(params(0.5), params(0.5)));
    assert_eq!(history.undo_len(), 0);
    assert!(!history.can_undo());

    assert!(history.record(params(0.0), params(1.0)));
    assert_eq!(history.undo(params(1.0)), Some(params(0.0)));
    assert_eq!(history.redo_len(), 1);

    // 无操作记录不应清空重做栈。
    assert!(!history.record(params(0.0), params(0.0)));
    assert_eq!(history.undo_len(), 0);
    assert_eq!(history.redo_len(), 1);
}

#[test]
fn edit_history_drops_oldest_when_limit_exceeded() {
    let mut history = EditHistory::new(3);
    assert!(history.record(params(0.0), params(1.0)));
    assert!(history.record(params(1.0), params(2.0)));
    assert!(history.record(params(2.0), params(3.0)));
    assert!(history.record(params(3.0), params(4.0)));
    assert_eq!(history.undo_len(), 3);

    assert_eq!(history.undo(params(4.0)), Some(params(3.0)));
    assert_eq!(history.undo(params(3.0)), Some(params(2.0)));
    assert_eq!(history.undo(params(2.0)), Some(params(1.0)));
    assert_eq!(history.undo(params(1.0)), None);

    let mut zero_limit = EditHistory::new(0);
    assert!(zero_limit.record(params(0.0), params(1.0)));
    assert!(zero_limit.record(params(1.0), params(2.0)));
    assert_eq!(zero_limit.undo_len(), 1);
    assert_eq!(zero_limit.undo(params(2.0)), Some(params(1.0)));
}

#[test]
fn edit_history_undo_returns_previous_and_moves_to_redo() {
    let mut history = EditHistory::with_default_limit();
    assert!(history.record(params(0.0), params(1.0)));
    assert!(history.record(params(1.0), params(2.0)));

    assert_eq!(history.undo(params(2.0)), Some(params(1.0)));
    assert_eq!(history.undo_len(), 1);
    assert_eq!(history.redo_len(), 1);

    assert_eq!(history.undo(params(1.0)), Some(params(0.0)));
    assert_eq!(history.undo_len(), 0);
    assert_eq!(history.redo_len(), 2);
    assert!(!history.can_undo());
    assert!(history.can_redo());
}

#[test]
fn edit_history_redo_reapplies_after_undo() {
    let mut history = EditHistory::with_default_limit();
    assert!(history.record(params(0.0), params(1.0)));
    assert!(history.record(params(1.0), params(2.0)));

    assert_eq!(history.undo(params(2.0)), Some(params(1.0)));
    assert_eq!(history.redo(params(1.0)), Some(params(2.0)));
    assert_eq!(history.undo_len(), 2);
    assert_eq!(history.redo_len(), 0);

    assert_eq!(history.undo(params(2.0)), Some(params(1.0)));
    assert_eq!(history.undo(params(1.0)), Some(params(0.0)));
    assert_eq!(history.redo(params(0.0)), Some(params(1.0)));
    assert_eq!(history.redo(params(1.0)), Some(params(2.0)));
    assert_eq!(history.undo_len(), 2);
    assert_eq!(history.redo_len(), 0);
}

#[test]
fn edit_history_undo_redo_return_none_at_bounds() {
    let mut history = EditHistory::new(10);
    assert_eq!(history.undo(params(0.0)), None);
    assert_eq!(history.redo(params(0.0)), None);
    assert_eq!(history.undo_len(), 0);
    assert_eq!(history.redo_len(), 0);

    assert!(history.record(params(0.0), params(1.0)));
    assert_eq!(history.undo(params(1.0)), Some(params(0.0)));
    assert_eq!(history.undo(params(0.0)), None);
    assert_eq!(history.redo(params(0.0)), Some(params(1.0)));
    assert_eq!(history.redo(params(1.0)), None);
}

#[test]
fn edit_history_clear_empties_stacks() {
    let mut history = EditHistory::with_default_limit();
    assert!(history.record(params(0.0), params(1.0)));
    assert!(history.record(params(1.0), params(2.0)));
    assert_eq!(history.undo(params(2.0)), Some(params(1.0)));
    assert_eq!(history.undo_len(), 1);
    assert_eq!(history.redo_len(), 1);

    history.clear();
    assert_eq!(history.undo_len(), 0);
    assert_eq!(history.redo_len(), 0);
    assert!(!history.can_undo());
    assert!(!history.can_redo());
    assert_eq!(history.undo(params(1.0)), None);
    assert_eq!(history.redo(params(1.0)), None);
}
