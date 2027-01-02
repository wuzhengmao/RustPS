use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use image::{Rgba, RgbaImage};
use rustps::mcp::tools::TOOL_ADJUST_BEAUTY;
use rustps::mcp::{SharedSession, TOOL_NAMES, execute_tool, find_tool, llm_tools, tool_definitions};
use serde_json::{Value, json};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-mcp-beauty-{}-{tag}-{id}",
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
fn mcp_tools_list_contains_adjust_beauty() {
    assert_eq!(TOOL_ADJUST_BEAUTY, "adjust_beauty");
    assert_eq!(TOOL_NAMES.len(), 24);
    assert_eq!(TOOL_NAMES[TOOL_NAMES.len() - 2], "apply_recipe");
    assert_eq!(TOOL_NAMES[TOOL_NAMES.len() - 3], "adjust_background_blur");
    assert_eq!(TOOL_NAMES[TOOL_NAMES.len() - 4], "adjust_makeup");
    assert_eq!(TOOL_NAMES[TOOL_NAMES.len() - 5], "adjust_body");
    assert_eq!(TOOL_NAMES[TOOL_NAMES.len() - 6], "adjust_face_shape");
    assert_eq!(TOOL_NAMES[TOOL_NAMES.len() - 7], "adjust_beauty");
    assert_eq!(TOOL_NAMES[TOOL_NAMES.len() - 8], "detect_faces");
    assert!(TOOL_NAMES.contains(&"adjust_beauty"));
    assert_eq!(tool_definitions().len(), TOOL_NAMES.len());
    assert_eq!(llm_tools().len(), TOOL_NAMES.len());

    let definition = find_tool("adjust_beauty").expect("应找到 adjust_beauty 工具定义");
    assert!(!definition.description.is_empty());
    assert!(
        definition.description.contains("磨皮")
            && definition.description.contains("美白")
            && definition.description.contains("祛斑"),
        "description 应说明磨皮/美白/祛斑: {}",
        definition.description
    );
    assert!(
        definition.description.contains("肤色"),
        "description 应说明肤色: {}",
        definition.description
    );
    let properties = definition.parameters["properties"]
        .as_object()
        .unwrap_or_else(|| panic!("schema properties missing: {}", definition.parameters));
    let required = definition.parameters["required"]
        .as_array()
        .unwrap_or_else(|| panic!("schema required missing: {}", definition.parameters));
    for field in [
        "smooth",
        "whiten",
        "tone",
        "blemish",
        "dark_circles",
        "nasolabial",
        "neck_lines",
        "even_tone",
        "oil_control",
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
fn execute_adjust_beauty_returns_before_after() {
    let (_dir, session) = open_session("before-after");
    let result = execute_tool(
        &session,
        "adjust_beauty",
        &json!({"smooth": 0.5, "whiten": 0.3, "tone": 0.1, "blemish": 0.4, "dark_circles": 0.0, "nasolabial": 0.0, "neck_lines": 0.0, "even_tone": 0.0, "oil_control": 0.0}),
    );
    assert_ok(&result);
    assert_close(&result["before"]["beauty"]["smooth"], 0.0);
    assert_close(&result["before"]["beauty"]["whiten"], 0.0);
    assert_close(&result["before"]["beauty"]["tone"], 0.0);
    assert_close(&result["before"]["beauty"]["blemish"], 0.0);
    assert_close(&result["after"]["beauty"]["smooth"], 0.5);
    assert_close(&result["after"]["beauty"]["whiten"], 0.3);
    assert_close(&result["after"]["beauty"]["tone"], 0.1);
    assert_close(&result["after"]["beauty"]["blemish"], 0.4);

    let state = state_params(&session);
    assert_close(&state["beauty"]["smooth"], 0.5);
    assert_close(&state["beauty"]["whiten"], 0.3);
    assert_close(&state["beauty"]["tone"], 0.1);
    assert_close(&state["beauty"]["blemish"], 0.4);

    let rendered = {
        let guard = session.lock().unwrap();
        let edit_session = guard.as_ref().expect("session open");
        edit_session.render()
    };
    assert_eq!(rendered.dimensions(), (8, 8));
    assert_ne!(
        rendered.pixels.get_pixel(0, 0).0,
        [210, 160, 140, 255],
        "美颜后皮肤像素应发生变化"
    );
}

#[test]
fn execute_adjust_beauty_rejects_out_of_range() {
    let (_dir, session) = open_session("reject-range");
    let before = state_params(&session);

    let result = execute_tool(
        &session,
        "adjust_beauty",
        &json!({"smooth": 1.5, "whiten": 0.0, "tone": 0.0, "blemish": 0.0, "dark_circles": 0.0, "nasolabial": 0.0, "neck_lines": 0.0, "even_tone": 0.0, "oil_control": 0.0}),
    );
    let error = error_text(&result);
    assert!(error.starts_with("美颜调整失败："), "{error}");
    assert!(error.contains("磨皮强度 1.5 超出允许范围 [0, 1]"), "{error}");
    assert_eq!(state_params(&session), before);

    let tone_result = execute_tool(
        &session,
        "adjust_beauty",
        &json!({"smooth": 0.0, "whiten": 0.0, "tone": 2.0, "blemish": 0.0, "dark_circles": 0.0, "nasolabial": 0.0, "neck_lines": 0.0, "even_tone": 0.0, "oil_control": 0.0}),
    );
    let tone_error = error_text(&tone_result);
    assert!(tone_error.starts_with("美颜调整失败："), "{tone_error}");
    assert!(tone_error.contains("肤色 2 超出允许范围 [-1, 1]"), "{tone_error}");
    assert_eq!(state_params(&session), before);
    assert_close(&state_params(&session)["beauty"]["smooth"], 0.0);
}

#[test]
fn execute_adjust_beauty_rejects_missing_fields() {
    let (_dir, session) = open_session("missing-fields");
    let before = state_params(&session);
    let result = execute_tool(
        &session,
        "adjust_beauty",
        &json!({"smooth": 0.5, "whiten": 0.3, "tone": 0.1}),
    );
    let error = error_text(&result);
    assert!(error.contains("参数解析失败"), "{error}");
    assert_eq!(state_params(&session), before);
}

#[test]
fn execute_adjust_beauty_requires_open_image() {
    let session = empty_session();
    let result = execute_tool(
        &session,
        "adjust_beauty",
        &json!({"smooth": 0.5, "whiten": 0.3, "tone": 0.1, "blemish": 0.4, "dark_circles": 0.0, "nasolabial": 0.0, "neck_lines": 0.0, "even_tone": 0.0, "oil_control": 0.0}),
    );
    assert_eq!(
        error_text(&result),
        "尚未打开图片，请先调用 open_image"
    );
}
