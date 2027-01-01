use rustps::ui::status_bar::{
    COMPARE_BUTTON_ID, STATUS_BAR_HEIGHT, ZOOM_ACTUAL_BUTTON_ID, ZOOM_FIT_BUTTON_ID,
    ZOOM_IN_BUTTON_ID, ZOOM_LABEL_ID, ZOOM_OUT_BUTTON_ID, compare_tooltip, image_size_text,
    zoom_text,
};
use rustps::ui::tooltip::{
    SHORTCUT_ZOOM_ACTUAL, SHORTCUT_ZOOM_FIT, SHORTCUT_ZOOM_IN, SHORTCUT_ZOOM_OUT, tooltip_text,
};

#[test]
fn status_bar_texts_are_localized() {
    assert_eq!(zoom_text(1.0), "缩放 100%");
    assert_eq!(zoom_text(0.25), "缩放 25%");
    assert_eq!(zoom_text(1.234), "缩放 123%");
    assert_eq!(zoom_text(f32::NAN), "缩放 —");
    assert_eq!(zoom_text(f32::INFINITY), "缩放 —");
    assert_eq!(image_size_text(1920, 1080), "1920 × 1080 像素");
    assert_eq!(image_size_text(4, 3), "4 × 3 像素");
}

#[test]
fn status_bar_control_ids_match_design() {
    assert_eq!(COMPARE_BUTTON_ID, "status-compare");
    assert_eq!(ZOOM_OUT_BUTTON_ID, "status-zoom-out");
    assert_eq!(ZOOM_IN_BUTTON_ID, "status-zoom-in");
    assert_eq!(ZOOM_FIT_BUTTON_ID, "status-zoom-fit");
    assert_eq!(ZOOM_ACTUAL_BUTTON_ID, "status-zoom-actual");
    assert_eq!(ZOOM_LABEL_ID, "status-zoom-label");
}

#[test]
fn status_bar_height_matches_design() {
    assert_eq!(STATUS_BAR_HEIGHT, 24.0);
}

#[test]
fn tooltip_zoom_shortcuts_match_key_bindings() {
    assert_eq!(SHORTCUT_ZOOM_IN, "Ctrl+=");
    assert_eq!(SHORTCUT_ZOOM_OUT, "Ctrl+-");
    assert_eq!(SHORTCUT_ZOOM_FIT, "Ctrl+0");
    assert_eq!(SHORTCUT_ZOOM_ACTUAL, "Ctrl+1");

    assert_eq!(tooltip_text("放大", Some(SHORTCUT_ZOOM_IN)), "放大 (Ctrl+=)");
    assert_eq!(tooltip_text("缩小", Some(SHORTCUT_ZOOM_OUT)), "缩小 (Ctrl+-)");
    assert_eq!(
        tooltip_text("适应窗口", Some(SHORTCUT_ZOOM_FIT)),
        "适应窗口 (Ctrl+0)"
    );
    assert_eq!(
        tooltip_text("实际大小", Some(SHORTCUT_ZOOM_ACTUAL)),
        "实际大小 (Ctrl+1)"
    );
}

#[test]
fn status_bar_compare_tooltip_reflects_state() {
    assert_eq!(compare_tooltip(false), "对比原图");
    assert_eq!(compare_tooltip(true), "退出原图对比");
}
