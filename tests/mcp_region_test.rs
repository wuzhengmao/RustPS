use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use image::{Rgba, RgbaImage};
use rustps::mcp::{
    SharedSession, TOOL_NAMES, execute_tool, find_tool, llm_tools, tool_definitions,
};
use serde_json::{Value, json};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-mcp-region-{}-{tag}-{id}",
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

fn write_region_png(path: &Path) {
    let image = RgbaImage::from_pixel(8, 8, Rgba([128, 128, 128, 255]));
    image.save(path).expect("write png");
}

fn open_session(tag: &str) -> (TempDir, SharedSession) {
    let dir = TempDir::new(tag);
    let png = dir.path().join("photo.png");
    write_region_png(&png);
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
fn mcp_tools_list_contains_adjust_region() {
    assert!(TOOL_NAMES.contains(&"adjust_region"));
    assert_eq!(TOOL_NAMES.len(), 24);
    assert_eq!(tool_definitions().len(), TOOL_NAMES.len());
    assert_eq!(llm_tools().len(), TOOL_NAMES.len());

    let definition = find_tool("adjust_region").expect("find_tool 应找到 adjust_region");
    assert!(!definition.description.is_empty());
    let properties = definition.parameters["properties"]
        .as_object()
        .unwrap_or_else(|| panic!("schema properties missing: {}", definition.parameters));
    for field in [
        "index",
        "enabled",
        "shape",
        "x",
        "y",
        "width",
        "height",
        "feather",
        "exposure_ev",
        "temperature_k",
        "tint",
        "invert",
    ] {
        assert!(
            properties.contains_key(field),
            "schema 缺少字段 {field}: {}",
            definition.parameters
        );
    }
    let required = definition.parameters["required"]
        .as_array()
        .unwrap_or_else(|| panic!("schema required missing: {}", definition.parameters));
    for field in ["x", "y", "width", "height"] {
        assert!(
            required.iter().any(|value| value.as_str() == Some(field)),
            "schema required 缺少 {field}: {}",
            definition.parameters
        );
    }
}

#[test]
fn execute_adjust_region_returns_before_after() {
    let (_dir, session) = open_session("before-after");
    let result = execute_tool(
        &session,
        "adjust_region",
        &json!({
            "index": 0,
            "x": 1,
            "y": 1,
            "width": 3,
            "height": 3,
            "exposure_ev": 0.5,
        }),
    );
    assert_ok(&result);
    assert_eq!(result["before"]["regions"][0]["enabled"], false);
    let after = &result["after"]["regions"][0];
    assert_eq!(after["enabled"], true);
    assert_eq!(after["shape"], "rect");
    assert_eq!(after["x"], 1);
    assert_eq!(after["y"], 1);
    assert_eq!(after["width"], 3);
    assert_eq!(after["height"], 3);
    assert_close(&after["exposure_ev"], 0.5);
    assert_close(&after["temperature_k"], 6500.0);
    assert_close(&after["tint"], 0.0);
    assert_eq!(after["invert"], false);
    assert_eq!(result["after"], state_params(&session));
}

#[test]
fn execute_adjust_region_rejects_bad_shape_and_index() {
    let (_dir, session) = open_session("rejects");

    let bad_shape = execute_tool(
        &session,
        "adjust_region",
        &json!({
            "index": 0,
            "shape": "triangle",
            "x": 1,
            "y": 1,
            "width": 3,
            "height": 3,
        }),
    );
    assert!(error_text(&bad_shape).contains("未知区域形状"));

    let bad_index = execute_tool(
        &session,
        "adjust_region",
        &json!({
            "index": 9,
            "x": 1,
            "y": 1,
            "width": 3,
            "height": 3,
        }),
    );
    assert!(error_text(&bad_index).contains("区域层索引超出范围"));

    let out_of_bounds = execute_tool(
        &session,
        "adjust_region",
        &json!({
            "index": 0,
            "x": 7,
            "y": 1,
            "width": 3,
            "height": 3,
        }),
    );
    assert!(error_text(&out_of_bounds).contains("区域超出图像范围"));
}

#[test]
fn execute_adjust_region_requires_open_image() {
    let session = empty_session();
    let result = execute_tool(
        &session,
        "adjust_region",
        &json!({"x": 0, "y": 0, "width": 2, "height": 2}),
    );
    assert_eq!(result["ok"], false);
    assert_eq!(result["error"], "尚未打开图片，请先调用 open_image");
}

#[test]
fn get_image_state_reports_region_params() {
    let (_dir, session) = open_session("state");
    let result = execute_tool(
        &session,
        "adjust_region",
        &json!({
            "index": 0,
            "shape": "ellipse",
            "x": 2,
            "y": 3,
            "width": 4,
            "height": 5,
            "feather": 6.0,
            "exposure_ev": -1.25,
            "temperature_k": 4500.0,
            "tint": 0.4,
            "invert": true,
        }),
    );
    assert_ok(&result);
    let params = state_params(&session);
    let regions = params["regions"]
        .as_array()
        .unwrap_or_else(|| panic!("regions 应为数组: {params}"));
    assert_eq!(regions.len(), 4);
    let layer = &regions[0];
    assert_eq!(layer["enabled"], true);
    assert_eq!(layer["shape"], "ellipse");
    assert_eq!(layer["x"], 2);
    assert_eq!(layer["y"], 3);
    assert_eq!(layer["width"], 4);
    assert_eq!(layer["height"], 5);
    assert_close(&layer["feather"], 6.0);
    assert_close(&layer["exposure_ev"], -1.25);
    assert_close(&layer["temperature_k"], 4500.0);
    assert_close(&layer["tint"], 0.4);
    assert_eq!(layer["invert"], true);
    assert_eq!(regions[1]["enabled"], false);
}
