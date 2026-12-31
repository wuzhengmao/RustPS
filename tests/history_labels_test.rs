use rustps::engine::{
    Crop, Curve, Detail, EditHistory, EditParams, FilterPreset, HistoryEntry, Levels,
    describe_change,
};

fn params_with(exposure: f32) -> EditParams {
    EditParams {
        exposure_ev: exposure,
        ..EditParams::default()
    }
}

fn default_params() -> EditParams {
    EditParams::default()
}

#[test]
fn describe_change_returns_empty_for_no_change() {
    assert_eq!(
        describe_change(&EditParams::default(), &EditParams::default()),
        ""
    );
}

#[test]
fn describe_change_exposure_formats_signed_ev() {
    assert_eq!(
        describe_change(&default_params(), &params_with(1.0)),
        "曝光 +1.00 EV"
    );
    assert_eq!(
        describe_change(&params_with(1.0), &params_with(-0.25)),
        "曝光 -0.25 EV"
    );
}

#[test]
fn describe_change_rotation_and_crop() {
    let base = default_params();
    let rotated = EditParams {
        rotation_degrees: 90.0,
        ..base
    };
    assert_eq!(describe_change(&base, &rotated), "旋转 90.0°");

    let crop = Crop::new(1, 2, 3, 4);
    let cropped = EditParams {
        crop: Some(crop),
        ..base
    };
    assert_eq!(describe_change(&base, &cropped), "裁剪 3×4");
    assert_eq!(describe_change(&cropped, &base), "取消裁剪");
}

#[test]
fn describe_change_white_balance_temp_and_tint() {
    let base = default_params();
    let cooler = EditParams {
        temperature_k: 5000.0,
        ..base
    };
    assert_eq!(describe_change(&base, &cooler), "色温 5000K");

    let tinted = EditParams { tint: 0.25, ..base };
    assert_eq!(describe_change(&base, &tinted), "色调 +0.25");

    let both = EditParams {
        temperature_k: 5000.0,
        tint: 0.25,
        ..base
    };
    assert_eq!(describe_change(&base, &both), "色温 5000K、色调 +0.25");
}

#[test]
fn describe_change_filter_uses_display_name() {
    let base = default_params();
    let black_white = EditParams {
        filter: FilterPreset::BlackWhite,
        ..base
    };
    assert_eq!(describe_change(&base, &black_white), "滤镜 黑白");

    let sepia = EditParams {
        filter: FilterPreset::Sepia,
        ..black_white
    };
    assert_eq!(describe_change(&black_white, &sepia), "滤镜 怀旧");

    let back_to_none = EditParams {
        filter: FilterPreset::None,
        ..sepia
    };
    assert_eq!(describe_change(&sepia, &back_to_none), "滤镜 原图");
}

#[test]
fn describe_change_levels_curve_detail() {
    let base = default_params();
    let with_levels = EditParams {
        levels: Levels::new(10.0, 240.0, 1.0).unwrap(),
        ..base
    };
    assert_eq!(describe_change(&base, &with_levels), "色阶");

    let with_curve = EditParams {
        curve: Curve::new(96.0, 160.0, 200.0).unwrap(),
        ..base
    };
    assert_eq!(describe_change(&base, &with_curve), "曲线");

    let with_detail = EditParams {
        detail: Detail::new(1.0, 0.5).unwrap(),
        ..base
    };
    assert_eq!(describe_change(&base, &with_detail), "细节");

    let combined = EditParams {
        exposure_ev: 1.0,
        filter: FilterPreset::BlackWhite,
        ..Default::default()
    };
    assert_eq!(describe_change(&base, &combined), "曝光 +1.00 EV、滤镜 黑白");
}

#[test]
fn edit_history_entries_lists_states_with_labels() {
    let mut history = EditHistory::with_default_limit();
    let p0 = default_params();
    let p1 = params_with(1.0);
    let p2 = params_with(2.0);
    history.record(p0, p1);
    history.record(p1, p2);
    let entries: Vec<HistoryEntry> = history.entries(p2);
    assert_eq!(entries.len(), 3);
    let labels: Vec<&str> = entries.iter().map(|entry| entry.label.as_str()).collect();
    assert_eq!(labels, ["原始", "曝光 +1.00 EV", "曝光 +2.00 EV"]);
    let current: Vec<bool> = entries.iter().map(|entry| entry.is_current).collect();
    assert_eq!(current, [false, false, true]);
    assert_eq!(entries[0].params, p0);
    assert_eq!(entries[2].params, p2);
}

#[test]
fn edit_history_entries_after_undo_marks_previous_current() {
    let mut history = EditHistory::with_default_limit();
    let p0 = default_params();
    let p1 = params_with(1.0);
    let p2 = params_with(2.0);
    history.record(p0, p1);
    history.record(p1, p2);
    let current_params = history.undo(p2).unwrap();
    let entries = history.entries(current_params);
    assert_eq!(entries.len(), 3);
    let labels: Vec<&str> = entries.iter().map(|entry| entry.label.as_str()).collect();
    assert_eq!(labels, ["原始", "曝光 +1.00 EV", "曝光 +2.00 EV"]);
    let current: Vec<bool> = entries.iter().map(|entry| entry.is_current).collect();
    assert_eq!(current, [false, true, false]);
    assert_eq!(entries[1].params, p1);
}
