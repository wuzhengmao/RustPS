//! v0.2.20 颈肩体态的 MCP 契约测试（8 字段 adjust_body）。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use image::{Rgba, RgbaImage};
use rustps::mcp::{SharedSession, execute_tool, find_tool, tool_definitions};
use serde_json::{Value, json};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-mcp-neck-{}-{tag}-{id}",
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

fn write_sample_png(path: &Path) {
    let image = RgbaImage::from_pixel(8, 8, Rgba([210, 160, 140, 255]));
    image.save(path).expect("write png");
}

fn open_session() -> (TempDir, SharedSession) {
    let dir = TempDir::new("session");
    let png = dir.path().join("photo.png");
    write_sample_png(&png);
    let session: SharedSession = Arc::new(Mutex::new(None));
    let opened = execute_tool(
        &session,
        "open_image",
        &json!({"path": png.to_string_lossy()}),
    );
    assert_eq!(opened["ok"], true, "open_image failed: {opened}");
    (dir, session)
}

fn state_params(session: &SharedSession) -> Value {
    let state = execute_tool(session, "get_image_state", &json!({}));
    assert_eq!(state["ok"], true, "get_image_state failed: {state}");
    state["params"].clone()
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

fn neck_payload(field: &str, value: f64) -> Value {
    let mut obj = serde_json::Map::new();
    obj.insert("slim_body".into(), json!(0.0));
    obj.insert("slim_waist".into(), json!(0.0));
    obj.insert("slim_legs".into(), json!(0.0));
    obj.insert("long_legs".into(), json!(0.0));
    for name in ["neck", "shoulders", "trapezius", "arms"] {
        let v = if name == field { value } else { 0.0 };
        obj.insert(name.into(), json!(v));
    }
    Value::Object(obj)
}

#[test]
fn adjust_body_schema_exposes_eight_fields() {
    assert_eq!(tool_definitions().len(), 24);
    let definition = find_tool("adjust_body").expect("应找到 adjust_body 工具定义");
    for keyword in ["颈部", "肩宽", "斜方肌", "手臂"] {
        assert!(
            definition.description.contains(keyword),
            "description 应说明「{keyword}」: {}",
            definition.description
        );
    }
    let properties = definition.parameters["properties"]
        .as_object()
        .unwrap_or_else(|| panic!("schema properties missing: {}", definition.parameters));
    let required = definition.parameters["required"]
        .as_array()
        .unwrap_or_else(|| panic!("schema required missing: {}", definition.parameters));
    for field in [
        "slim_body",
        "slim_waist",
        "slim_legs",
        "long_legs",
        "neck",
        "shoulders",
        "trapezius",
        "arms",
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
    for field in ["slim_body", "slim_waist", "slim_legs", "long_legs"] {
        assert_eq!(properties[field]["minimum"].as_f64(), Some(0.0), "{field}");
        assert_eq!(properties[field]["maximum"].as_f64(), Some(1.0), "{field}");
    }
    for field in ["neck", "shoulders", "trapezius", "arms"] {
        assert_eq!(properties[field]["minimum"].as_f64(), Some(-1.0), "{field}");
        assert_eq!(properties[field]["maximum"].as_f64(), Some(1.0), "{field}");
    }
}

#[test]
fn execute_adjust_body_applies_neck_fields() {
    let (_dir, session) = open_session();
    let result = execute_tool(
        &session,
        "adjust_body",
        &json!({
            "slim_body": 0.5,
            "slim_waist": 0.4,
            "slim_legs": 0.3,
            "long_legs": 0.2,
            "neck": -0.6,
            "shoulders": 0.35,
            "trapezius": 0.45,
            "arms": -0.25
        }),
    );
    assert_eq!(result["ok"], true, "adjust_body failed: {result}");
    for field in [
        "slim_body",
        "slim_waist",
        "slim_legs",
        "long_legs",
        "neck",
        "shoulders",
        "trapezius",
        "arms",
    ] {
        assert_close(&result["before"]["body"][field], 0.0);
    }
    assert_close(&result["after"]["body"]["slim_body"], 0.5);
    assert_close(&result["after"]["body"]["long_legs"], 0.2);
    assert_close(&result["after"]["body"]["neck"], -0.6);
    assert_close(&result["after"]["body"]["shoulders"], 0.35);
    assert_close(&result["after"]["body"]["trapezius"], 0.45);
    assert_close(&result["after"]["body"]["arms"], -0.25);

    let state = state_params(&session);
    assert_close(&state["body"]["neck"], -0.6);
    assert_close(&state["body"]["shoulders"], 0.35);
    assert_close(&state["body"]["trapezius"], 0.45);
    assert_close(&state["body"]["arms"], -0.25);
}

#[test]
fn execute_adjust_body_rejects_neck_out_of_range() {
    let (_dir, session) = open_session();
    let before = state_params(&session);
    for (field, value, keyword) in [
        ("neck", 1.05, "颈部强度"),
        ("neck", -1.5, "颈部强度"),
        ("shoulders", 1.5, "肩宽强度"),
        ("trapezius", -1.5, "斜方肌强度"),
        ("arms", 1.5, "手臂强度"),
    ] {
        let result = execute_tool(&session, "adjust_body", &neck_payload(field, value));
        assert_eq!(result["ok"], false, "{field} 越界应被拒绝：{result}");
        let error = result["error"].as_str().unwrap_or_default();
        assert!(error.contains("美体调整失败"), "{error}");
        assert!(error.contains(keyword), "{field} 错误文案缺少「{keyword}」：{error}");
        assert!(
            error.contains("超出允许范围 [-1, 1]"),
            "{field} 错误文案缺少范围提示：{error}"
        );
        assert_eq!(state_params(&session), before, "{field} 越界后参数不应改变");
    }
}
