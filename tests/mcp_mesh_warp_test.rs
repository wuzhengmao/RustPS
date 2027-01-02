use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use image::{Rgba, RgbaImage};
use rustps::mcp::tools::TOOL_APPLY_MESH_WARP;
use rustps::mcp::{SharedSession, TOOL_NAMES, execute_tool, find_tool, llm_tools, tool_definitions};
use serde_json::{Value, json};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-mcp-mesh-warp-{}-{tag}-{id}",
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

fn open_session(tag: &str) -> (TempDir, SharedSession) {
    let dir = TempDir::new(tag);
    let png = dir.path().join("photo.png");
    RgbaImage::from_pixel(8, 8, Rgba([210, 160, 140, 255]))
        .save(&png)
        .expect("write png");
    let session = empty_session();
    let opened = execute_tool(&session, "open_image", &json!({"path": png.to_string_lossy()}));
    assert_eq!(opened["ok"], true, "open_image failed: {opened}");
    (dir, session)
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
        (actual - expected).abs() < 1e-6,
        "expected {expected}, got {actual}"
    );
}

#[test]
fn apply_mesh_warp_tool_is_registered() {
    assert_eq!(TOOL_APPLY_MESH_WARP, "apply_mesh_warp");
    assert!(TOOL_NAMES.contains(&"apply_mesh_warp"));
    assert_eq!(TOOL_NAMES.len(), 24);
    assert_eq!(TOOL_NAMES[TOOL_NAMES.len() - 1], "apply_mesh_warp");
    assert_eq!(TOOL_NAMES[TOOL_NAMES.len() - 2], "apply_recipe");
    assert_eq!(tool_definitions().len(), TOOL_NAMES.len());
    assert_eq!(llm_tools().len(), TOOL_NAMES.len());

    let definition = find_tool("apply_mesh_warp").expect("应找到 apply_mesh_warp 工具定义");
    assert!(
        definition.description.contains("参考照片")
            && definition.description.contains("网格")
            && definition.description.contains("strength"),
        "description 应说明参考照片与网格变形: {}",
        definition.description
    );
    let properties = definition.parameters["properties"]
        .as_object()
        .unwrap_or_else(|| panic!("schema properties missing: {}", definition.parameters));
    let required = definition.parameters["required"]
        .as_array()
        .unwrap_or_else(|| panic!("schema required missing: {}", definition.parameters));
    assert!(properties.contains_key("strength"), "schema 缺少 strength");
    assert!(
        properties.contains_key("reference_path"),
        "schema 缺少 reference_path"
    );
    assert!(
        required.iter().any(|name| name == "strength"),
        "strength 应为必填: {required:?}"
    );
    assert!(
        !required.iter().any(|name| name == "reference_path"),
        "reference_path 应为可选: {required:?}"
    );
    assert_close(&properties["strength"]["minimum"], 0.0);
    assert_close(&properties["strength"]["maximum"], 1.0);
}

#[test]
fn execute_apply_mesh_warp_requires_open_image() {
    let session = empty_session();
    let result = execute_tool(&session, "apply_mesh_warp", &json!({"strength": 0.5}));
    let error = error_text(&result);
    assert!(error.contains("尚未打开图片"), "{error}");
}

#[test]
fn execute_apply_mesh_warp_rejects_invalid_input() {
    let (dir, session) = open_session("invalid");

    let error = error_text(&execute_tool(
        &session,
        "apply_mesh_warp",
        &json!({"strength": 1.5}),
    ));
    assert!(
        error.contains("参考变形设置失败") && error.contains("超出允许范围 [0, 1]"),
        "{error}"
    );

    let error = error_text(&execute_tool(
        &session,
        "apply_mesh_warp",
        &json!({"strength": 0.5}),
    ));
    assert!(error.contains("尚未设置参考照片"), "{error}");

    let missing = dir.path().join("missing-reference.png");
    let error = error_text(&execute_tool(
        &session,
        "apply_mesh_warp",
        &json!({"strength": 0.5, "reference_path": missing.to_string_lossy()}),
    ));
    assert!(error.contains("参考照片加载失败"), "{error}");
}

#[test]
fn get_image_state_reports_mesh_warp_summary() {
    let (_dir, session) = open_session("summary");
    let state = execute_tool(&session, "get_image_state", &json!({}));
    assert_eq!(state["ok"], true, "get_image_state failed: {state}");
    let summary = state["params"]
        .get("mesh_warp")
        .unwrap_or_else(|| panic!("params 缺少 mesh_warp: {}", state["params"]));
    assert_eq!(summary["has_reference"], false);
    assert_close(&summary["strength"], 0.0);
    assert!(
        summary.get("reference").is_none(),
        "params 不应输出 468 点参考数组: {summary}"
    );
}
