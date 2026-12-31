use std::sync::{Arc, Mutex};

use image::{Rgba, RgbaImage};
use rustps::engine::levels::Levels;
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
fn adjust_levels_sets_values_and_returns_before_after() {
    let session = open_session();
    let result = execute_tool(
        &session,
        "adjust_levels",
        &json!({"black_point": 30.0, "white_point": 220.0, "gamma": 1.2}),
    );
    assert_ok(&result);

    let before = &result["before"]["levels"];
    assert_close(&before["black_point"], 0.0);
    assert_close(&before["white_point"], 255.0);
    assert_close(&before["gamma"], 1.0);

    let after = &result["after"]["levels"];
    assert_close(&after["black_point"], 30.0);
    assert_close(&after["white_point"], 220.0);
    assert_close(&after["gamma"], 1.2);

    let params = state_params(&session);
    assert_eq!(params["levels"], result["after"]["levels"]);
}

#[test]
fn adjust_levels_rejects_invalid_ranges() {
    let session = open_session();

    let result = execute_tool(
        &session,
        "adjust_levels",
        &json!({"black_point": 300.0, "white_point": 400.0, "gamma": 1.0}),
    );
    let error = error_text(&result);
    assert!(error.starts_with("色阶调整失败："), "{error}");
    assert!(error.contains("黑场"), "{error}");

    let result = execute_tool(
        &session,
        "adjust_levels",
        &json!({"black_point": 100.0, "white_point": 50.0, "gamma": 1.0}),
    );
    let error = error_text(&result);
    assert!(error.starts_with("色阶调整失败："), "{error}");
    assert!(error.contains("白场必须大于黑场"), "{error}");

    let params = state_params(&session);
    assert_close(&params["levels"]["black_point"], 0.0);
    assert_close(&params["levels"]["white_point"], 255.0);
    assert_close(&params["levels"]["gamma"], 1.0);
}

#[test]
fn adjust_levels_rejects_missing_fields() {
    let session = open_session();
    let result = execute_tool(&session, "adjust_levels", &json!({"black_point": 10.0}));
    let error = error_text(&result);
    assert!(error.starts_with("参数解析失败："), "{error}");
}

#[test]
fn adjust_levels_errors_when_no_image_open() {
    let session = empty_session();
    let result = execute_tool(
        &session,
        "adjust_levels",
        &json!({"black_point": 10.0, "white_point": 250.0, "gamma": 1.0}),
    );
    let error = error_text(&result);
    assert!(error.contains("尚未打开图片"), "{error}");
}

#[test]
fn get_image_state_includes_levels_and_levels_undoable() {
    let session = open_session();
    let result = execute_tool(
        &session,
        "adjust_levels",
        &json!({"black_point": 40.0, "white_point": 210.0, "gamma": 1.5}),
    );
    assert_ok(&result);

    let params = state_params(&session);
    let levels = &params["levels"];
    let object = levels
        .as_object()
        .unwrap_or_else(|| panic!("levels should be an object: {levels}"));
    assert!(object.contains_key("black_point"), "{levels}");
    assert!(object.contains_key("white_point"), "{levels}");
    assert!(object.contains_key("gamma"), "{levels}");
    assert_close(&levels["black_point"], 40.0);
    assert_close(&levels["white_point"], 210.0);
    assert_close(&levels["gamma"], 1.5);

    {
        let mut guard = session.lock().unwrap();
        let edit_session = guard.as_mut().expect("session open");
        assert!(edit_session.undo());
        assert_eq!(edit_session.params().levels, Levels::default());
    }
    let params = state_params(&session);
    assert_close(&params["levels"]["black_point"], 0.0);
    assert_close(&params["levels"]["white_point"], 255.0);
    assert_close(&params["levels"]["gamma"], 1.0);
}
