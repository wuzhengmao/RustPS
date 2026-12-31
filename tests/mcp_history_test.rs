use std::sync::{Arc, Mutex};

use image::{Rgba, RgbaImage};
use rustps::engine::{EditParams, EditSession, ImageDocument};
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

fn assert_ok(value: &Value) {
    assert_eq!(value["ok"], true, "expected ok result: {value}");
}

#[test]
fn mcp_edits_show_up_in_session_history() {
    let session = open_session();
    let exposure = execute_tool(&session, "adjust_exposure", &json!({"ev": 1.0}));
    assert_ok(&exposure);
    let filter = execute_tool(&session, "apply_filter", &json!({"preset": "black_white"}));
    assert_ok(&filter);

    let mut guard = session.lock().unwrap();
    let edit_session = guard.as_mut().expect("session open");
    let entries = edit_session.history_entries();
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0].label, "原始");
    let labels: Vec<&str> = entries.iter().map(|entry| entry.label.as_str()).collect();
    assert!(
        labels.contains(&"曝光 +1.00 EV"),
        "labels missing exposure entry: {labels:?}"
    );

    assert!(edit_session.jump_to(0));
    assert_eq!(edit_session.params(), EditParams::default());
}
