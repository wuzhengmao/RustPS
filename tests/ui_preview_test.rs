use gpui::{Bounds, point, px, size};

use rustps::ui::preview::{COMPARE_BADGE_ID, COMPARE_BADGE_TEXT, PreviewState, ZOOM_STEP};

const IMAGE: (u32, u32) = (400, 300);

fn fitted_preview() -> PreviewState {
    let mut state = PreviewState::new();
    state.set_viewport_bounds(Bounds::new(
        point(px(0.0), px(0.0)),
        size(px(800.0), px(600.0)),
    ));
    state
}

#[test]
fn preview_zoom_in_and_out_step() {
    let mut state = fitted_preview();
    assert!(
        (state.effective_zoom(IMAGE) - 2.0).abs() < 1e-5,
        "适应窗口时 800×600 视口显示 400×300 图片应为 2 倍"
    );
    assert!((ZOOM_STEP - 1.25).abs() < 1e-6);

    state.zoom_in(IMAGE);
    assert!(!state.fit_to_window(), "点放大按钮后应退出适应窗口状态");
    assert!(
        (state.effective_zoom(IMAGE) - 2.0 * ZOOM_STEP).abs() < 1e-4,
        "放大一级应乘 1.25：{}",
        state.effective_zoom(IMAGE)
    );

    state.zoom_out(IMAGE);
    assert!(
        (state.effective_zoom(IMAGE) - 2.0).abs() < 1e-4,
        "缩小一级应回到 2 倍：{}",
        state.effective_zoom(IMAGE)
    );
}

#[test]
fn preview_zoom_clamped_to_limits() {
    let mut state = fitted_preview();
    state.actual_size();
    for _ in 0..80 {
        state.zoom_out(IMAGE);
    }
    assert!(
        (state.effective_zoom(IMAGE) - PreviewState::MIN_ZOOM).abs() < 1e-6,
        "缩放下限应为 0.01：{}",
        state.effective_zoom(IMAGE)
    );
    for _ in 0..200 {
        state.zoom_in(IMAGE);
    }
    assert!(
        (state.effective_zoom(IMAGE) - PreviewState::MAX_ZOOM).abs() < 1e-3,
        "缩放上限应为 32：{}",
        state.effective_zoom(IMAGE)
    );
}

#[test]
fn preview_zoom_about_center_keeps_pan() {
    let mut state = fitted_preview();
    state.actual_size();
    state.zoom_in(IMAGE);
    assert!(
        (state.effective_zoom(IMAGE) - ZOOM_STEP).abs() < 1e-4,
        "100% 放大一级应为 1.25 倍：{}",
        state.effective_zoom(IMAGE)
    );
    assert!(
        state.pan().x.as_f32().abs() < 1e-4 && state.pan().y.as_f32().abs() < 1e-4,
        "以视口中心放大不应移动画面中心：{:?}",
        state.pan()
    );
}

#[test]
fn preview_fit_window_restores_fit() {
    let mut state = fitted_preview();
    state.zoom_in(IMAGE);
    assert!(!state.fit_to_window());
    state.fit_window();
    assert!(state.fit_to_window(), "适应窗口应重新标记为自动适应");
    assert!(
        (state.effective_zoom(IMAGE) - 2.0).abs() < 1e-5,
        "适应窗口缩放应为 2 倍：{}",
        state.effective_zoom(IMAGE)
    );
    assert!(state.pan().x.as_f32().abs() < 1e-6 && state.pan().y.as_f32().abs() < 1e-6);
}

#[test]
fn preview_actual_size_is_one_to_one() {
    let mut state = fitted_preview();
    assert!((state.effective_zoom(IMAGE) - 2.0).abs() < 1e-5);
    state.actual_size();
    assert!(!state.fit_to_window(), "实际大小应退出适应窗口状态");
    assert!(
        (state.effective_zoom(IMAGE) - 1.0).abs() < 1e-6,
        "实际大小缩放应为 1 倍：{}",
        state.effective_zoom(IMAGE)
    );
    assert!(state.pan().x.as_f32().abs() < 1e-6 && state.pan().y.as_f32().abs() < 1e-6);

    // 实际大小下仍可拖拽平移状态，但图片小于视口时平移被钳制回中心。
    state.start_drag(point(px(100.0), px(100.0)));
    state.drag_to(point(px(140.0), px(100.0)), true, IMAGE);
    assert!(state.pan().x.as_f32().abs() < 1e-6);
}

#[test]
fn preview_compare_badge_constants_match_design() {
    assert_eq!(COMPARE_BADGE_ID, "preview-compare-badge");
    assert_eq!(COMPARE_BADGE_TEXT, "原图");
    assert_eq!(ZOOM_STEP, 1.25);
    assert_eq!(PreviewState::MIN_ZOOM, 0.01);
    assert_eq!(PreviewState::MAX_ZOOM, 32.0);
}
