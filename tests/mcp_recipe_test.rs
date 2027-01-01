use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use image::{Rgba, RgbaImage};
use rustps::mcp::tools::TOOL_APPLY_RECIPE;
use rustps::mcp::{SharedSession, TOOL_NAMES, execute_tool, find_tool, llm_tools, tool_definitions};
use serde_json::{Value, json};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-mcp-recipe-{}-{tag}-{id}",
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
fn mcp_tools_list_contains_apply_recipe() {
    assert_eq!(TOOL_APPLY_RECIPE, "apply_recipe");
    assert!(TOOL_NAMES.contains(&"apply_recipe"));
    assert_eq!(TOOL_NAMES.len(), 23);
    assert_eq!(TOOL_NAMES[TOOL_NAMES.len() - 1], "apply_recipe");
    assert_eq!(tool_definitions().len(), TOOL_NAMES.len());
    assert_eq!(llm_tools().len(), TOOL_NAMES.len());

    let definition = find_tool("apply_recipe").expect("应找到 apply_recipe 工具定义");
    assert!(!definition.description.is_empty());
    assert!(
        definition.description.contains("配方") && definition.description.contains("美颜"),
        "description 应说明配方与人像参数: {}",
        definition.description
    );
    let properties = definition.parameters["properties"]
        .as_object()
        .unwrap_or_else(|| panic!("schema properties missing: {}", definition.parameters));
    let required = definition.parameters["required"]
        .as_array()
        .unwrap_or_else(|| panic!("schema required missing: {}", definition.parameters));
    assert!(
        properties.contains_key("recipe"),
        "schema 缺少字段 recipe: {}",
        definition.parameters
    );
    assert!(
        required.iter().any(|value| value.as_str() == Some("recipe")),
        "schema required 缺少 recipe: {}",
        definition.parameters
    );
}

#[test]
fn execute_apply_recipe_returns_before_after() {
    let (_dir, session) = open_session("before-after");
    let result = execute_tool(&session, "apply_recipe", &json!({"recipe": "refined"}));
    assert_ok(&result);
    assert_eq!(result["recipe"]["id"], "refined");
    assert_eq!(result["recipe"]["label"], "精致");
    assert_close(&result["before"]["beauty"]["smooth"], 0.0);
    assert_close(&result["after"]["beauty"]["smooth"], 0.5);
    assert_close(&result["after"]["beauty"]["whiten"], 0.3);
    assert_close(&result["after"]["face_shape"]["slim_face"], 0.35);
    assert_close(&result["after"]["body"]["slim_body"], 0.25);
    assert_close(&result["after"]["makeup"]["lipstick"], 0.4);
    assert_close(&result["after"]["background_blur"]["strength"], 0.35);
}

#[test]
fn execute_apply_recipe_rejects_unknown_recipe() {
    let (_dir, session) = open_session("unknown");
    let before = state_params(&session);

    let result = execute_tool(&session, "apply_recipe", &json!({"recipe": "unknown"}));
    let error = error_text(&result);
    assert!(error.contains("未知配方"), "{error}");
    assert!(error.contains("unknown"), "{error}");
    assert_eq!(state_params(&session), before);

    let missing = execute_tool(&session, "apply_recipe", &json!({}));
    let error = error_text(&missing);
    assert!(error.contains("参数解析失败"), "{error}");
    assert_eq!(state_params(&session), before);
}

#[test]
fn execute_apply_recipe_reads_state() {
    let (_dir, session) = open_session("state");
    let result = execute_tool(&session, "apply_recipe", &json!({"recipe": "sweet"}));
    assert_ok(&result);
    assert_eq!(result["recipe"]["label"], "甜美");
    let state = state_params(&session);
    assert_close(&state["beauty"]["smooth"], 0.45);
    assert_close(&state["face_shape"]["big_eyes"], 0.35);
    assert_close(&state["body"]["slim_waist"], 0.25);
    assert_close(&state["makeup"]["lipstick"], 0.55);
    assert_close(&state["background_blur"]["strength"], 0.4);
}

#[test]
fn execute_apply_recipe_requires_open_image() {
    let session = empty_session();
    let result = execute_tool(&session, "apply_recipe", &json!({"recipe": "natural"}));
    let error = error_text(&result);
    assert!(error.contains("尚未打开图片"), "{error}");
}
