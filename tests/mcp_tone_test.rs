use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use image::{Rgba, RgbaImage};
use rustps::mcp::{SharedSession, TOOL_NAMES, execute_tool, llm_tools, tool_definitions};
use serde_json::{Value, json};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-mcp-tone-{}-{tag}-{id}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn empty_session() -> SharedSession {
    Arc::new(Mutex::new(None))
}

fn write_tone_png(path: &Path) {
    let mut image = RgbaImage::from_pixel(8, 8, Rgba([20, 20, 20, 255]));
    image.put_pixel(4, 4, Rgba([230, 230, 230, 255]));
    image.save(path).expect("write png");
}

fn open_session(tag: &str) -> (TempDir, SharedSession) {
    let dir = TempDir::new(tag);
    let png = dir.path().join("photo.png");
    write_tone_png(&png);
    let session = empty_session();
    let opened = execute_tool(
        &session,
        "open_image",
        &json!({"path": png.to_string_lossy()}),
    );
    assert_eq!(opened["ok"], true, "open_image failed: {opened}");
    (dir, session)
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
fn mcp_tools_list_contains_adjust_tone_mapping() {
    assert!(TOOL_NAMES.contains(&"adjust_tone_mapping"));
    assert_eq!(TOOL_NAMES.len(), 19);
    assert_eq!(tool_definitions().len(), TOOL_NAMES.len());
    assert_eq!(llm_tools().len(), TOOL_NAMES.len());

    let definition = tool_definitions()
        .iter()
        .find(|definition| definition.name == "adjust_tone_mapping")
        .expect("tool_definitions 应包含 adjust_tone_mapping");
    assert!(!definition.description.is_empty());
    assert!(
        definition.description.contains("-1–1"),
        "description 应说明范围 -1–1: {}",
        definition.description
    );
    let properties = definition.parameters["properties"]
        .as_object()
        .unwrap_or_else(|| panic!("schema properties missing: {}", definition.parameters));
    let required = definition.parameters["required"]
        .as_array()
        .unwrap_or_else(|| panic!("schema required missing: {}", definition.parameters));
    for field in ["shadows", "highlights"] {
        assert!(
            properties.contains_key(field),
            "schema 缺少字段 {field}: {}",
            definition.parameters
        );
        assert!(
            required.iter().any(|value| value.as_str() == Some(field)),
            "schema required 缺少 {field}: {}",
            definition.parameters
        );
    }
}

#[test]
fn execute_adjust_tone_mapping_returns_before_after() {
    let (_dir, session) = open_session("before-after");
    let result = execute_tool(
        &session,
        "adjust_tone_mapping",
        &json!({"shadows": 0.5, "highlights": -0.5}),
    );
    assert_ok(&result);
    assert_close(&result["before"]["tone"]["shadows"], 0.0);
    assert_close(&result["before"]["tone"]["highlights"], 0.0);
    assert_close(&result["after"]["tone"]["shadows"], 0.5);
    assert_close(&result["after"]["tone"]["highlights"], -0.5);

    let rendered = {
        let guard = session.lock().unwrap();
        let edit_session = guard.as_ref().expect("session open");
        edit_session.render()
    };
    assert_eq!(rendered.dimensions(), (8, 8));
    assert!(
        rendered.pixels.get_pixel(0, 0)[0] > 20,
        "阴影提亮后暗像素应变亮"
    );
}

#[test]
fn execute_adjust_tone_mapping_rejects_out_of_range() {
    let (_dir, session) = open_session("reject-range");
    let before = state_params(&session);
    let result = execute_tool(
        &session,
        "adjust_tone_mapping",
        &json!({"shadows": 2.0, "highlights": 0.0}),
    );
    let error = error_text(&result);
    assert!(error.starts_with("影调调整失败："), "{error}");
    assert!(error.contains("阴影"), "{error}");
    let after = state_params(&session);
    assert_eq!(after, before);
    assert_close(&after["tone"]["shadows"], 0.0);
    assert_close(&after["tone"]["highlights"], 0.0);

    let highlights_result = execute_tool(
        &session,
        "adjust_tone_mapping",
        &json!({"shadows": 0.0, "highlights": -1.5}),
    );
    let highlights_error = error_text(&highlights_result);
    assert!(highlights_error.starts_with("影调调整失败："), "{highlights_error}");
    assert_eq!(state_params(&session), before);
}

#[test]
fn execute_adjust_tone_mapping_requires_open_image() {
    let session = empty_session();
    let result = execute_tool(
        &session,
        "adjust_tone_mapping",
        &json!({"shadows": 0.5, "highlights": -0.5}),
    );
    let error = error_text(&result);
    assert!(error.contains("尚未打开图片"), "{error}");
}

#[test]
fn get_image_state_reports_tone_params() {
    let (_dir, session) = open_session("state");
    assert_ok(&execute_tool(
        &session,
        "adjust_tone_mapping",
        &json!({"shadows": 0.25, "highlights": -0.75}),
    ));
    let params = state_params(&session);
    let tone = &params["tone"];
    let object = tone
        .as_object()
        .unwrap_or_else(|| panic!("tone should be an object: {tone}"));
    assert!(object.contains_key("shadows"), "{tone}");
    assert!(object.contains_key("highlights"), "{tone}");
    assert_close(&tone["shadows"], 0.25);
    assert_close(&tone["highlights"], -0.75);
}
