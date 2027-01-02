use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use image::{Rgba, RgbaImage};
use rustps::mcp::tools::TOOL_ADJUST_FACE_SHAPE;
use rustps::mcp::{SharedSession, TOOL_NAMES, execute_tool, find_tool, llm_tools, tool_definitions};
use serde_json::{Value, json};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-mcp-face-shape-{}-{tag}-{id}",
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

fn write_sample_png(path: &Path) {
    let image = RgbaImage::from_pixel(8, 8, Rgba([210, 160, 140, 255]));
    image.save(path).expect("write png");
}

fn open_session(tag: &str) -> (TempDir, SharedSession) {
    let dir = TempDir::new(tag);
    let png = dir.path().join("photo.png");
    write_sample_png(&png);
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
fn mcp_tools_list_contains_adjust_face_shape() {
    assert_eq!(TOOL_ADJUST_FACE_SHAPE, "adjust_face_shape");
    assert!(TOOL_NAMES.contains(&"adjust_face_shape"));
    assert_eq!(TOOL_NAMES.len(), 23);
    assert_eq!(TOOL_NAMES[18], "adjust_face_shape");
    assert_eq!(tool_definitions().len(), TOOL_NAMES.len());
    assert_eq!(llm_tools().len(), TOOL_NAMES.len());

    let definition = find_tool("adjust_face_shape").expect("应找到 adjust_face_shape 工具定义");
    assert!(!definition.description.is_empty());
    let properties = definition.parameters["properties"]
        .as_object()
        .unwrap_or_else(|| panic!("schema properties missing: {}", definition.parameters));
    let required = definition.parameters["required"]
        .as_array()
        .unwrap_or_else(|| panic!("schema required missing: {}", definition.parameters));
    for field in [
        "slim_face",
        "big_eyes",
        "slim_nose",
        "chin",
        "cheekbones",
        "philtrum",
        "jawline",
        "brows",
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
fn execute_adjust_face_shape_returns_before_after() {
    let (_dir, session) = open_session("before-after");
    let result = execute_tool(
        &session,
        "adjust_face_shape",
        &json!({
            "slim_face": 0.4,
            "big_eyes": 0.3,
            "slim_nose": 0.2,
            "chin": -0.25,
            "cheekbones": 0.35,
            "philtrum": -0.45,
            "jawline": 0.55,
            "brows": 0.15,
            "eye_spacing": 0.0,
            "inner_corner": 0.0,
            "outer_corner": 0.0,
            "lower_lid": 0.0,
            "aegyo_sal": 0.0,
            "eye_bags": 0.0,
            "nose_width": 0.0,
            "nose_length": 0.0,
            "mouth_corner": 0.0,
            "lips": 0.0,
            "forehead_height": 0.0,
            "hairline": 0.0,
            "temples": 0.0,
            "crown": 0.0,
        }),
    );
    assert_ok(&result);
    for field in [
        "slim_face",
        "big_eyes",
        "slim_nose",
        "chin",
        "cheekbones",
        "philtrum",
        "jawline",
        "brows",
    ] {
        assert_close(&result["before"]["face_shape"][field], 0.0);
    }
    assert_close(&result["after"]["face_shape"]["slim_face"], 0.4);
    assert_close(&result["after"]["face_shape"]["big_eyes"], 0.3);
    assert_close(&result["after"]["face_shape"]["slim_nose"], 0.2);
    assert_close(&result["after"]["face_shape"]["chin"], -0.25);
    assert_close(&result["after"]["face_shape"]["cheekbones"], 0.35);
    assert_close(&result["after"]["face_shape"]["philtrum"], -0.45);
    assert_close(&result["after"]["face_shape"]["jawline"], 0.55);
    assert_close(&result["after"]["face_shape"]["brows"], 0.15);

    let state = state_params(&session);
    assert_close(&state["face_shape"]["slim_face"], 0.4);
    assert_close(&state["face_shape"]["big_eyes"], 0.3);
    assert_close(&state["face_shape"]["slim_nose"], 0.2);
    assert_close(&state["face_shape"]["chin"], -0.25);
    assert_close(&state["face_shape"]["cheekbones"], 0.35);
    assert_close(&state["face_shape"]["philtrum"], -0.45);
    assert_close(&state["face_shape"]["jawline"], 0.55);
    assert_close(&state["face_shape"]["brows"], 0.15);
}

#[test]
fn execute_adjust_face_shape_rejects_out_of_range() {
    let (_dir, session) = open_session("reject-range");
    let before = state_params(&session);

    let result = execute_tool(
        &session,
        "adjust_face_shape",
        &json!({
            "slim_face": 1.5,
            "big_eyes": 0.0,
            "slim_nose": 0.0,
            "chin": 0.0,
            "cheekbones": 0.0,
            "philtrum": 0.0,
            "jawline": 0.0,
            "brows": 0.0,
            "eye_spacing": 0.0,
            "inner_corner": 0.0,
            "outer_corner": 0.0,
            "lower_lid": 0.0,
            "aegyo_sal": 0.0,
            "eye_bags": 0.0,
            "nose_width": 0.0,
            "nose_length": 0.0,
            "mouth_corner": 0.0,
            "lips": 0.0,
            "forehead_height": 0.0,
            "hairline": 0.0,
            "temples": 0.0,
            "crown": 0.0,
        }),
    );
    let error = error_text(&result);
    assert!(error.contains("脸型调整失败"), "{error}");
    assert!(error.contains("瘦脸强度"), "{error}");

    let after = state_params(&session);
    assert_eq!(after, before);
    for field in [
        "slim_face",
        "big_eyes",
        "slim_nose",
        "chin",
        "cheekbones",
        "philtrum",
        "jawline",
        "brows",
    ] {
        assert_close(&after["face_shape"][field], 0.0);
    }
}

#[test]
fn execute_adjust_face_shape_rejects_missing_fields() {
    let (_dir, session) = open_session("missing-fields");
    let before = state_params(&session);
    let result = execute_tool(&session, "adjust_face_shape", &json!({"slim_face": 0.5}));
    let error = error_text(&result);
    assert!(error.contains("参数解析失败"), "{error}");
    assert_eq!(state_params(&session), before);
}

#[test]
fn execute_adjust_face_shape_requires_open_image() {
    let session = empty_session();
    let result = execute_tool(
        &session,
        "adjust_face_shape",
        &json!({
            "slim_face": 0.4,
            "big_eyes": 0.3,
            "slim_nose": 0.2,
            "chin": -0.25,
            "cheekbones": 0.2,
            "philtrum": 0.1,
            "jawline": 0.3,
            "brows": -0.1,
            "eye_spacing": 0.0,
            "inner_corner": 0.0,
            "outer_corner": 0.0,
            "lower_lid": 0.0,
            "aegyo_sal": 0.0,
            "eye_bags": 0.0,
            "nose_width": 0.0,
            "nose_length": 0.0,
            "mouth_corner": 0.0,
            "lips": 0.0,
            "forehead_height": 0.0,
            "hairline": 0.0,
            "temples": 0.0,
            "crown": 0.0,
        }),
    );
    let error = error_text(&result);
    assert!(error.contains("尚未打开图片"), "{error}");
}
