use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use image::{Rgba, RgbaImage};
use rustps::mcp::tools::TOOL_ADJUST_MAKEUP;
use rustps::mcp::{SharedSession, TOOL_NAMES, execute_tool, find_tool, llm_tools, tool_definitions};
use serde_json::{Value, json};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-mcp-makeup-{}-{tag}-{id}",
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

fn write_skin_png(path: &Path) {
    let image = RgbaImage::from_pixel(8, 8, Rgba([210, 160, 140, 255]));
    image.save(path).expect("write png");
}

fn open_session(tag: &str) -> (TempDir, SharedSession) {
    let dir = TempDir::new(tag);
    let png = dir.path().join("photo.png");
    write_skin_png(&png);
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
        (actual - expected).abs() < 1e-5,
        "expected {expected}, got {actual}"
    );
}

fn state_params(session: &SharedSession) -> Value {
    let state = execute_tool(session, "get_image_state", &json!({}));
    assert_ok(&state);
    state["params"].clone()
}

#[test]
fn mcp_tools_list_contains_adjust_makeup() {
    assert_eq!(TOOL_ADJUST_MAKEUP, "adjust_makeup");
    assert!(TOOL_NAMES.contains(&"adjust_makeup"));
    assert_eq!(TOOL_NAMES.len(), 23);
    assert_eq!(TOOL_NAMES[TOOL_NAMES.len() - 1], "apply_recipe");
    assert_eq!(TOOL_NAMES[TOOL_NAMES.len() - 3], "adjust_makeup");
    assert_eq!(TOOL_NAMES[TOOL_NAMES.len() - 2], "adjust_background_blur");
    assert_eq!(tool_definitions().len(), TOOL_NAMES.len());
    assert_eq!(llm_tools().len(), TOOL_NAMES.len());

    let definition = find_tool("adjust_makeup").expect("应找到 adjust_makeup 工具定义");
    assert!(!definition.description.is_empty());
    assert!(
        definition.description.contains("口红")
            && definition.description.contains("腮红")
            && definition.description.contains("眼影")
            && definition.description.contains("修容")
            && definition.description.contains("高光")
            && definition.description.contains("双眼皮")
            && definition.description.contains("眉毛")
            && definition.description.contains("鼻影")
            && definition.description.contains("发际线阴影")
            && definition.description.contains("美瞳"),
        "description 应说明十个参数: {}",
        definition.description
    );
    let properties = definition.parameters["properties"]
        .as_object()
        .unwrap_or_else(|| panic!("schema properties missing: {}", definition.parameters));
    let required = definition.parameters["required"]
        .as_array()
        .unwrap_or_else(|| panic!("schema required missing: {}", definition.parameters));
    for field in [
        "lipstick",
        "blush",
        "eyeshadow",
        "contour",
        "highlight",
        "double_eyelid",
        "brows",
        "nose_shadow",
        "hairline_shadow",
        "contacts",
    ] {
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
fn execute_adjust_makeup_returns_before_after() {
    let (_dir, session) = open_session("before-after");
    let result = execute_tool(
        &session,
        "adjust_makeup",
        &json!({
            "lipstick": 0.5,
            "blush": 0.4,
            "eyeshadow": 0.3,
            "contour": 0.2,
            "highlight": 0.1,
            "double_eyelid": 0.15,
            "brows": 0.25,
            "nose_shadow": 0.35,
            "hairline_shadow": 0.45,
            "contacts": 0.55
        }),
    );
    assert_ok(&result);
    for field in [
        "lipstick",
        "blush",
        "eyeshadow",
        "contour",
        "highlight",
        "double_eyelid",
        "brows",
        "nose_shadow",
        "hairline_shadow",
        "contacts",
    ] {
        assert_close(&result["before"]["makeup"][field], 0.0);
    }
    assert_close(&result["after"]["makeup"]["lipstick"], 0.5);
    assert_close(&result["after"]["makeup"]["blush"], 0.4);
    assert_close(&result["after"]["makeup"]["eyeshadow"], 0.3);
    assert_close(&result["after"]["makeup"]["contour"], 0.2);
    assert_close(&result["after"]["makeup"]["highlight"], 0.1);
    assert_close(&result["after"]["makeup"]["double_eyelid"], 0.15);
    assert_close(&result["after"]["makeup"]["brows"], 0.25);
    assert_close(&result["after"]["makeup"]["nose_shadow"], 0.35);
    assert_close(&result["after"]["makeup"]["hairline_shadow"], 0.45);
    assert_close(&result["after"]["makeup"]["contacts"], 0.55);
}

#[test]
fn execute_adjust_makeup_rejects_invalid_params() {
    let (_dir, session) = open_session("reject-range");
    let before = state_params(&session);

    let result = execute_tool(
        &session,
        "adjust_makeup",
        &json!({
            "lipstick": 1.5,
            "blush": 0.0,
            "eyeshadow": 0.0,
            "contour": 0.0,
            "highlight": 0.0,
            "double_eyelid": 0.0,
            "brows": 0.0,
            "nose_shadow": 0.0,
            "hairline_shadow": 0.0,
            "contacts": 0.0
        }),
    );
    let error = error_text(&result);
    assert!(error.contains("妆容调整失败"), "{error}");
    assert!(error.contains("口红强度"), "{error}");

    let after = state_params(&session);
    assert_eq!(after, before);
    for field in [
        "lipstick",
        "blush",
        "eyeshadow",
        "contour",
        "highlight",
        "double_eyelid",
        "brows",
        "nose_shadow",
        "hairline_shadow",
        "contacts",
    ] {
        assert_close(&after["makeup"][field], 0.0);
    }

    let missing = execute_tool(&session, "adjust_makeup", &json!({"lipstick": 0.5}));
    let error = error_text(&missing);
    assert!(error.contains("参数解析失败"), "{error}");
    assert_eq!(state_params(&session), before);
}

#[test]
fn execute_adjust_makeup_reads_state() {
    let (_dir, session) = open_session("state");
    let result = execute_tool(
        &session,
        "adjust_makeup",
        &json!({
            "lipstick": 0.2,
            "blush": 0.3,
            "eyeshadow": 0.4,
            "contour": 0.5,
            "highlight": 0.6,
            "double_eyelid": 0.7,
            "brows": 0.8,
            "nose_shadow": 0.9,
            "hairline_shadow": 1.0,
            "contacts": 0.65
        }),
    );
    assert_ok(&result);
    let state = state_params(&session);
    assert_close(&state["makeup"]["lipstick"], 0.2);
    assert_close(&state["makeup"]["blush"], 0.3);
    assert_close(&state["makeup"]["eyeshadow"], 0.4);
    assert_close(&state["makeup"]["contour"], 0.5);
    assert_close(&state["makeup"]["highlight"], 0.6);
    assert_close(&state["makeup"]["double_eyelid"], 0.7);
    assert_close(&state["makeup"]["brows"], 0.8);
    assert_close(&state["makeup"]["nose_shadow"], 0.9);
    assert_close(&state["makeup"]["hairline_shadow"], 1.0);
    assert_close(&state["makeup"]["contacts"], 0.65);
}

#[test]
fn execute_adjust_makeup_requires_open_image() {
    let session = empty_session();
    let result = execute_tool(
        &session,
        "adjust_makeup",
        &json!({
            "lipstick": 0.5,
            "blush": 0.4,
            "eyeshadow": 0.3,
            "contour": 0.2,
            "highlight": 0.1,
            "double_eyelid": 0.15,
            "brows": 0.25,
            "nose_shadow": 0.35,
            "hairline_shadow": 0.45,
            "contacts": 0.55
        }),
    );
    let error = error_text(&result);
    assert!(error.contains("尚未打开图片"), "{error}");
}
