use std::path::{Path, PathBuf};

use rustps::batch::{BatchItemResult, BatchReport, BatchSource, DEFAULT_SUFFIX};
use rustps::engine::RecipeId;
use rustps::ui::batch_ui::{
    BATCH_CANCEL_ID, BATCH_CLOSE_ID, BATCH_DIALOG_ID, BATCH_DIALOG_MAX_HEIGHT, BATCH_DIALOG_WIDTH,
    BATCH_INPUT_DIR_ID, BATCH_OUTPUT_DIR_ID, BATCH_OVERLAY_ID, BATCH_PICK_INPUT_ID,
    BATCH_PICK_OUTPUT_ID, BATCH_PROGRESS_ID, BATCH_RESULT_ID, BATCH_START_ID,
    BATCH_SUFFIX_INPUT_ID, BATCH_SUFFIX_PLACEHOLDER, dir_text, progress_text, report_text,
    source_button_id,
};

#[test]
fn batch_ui_ids_match_design() {
    assert_eq!(BATCH_OVERLAY_ID, "batch-overlay");
    assert_eq!(BATCH_DIALOG_ID, "batch-dialog");
    assert_eq!(BATCH_INPUT_DIR_ID, "batch-input-dir");
    assert_eq!(BATCH_PICK_INPUT_ID, "batch-pick-input");
    assert_eq!(BATCH_OUTPUT_DIR_ID, "batch-output-dir");
    assert_eq!(BATCH_PICK_OUTPUT_ID, "batch-pick-output");
    assert_eq!(BATCH_SUFFIX_INPUT_ID, "batch-suffix-input");
    assert_eq!(BATCH_START_ID, "batch-start");
    assert_eq!(BATCH_CANCEL_ID, "batch-cancel");
    assert_eq!(BATCH_CLOSE_ID, "batch-close");
    assert_eq!(BATCH_PROGRESS_ID, "batch-progress");
    assert_eq!(BATCH_RESULT_ID, "batch-result");
    assert_eq!(source_button_id(BatchSource::Current), "batch-source-current");
    assert_eq!(
        source_button_id(BatchSource::Recipe(RecipeId::Natural)),
        "batch-source-recipe-natural"
    );
    assert_eq!(
        source_button_id(BatchSource::Recipe(RecipeId::Studio)),
        "batch-source-recipe-studio"
    );
}

#[test]
fn batch_progress_text_formats_counts() {
    assert_eq!(progress_text(0, 3), "已处理 0 / 3");
    assert_eq!(progress_text(2, 5), "已处理 2 / 5");
    assert_eq!(progress_text(3, 3), "已处理 3 / 3");
}

#[test]
fn batch_report_text_formats_summary() {
    let ok_item = |name: &str| BatchItemResult {
        input: PathBuf::from(name),
        output: Some(PathBuf::from("out")),
        ok: true,
        error: None,
    };
    let fail_item = |name: &str| BatchItemResult {
        input: PathBuf::from(name),
        output: None,
        ok: false,
        error: Some("打开失败：坏文件".to_string()),
    };
    let done = BatchReport {
        total: 3,
        items: vec![ok_item("a.png"), ok_item("b.png"), fail_item("c.png")],
        canceled: false,
        error: None,
    };
    assert_eq!(report_text(&done), "完成：成功 2 张，失败 1 张");

    let canceled = BatchReport {
        total: 3,
        items: vec![ok_item("a.png"), fail_item("b.png")],
        canceled: true,
        error: None,
    };
    assert_eq!(report_text(&canceled), "已取消：成功 1 张，失败 1 张");

    let failed = BatchReport {
        total: 2,
        items: Vec::new(),
        canceled: false,
        error: Some("无法创建输出目录：denied".to_string()),
    };
    assert_eq!(report_text(&failed), "无法创建输出目录：denied");
}

#[test]
fn batch_dir_text_shows_path_or_placeholder() {
    assert_eq!(dir_text(None), "未选择");
    assert_eq!(dir_text(Some(Path::new("/tmp/in"))), "/tmp/in");
}

#[test]
fn batch_dialog_constants_match_design() {
    assert_eq!(BATCH_DIALOG_WIDTH, 520.0);
    assert_eq!(BATCH_DIALOG_MAX_HEIGHT, 560.0);
}

#[test]
fn batch_suffix_placeholder_matches_default() {
    assert_eq!(BATCH_SUFFIX_PLACEHOLDER, "_edited");
    assert_eq!(BATCH_SUFFIX_PLACEHOLDER, DEFAULT_SUFFIX);
}
