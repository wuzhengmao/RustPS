use rustps::llm::ExecutedStep;
use serde_json::json;

#[test]
fn executed_step_summary_success_sorted_args() {
    let step = ExecutedStep {
        tool: "adjust_white_balance".to_string(),
        arguments: json!({ "tint": 0.0, "temperature_k": 7000.0 }),
        ok: true,
        error: None,
    };
    assert_eq!(
        step.summary(),
        "adjust_white_balance(temperature_k=7000.0, tint=0.0) · 成功"
    );
}

#[test]
fn executed_step_summary_no_args() {
    let step = ExecutedStep {
        tool: "get_image_state".to_string(),
        arguments: json!({}),
        ok: true,
        error: None,
    };
    assert_eq!(step.summary(), "get_image_state() · 成功");
}

#[test]
fn executed_step_summary_failure_with_error() {
    let step = ExecutedStep {
        tool: "adjust_exposure".to_string(),
        arguments: json!({ "ev": 1.0 }),
        ok: false,
        error: Some("曝光值超出范围".to_string()),
    };
    assert_eq!(
        step.summary(),
        "adjust_exposure(ev=1.0) · 失败：曝光值超出范围"
    );
}

#[test]
fn executed_step_summary_failure_without_error() {
    let step = ExecutedStep {
        tool: "rotate".to_string(),
        arguments: json!({}),
        ok: false,
        error: None,
    };
    let summary = step.summary();
    assert!(summary.ends_with(" · 失败："), "{summary}");
    assert_eq!(summary, "rotate() · 失败：");
}
