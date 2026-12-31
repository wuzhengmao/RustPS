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
            "rustps-mcp-cutout-{}-{tag}-{id}",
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

fn write_cutout_png(path: &Path) {
    // 12x12 纯色背景 + 6x6 中央前景块，边框参考色为背景色。
    let mut image = RgbaImage::from_pixel(12, 12, Rgba([40, 60, 80, 255]));
    for y in 3..=8 {
        for x in 3..=8 {
            image.put_pixel(x, y, Rgba([230, 220, 210, 255]));
        }
    }
    image.save(path).expect("write png");
}

fn open_session(tag: &str) -> (TempDir, SharedSession) {
    let dir = TempDir::new(tag);
    let png = dir.path().join("photo.png");
    write_cutout_png(&png);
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
fn mcp_tools_list_contains_adjust_cutout() {
    assert!(TOOL_NAMES.contains(&"adjust_cutout"));
    let position = TOOL_NAMES
        .iter()
        .position(|name| *name == "adjust_cutout")
        .expect("TOOL_NAMES 应包含 adjust_cutout");
    assert_eq!(TOOL_NAMES[position - 1], "adjust_curve");
    assert_eq!(TOOL_NAMES[position + 1], "get_image_preview");
    assert_eq!(tool_definitions().len(), TOOL_NAMES.len());
    assert_eq!(llm_tools().len(), TOOL_NAMES.len());

    let definition = tool_definitions()
        .iter()
        .find(|definition| definition.name == "adjust_cutout")
        .expect("tool_definitions 应包含 adjust_cutout");
    assert!(!definition.description.is_empty());
    assert!(definition.description.contains("0–100"), "{}", definition.description);
    assert!(definition.description.contains("0–10"), "{}", definition.description);
    let properties = definition.parameters["properties"]
        .as_object()
        .unwrap_or_else(|| panic!("schema properties missing: {}", definition.parameters));
    let required = definition.parameters["required"]
        .as_array()
        .unwrap_or_else(|| panic!("schema required missing: {}", definition.parameters));
    for field in ["enabled", "tolerance", "feather"] {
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
fn execute_adjust_cutout_returns_before_after() {
    let (_dir, session) = open_session("before-after");
    let result = execute_tool(
        &session,
        "adjust_cutout",
        &json!({"enabled": true, "tolerance": 25.0, "feather": 2.0}),
    );
    assert_ok(&result);
    assert_eq!(result["before"]["cutout"]["enabled"], false);
    assert_close(&result["before"]["cutout"]["tolerance"], 30.0);
    assert_close(&result["before"]["cutout"]["feather"], 0.0);
    assert_eq!(result["after"]["cutout"]["enabled"], true);
    assert_close(&result["after"]["cutout"]["tolerance"], 25.0);
    assert_close(&result["after"]["cutout"]["feather"], 2.0);
    assert_eq!(
        result["after"]["cutout"],
        json!({"enabled": true, "tolerance": 25.0, "feather": 2.0})
    );

    let rendered = {
        let guard = session.lock().unwrap();
        let edit_session = guard.as_ref().expect("session open");
        edit_session.render()
    };
    assert_eq!(rendered.dimensions(), (12, 12));
    assert_eq!(rendered.pixels.get_pixel(0, 0)[3], 0, "远处背景应透明");
    assert_eq!(rendered.pixels.get_pixel(5, 5)[3], 255, "前景中心应不透明");
    assert_eq!(&rendered.pixels.get_pixel(0, 0).0[..3], &[40, 60, 80]);
}

#[test]
fn execute_adjust_cutout_rejects_out_of_range() {
    let (_dir, session) = open_session("reject-range");
    let before = state_params(&session);

    let result = execute_tool(
        &session,
        "adjust_cutout",
        &json!({"enabled": true, "tolerance": 200.0, "feather": 0.0}),
    );
    let error = error_text(&result);
    assert!(error.starts_with("抠图调整失败："), "{error}");
    assert!(error.contains("抠图容差"), "{error}");
    let after = state_params(&session);
    assert_eq!(after, before);
    assert_eq!(after["cutout"]["enabled"], false);
    assert_close(&after["cutout"]["tolerance"], 30.0);
    assert_close(&after["cutout"]["feather"], 0.0);

    let feather_result = execute_tool(
        &session,
        "adjust_cutout",
        &json!({"enabled": true, "tolerance": 30.0, "feather": 11.0}),
    );
    let feather_error = error_text(&feather_result);
    assert!(feather_error.starts_with("抠图调整失败："), "{feather_error}");
    assert_eq!(state_params(&session), before);
}

#[test]
fn execute_adjust_cutout_requires_image() {
    let session = empty_session();
    let result = execute_tool(
        &session,
        "adjust_cutout",
        &json!({"enabled": true, "tolerance": 25.0, "feather": 2.0}),
    );
    let error = error_text(&result);
    assert!(error.contains("尚未打开图片"), "{error}");
}

#[test]
fn get_image_state_reports_cutout_params() {
    let (_dir, session) = open_session("state");
    assert_ok(&execute_tool(
        &session,
        "adjust_cutout",
        &json!({"enabled": true, "tolerance": 42.0, "feather": 3.0}),
    ));
    let params = state_params(&session);
    let cutout = &params["cutout"];
    let object = cutout
        .as_object()
        .unwrap_or_else(|| panic!("cutout should be an object: {cutout}"));
    assert!(object.contains_key("enabled"), "{cutout}");
    assert!(object.contains_key("tolerance"), "{cutout}");
    assert!(object.contains_key("feather"), "{cutout}");
    assert_eq!(cutout["enabled"], true);
    assert_close(&cutout["tolerance"], 42.0);
    assert_close(&cutout["feather"], 3.0);
}
