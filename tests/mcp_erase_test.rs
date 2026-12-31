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
            "rustps-mcp-erase-{}-{tag}-{id}",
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

fn write_erase_png(path: &Path) {
    let mut image = RgbaImage::from_pixel(6, 6, Rgba([200, 100, 50, 255]));
    for y in 1..3 {
        for x in 1..3 {
            image.put_pixel(x, y, Rgba([0, 0, 0, 255]));
        }
    }
    image.save(path).expect("write png");
}

fn open_session(tag: &str) -> (TempDir, SharedSession) {
    let dir = TempDir::new(tag);
    let png = dir.path().join("photo.png");
    write_erase_png(&png);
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

fn state_params(session: &SharedSession) -> Value {
    let state = execute_tool(session, "get_image_state", &json!({}));
    assert_ok(&state);
    state["params"].clone()
}

#[test]
fn erase_region_tool_in_tool_list() {
    assert!(TOOL_NAMES.contains(&"erase_region"));
    assert_eq!(TOOL_NAMES.len(), 16);
    assert_eq!(tool_definitions().len(), TOOL_NAMES.len());
    assert_eq!(llm_tools().len(), TOOL_NAMES.len());

    let definition = find_tool("erase_region").expect("find_tool 应找到 erase_region");
    let properties = definition.parameters["properties"]
        .as_object()
        .unwrap_or_else(|| panic!("schema properties missing: {}", definition.parameters));
    let required = definition.parameters["required"]
        .as_array()
        .unwrap_or_else(|| panic!("schema required missing: {}", definition.parameters));
    for field in ["x", "y", "width", "height"] {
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
fn execute_erase_region_returns_before_after() {
    let (_dir, session) = open_session("before-after");
    let result = execute_tool(
        &session,
        "erase_region",
        &json!({"x": 1, "y": 1, "width": 2, "height": 2}),
    );
    assert_ok(&result);
    assert_eq!(result["before"]["erase"], Value::Null);
    assert_eq!(
        result["after"]["erase"],
        json!({"x": 1, "y": 1, "width": 2, "height": 2})
    );
    let params = state_params(&session);
    assert_eq!(
        params["erase"],
        json!({"x": 1, "y": 1, "width": 2, "height": 2})
    );
}

#[test]
fn execute_erase_region_rejects_out_of_bounds() {
    let (_dir, session) = open_session("out-of-bounds");
    let result = execute_tool(
        &session,
        "erase_region",
        &json!({"x": 5, "y": 5, "width": 2, "height": 2}),
    );
    let error = error_text(&result);
    assert!(error.starts_with("擦除失败："), "{error}");
    let params = state_params(&session);
    assert_eq!(params["erase"], Value::Null);
}

#[test]
fn execute_erase_region_requires_open_image() {
    let session = empty_session();
    let result = execute_tool(
        &session,
        "erase_region",
        &json!({"x": 0, "y": 0, "width": 1, "height": 1}),
    );
    let error = error_text(&result);
    assert!(error.contains("尚未打开图片"), "{error}");

    let (_dir, session) = open_session("missing-field");
    let result = execute_tool(&session, "erase_region", &json!({"x": 1}));
    let error = error_text(&result);
    assert!(error.contains("参数解析失败"), "{error}");
}

#[test]
fn execute_rotate_clears_erase_region() {
    let (_dir, session) = open_session("rotate-clears");
    assert_ok(&execute_tool(
        &session,
        "erase_region",
        &json!({"x": 1, "y": 1, "width": 2, "height": 2}),
    ));
    let rotated = execute_tool(&session, "rotate", &json!({"degrees": 90.0}));
    assert_ok(&rotated);
    assert_eq!(rotated["after"]["erase"], Value::Null);
    assert_eq!(state_params(&session)["erase"], Value::Null);
}
