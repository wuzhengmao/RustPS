use std::sync::{Arc, Mutex};

use image::{Rgba, RgbaImage};
use rustps::engine::detail::Detail;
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
fn adjust_detail_sets_values_and_returns_before_after() {
    let session = open_session();
    let result = execute_tool(
        &session,
        "adjust_detail",
        &json!({"sharpen_amount": 1.5, "denoise_strength": 0.25}),
    );
    assert_ok(&result);

    let before = &result["before"]["detail"];
    assert_close(&before["sharpen_amount"], 0.0);
    assert_close(&before["denoise_strength"], 0.0);

    let after = &result["after"]["detail"];
    assert_close(&after["sharpen_amount"], 1.5);
    assert_close(&after["denoise_strength"], 0.25);

    let params = state_params(&session);
    assert_eq!(params["detail"], result["after"]["detail"]);
}

#[test]
fn adjust_detail_rejects_invalid_ranges() {
    let session = open_session();

    let result = execute_tool(
        &session,
        "adjust_detail",
        &json!({"sharpen_amount": 4.0, "denoise_strength": 0.5}),
    );
    let error = error_text(&result);
    assert!(error.starts_with("细节调整失败："), "{error}");
    assert!(error.contains("锐化"), "{error}");

    let result = execute_tool(
        &session,
        "adjust_detail",
        &json!({"sharpen_amount": 0.0, "denoise_strength": 1.5}),
    );
    let error = error_text(&result);
    assert!(error.starts_with("细节调整失败："), "{error}");
    assert!(error.contains("降噪"), "{error}");

    let params = state_params(&session);
    assert_close(&params["detail"]["sharpen_amount"], 0.0);
    assert_close(&params["detail"]["denoise_strength"], 0.0);
}

#[test]
fn adjust_detail_rejects_missing_fields() {
    let session = open_session();
    let result = execute_tool(
        &session,
        "adjust_detail",
        &json!({"sharpen_amount": 1.0}),
    );
    let error = error_text(&result);
    assert!(error.starts_with("参数解析失败："), "{error}");
}

#[test]
fn adjust_detail_errors_when_no_image_open() {
    let session = empty_session();
    let result = execute_tool(
        &session,
        "adjust_detail",
        &json!({"sharpen_amount": 1.0, "denoise_strength": 0.5}),
    );
    let error = error_text(&result);
    assert!(error.contains("尚未打开图片"), "{error}");
}

#[test]
fn get_image_state_includes_detail_and_detail_undoable() {
    let session = open_session();
    let result = execute_tool(
        &session,
        "adjust_detail",
        &json!({"sharpen_amount": 2.0, "denoise_strength": 0.5}),
    );
    assert_ok(&result);

    let params = state_params(&session);
    let detail = &params["detail"];
    let object = detail
        .as_object()
        .unwrap_or_else(|| panic!("detail should be an object: {detail}"));
    assert!(object.contains_key("sharpen_amount"), "{detail}");
    assert!(object.contains_key("denoise_strength"), "{detail}");
    assert_close(&detail["sharpen_amount"], 2.0);
    assert_close(&detail["denoise_strength"], 0.5);

    {
        let mut guard = session.lock().unwrap();
        let edit_session = guard.as_mut().expect("session open");
        assert!(edit_session.undo());
        assert_eq!(edit_session.params().detail, Detail::default());
    }
    let params = state_params(&session);
    assert_close(&params["detail"]["sharpen_amount"], 0.0);
    assert_close(&params["detail"]["denoise_strength"], 0.0);
}
