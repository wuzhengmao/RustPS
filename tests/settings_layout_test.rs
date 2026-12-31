use rustps::settings::{
    DEFAULT_MAX_MODEL_REQUESTS, MAX_MAX_MODEL_REQUESTS, MIN_MAX_MODEL_REQUESTS,
    clamp_max_model_requests,
};
use rustps::ui::settings::{
    SETTINGS_DIALOG_HEIGHT, SETTINGS_DIALOG_WIDTH, SETTINGS_HEADER_HEIGHT,
    SETTINGS_NAV_ITEM_HEIGHT, SETTINGS_NAV_WIDTH,
};

#[test]
fn settings_dialog_dimensions_match_design() {
    assert_eq!(SETTINGS_DIALOG_WIDTH, 640.0);
    assert_eq!(SETTINGS_DIALOG_HEIGHT, 520.0);
    assert_eq!(SETTINGS_HEADER_HEIGHT, 52.0);
    assert_eq!(SETTINGS_NAV_WIDTH, 170.0);
    assert_eq!(SETTINGS_NAV_ITEM_HEIGHT, 36.0);
    // 导航与右侧内容列并排，两者都不超过弹窗尺寸。
    assert!(SETTINGS_NAV_WIDTH < SETTINGS_DIALOG_WIDTH);
    assert!(SETTINGS_HEADER_HEIGHT < SETTINGS_DIALOG_HEIGHT);
}

#[test]
fn settings_content_height_accounted_by_header() {
    // 右侧列 = 固定标题行（含关闭按钮）+ 可滚动内容区；关闭按钮不随内容滚动。
    let content_height = SETTINGS_DIALOG_HEIGHT - SETTINGS_HEADER_HEIGHT;
    assert_eq!(content_height, 468.0);
    assert!(content_height > 0.0);
    // 内容区还需容纳整屏 AI 设置项（多个输入框 + 说明），至少高于单行高度。
    assert!(content_height > SETTINGS_HEADER_HEIGHT);
}

#[test]
fn settings_max_requests_bounds_match_settings() {
    assert_eq!(DEFAULT_MAX_MODEL_REQUESTS, 8);
    assert_eq!(MIN_MAX_MODEL_REQUESTS, 1);
    assert_eq!(MAX_MAX_MODEL_REQUESTS, 100);
    assert_eq!(clamp_max_model_requests(0), MIN_MAX_MODEL_REQUESTS);
    assert_eq!(clamp_max_model_requests(1), 1);
    assert_eq!(clamp_max_model_requests(8), 8);
    assert_eq!(clamp_max_model_requests(100), 100);
    assert_eq!(clamp_max_model_requests(101), MAX_MAX_MODEL_REQUESTS);
    assert_eq!(clamp_max_model_requests(usize::MAX), MAX_MAX_MODEL_REQUESTS);
}
