use std::sync::{Arc, Mutex};

use image::{Rgba, RgbaImage};
use rustps::engine::curve::Curve;
use rustps::engine::{EditSession, ImageDocument};
use rustps::mcp::{SharedSession, execute_tool};
use serde_json::{Value, json};

fn open_session() -> SharedSession {
    let mut image = RgbaImage::new(3, 2);
    image.put_pixel(0, 0, Rgba([40, 40, 40, 255]));
    image.put_pixel(1, 0, Rgba([128, 128, 128, 255]));
    image.put_pixel(2, 0, Rgba([200, 200, 200, 255]));
    image.put_pixel(0, 1, Rgba([20, 60, 100, 255]));
    image.put_pixel(1, 1, Rgba([150, 120, 90, 255]));
    image.put_pixel(2, 1, Rgba([255, 255, 255, 255]));
    let document = ImageDocument::new(image, "sample.png");
    Arc::new(Mutex::new(Some(EditSession::new(document))))
}

fn empty_session() -> SharedSession {
    Arc::new(Mutex::new(None))
}

fn assert_ok(value: &Value) {
    assert_eq!(value["ok"], true, "expected ok result: {value}");
}

fn error_text(value: &Value) -> String {
    assert_eq!(value["ok"], false, "expected error result: {value}");
    value["error"]
        .as_str()
        .unwrap_or_else(|| panic!("missing error string: {value}"))
        .to_string()
}

fn assert_close(value: &Value, expected: f64) {
    let actual = value
        .as_f64()
        .unwrap_or_else(|| panic!("not a number: {value}"));
    assert!(
        (actual - expected).abs() < 1e-4,
        "expected {expected}, got {actual}"
    );
}

fn state_params(session: &SharedSession) -> Value {
    let state = execute_tool(session, "get_image_state", &json!({}));
    assert_ok(&state);
    state["params"].clone()
}

#[test]
fn adjust_curve_sets_values_and_returns_before_after() {
    let session = open_session();
    let result = execute_tool(
        &session,
        "adjust_curve",
        &json!({"shadows": 96.0, "midtones": 160.0, "highlights": 200.0}),
    );
    assert_ok(&result);

    let before = &result["before"]["curve"];
    assert_close(&before["shadows"], 64.0);
    assert_close(&before["midtones"], 128.0);
    assert_close(&before["highlights"], 192.0);

    let after = &result["after"]["curve"];
    assert_close(&after["shadows"], 96.0);
    assert_close(&after["midtones"], 160.0);
    assert_close(&after["highlights"], 200.0);

    let params = state_params(&session);
    assert_eq!(params["curve"], result["after"]["curve"]);
}

#[test]
fn adjust_curve_rejects_invalid_ranges() {
    let session = open_session();

    let result = execute_tool(
        &session,
        "adjust_curve",
        &json!({"shadows": 300.0, "midtones": 128.0, "highlights": 192.0}),
    );
    let error = error_text(&result);
    assert!(error.starts_with("曲线调整失败："), "{error}");
    assert!(error.contains("暗部点"), "{error}");

    let result = execute_tool(
        &session,
        "adjust_curve",
        &json!({"shadows": 64.0, "midtones": 128.0, "highlights": -1.0}),
    );
    let error = error_text(&result);
    assert!(error.starts_with("曲线调整失败："), "{error}");
    assert!(error.contains("高光点"), "{error}");

    let params = state_params(&session);
    assert_close(&params["curve"]["shadows"], 64.0);
    assert_close(&params["curve"]["midtones"], 128.0);
    assert_close(&params["curve"]["highlights"], 192.0);
}

#[test]
fn adjust_curve_rejects_missing_fields() {
    let session = open_session();
    let result = execute_tool(&session, "adjust_curve", &json!({"shadows": 64.0}));
    let error = error_text(&result);
    assert!(error.starts_with("参数解析失败："), "{error}");
}

#[test]
fn adjust_curve_errors_when_no_image_open() {
    let session = empty_session();
    let result = execute_tool(
        &session,
        "adjust_curve",
        &json!({"shadows": 64.0, "midtones": 128.0, "highlights": 192.0}),
    );
    let error = error_text(&result);
    assert!(error.contains("尚未打开图片"), "{error}");
}

#[test]
fn get_image_state_includes_curve_and_curve_undoable() {
    let session = open_session();
    let result = execute_tool(
        &session,
        "adjust_curve",
        &json!({"shadows": 40.0, "midtones": 150.0, "highlights": 220.0}),
    );
    assert_ok(&result);

    let params = state_params(&session);
    let curve = &params["curve"];
    let object = curve
        .as_object()
        .unwrap_or_else(|| panic!("curve should be an object: {curve}"));
    assert!(object.contains_key("shadows"), "{curve}");
    assert!(object.contains_key("midtones"), "{curve}");
    assert!(object.contains_key("highlights"), "{curve}");
    assert_close(&curve["shadows"], 40.0);
    assert_close(&curve["midtones"], 150.0);
    assert_close(&curve["highlights"], 220.0);

    {
        let mut guard = session.lock().unwrap();
        let edit_session = guard.as_mut().expect("session open");
        assert!(edit_session.undo());
        assert_eq!(edit_session.params().curve, Curve::default());
    }
    let params = state_params(&session);
    assert_close(&params["curve"]["shadows"], 64.0);
    assert_close(&params["curve"]["midtones"], 128.0);
    assert_close(&params["curve"]["highlights"], 192.0);
}
