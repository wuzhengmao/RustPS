//! v0.2.21 妆容增强的 MCP 契约测试（十字段 adjust_makeup）。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use image::{Rgba, RgbaImage};
use rustps::mcp::{SharedSession, TOOL_NAMES, execute_tool, find_tool};
use serde_json::{Value, json};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-mcp-makeup-enhance-{}-{tag}-{id}",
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

fn open_session(tag: &str) -> (TempDir, SharedSession) {
    let dir = TempDir::new(tag);
    let png = dir.path().join("photo.png");
    RgbaImage::from_pixel(8, 8, Rgba([210, 160, 140, 255]))
        .save(&png)
        .expect("write png");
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

fn makeup_payload(field: &str, value: f32) -> Value {
    let mut object = serde_json::Map::new();
    for name in [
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
        let v = if name == field { value } else { 0.0 };
        object.insert(name.to_string(), json!(v));
    }
    Value::Object(object)
}

const NEW_FIELDS: [(&str, &str); 5] = [
    ("double_eyelid", "双眼皮强度"),
    ("brows", "眉毛强度"),
    ("nose_shadow", "鼻影强度"),
    ("hairline_shadow", "发际线阴影强度"),
    ("contacts", "美瞳强度"),
];

#[test]
fn adjust_makeup_schema_covers_ten_fields_with_unit_range() {
    assert_eq!(TOOL_NAMES.len(), 24);
    let definition = find_tool("adjust_makeup").expect("应找到 adjust_makeup 工具定义");
    assert!(
        definition.description.contains("双眼皮")
            && definition.description.contains("眉毛")
            && definition.description.contains("鼻影")
            && definition.description.contains("发际线阴影")
            && definition.description.contains("美瞳"),
        "description 应说明新增参数: {}",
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
            required.iter().any(|item| item == field),
            "字段 {field} 应为必填"
        );
    }
    for (field, _) in NEW_FIELDS {
        assert_eq!(
            properties[field]["minimum"].as_f64(),
            Some(0.0),
            "{field} minimum 应为 0"
        );
        assert_eq!(
            properties[field]["maximum"].as_f64(),
            Some(1.0),
            "{field} maximum 应为 1"
        );
    }
}

#[test]
fn adjust_makeup_applies_ten_fields() {
    let (_dir, session) = open_session("ten-fields");
    let payload = json!({
        "lipstick": 0.1,
        "blush": 0.2,
        "eyeshadow": 0.3,
        "contour": 0.4,
        "highlight": 0.5,
        "double_eyelid": 0.6,
        "brows": 0.7,
        "nose_shadow": 0.8,
        "hairline_shadow": 0.9,
        "contacts": 1.0
    });
    let result = execute_tool(&session, "adjust_makeup", &payload);
    assert_eq!(result["ok"], true, "adjust_makeup failed: {result}");
    for (field, expected) in [
        ("lipstick", 0.1),
        ("blush", 0.2),
        ("eyeshadow", 0.3),
        ("contour", 0.4),
        ("highlight", 0.5),
        ("double_eyelid", 0.6),
        ("brows", 0.7),
        ("nose_shadow", 0.8),
        ("hairline_shadow", 0.9),
        ("contacts", 1.0),
    ] {
        assert_close(&result["before"]["makeup"][field], 0.0);
        assert_close(&result["after"]["makeup"][field], expected);
    }
    let state = state_params(&session);
    for (field, expected) in [
        ("double_eyelid", 0.6),
        ("brows", 0.7),
        ("nose_shadow", 0.8),
        ("hairline_shadow", 0.9),
        ("contacts", 1.0),
    ] {
        assert_close(&state["makeup"][field], expected);
    }
}

#[test]
fn adjust_makeup_rejects_out_of_range_new_field() {
    let (_dir, session) = open_session("out-of-range");
    let before = state_params(&session);
    let cases = [
        ("double_eyelid", 1.05_f32),
        ("brows", -0.05),
        ("nose_shadow", 1.3),
        ("hairline_shadow", 2.0),
        ("contacts", 1.01),
    ];
    for (field, value) in cases {
        let result = execute_tool(&session, "adjust_makeup", &makeup_payload(field, value));
        assert_eq!(result["ok"], false, "{field} 越界应被拒绝：{result}");
        let error = result["error"].as_str().unwrap_or_default();
        assert!(error.contains("妆容调整失败"), "{error}");
        let keyword = NEW_FIELDS
            .iter()
            .find(|(name, _)| *name == field)
            .map(|(_, keyword)| *keyword)
            .unwrap_or_default();
        assert!(
            error.contains(keyword),
            "{field} 错误文案缺少「{keyword}」：{error}"
        );
        assert_eq!(state_params(&session), before, "{field} 越界后参数不应改变");
    }

    // 缺少新字段应按参数解析失败处理。
    let missing = execute_tool(
        &session,
        "adjust_makeup",
        &json!({
            "lipstick": 0.1,
            "blush": 0.2,
            "eyeshadow": 0.3,
            "contour": 0.4,
            "highlight": 0.5
        }),
    );
    assert_eq!(missing["ok"], false, "缺少新字段应失败：{missing}");
    let error = missing["error"].as_str().unwrap_or_default();
    assert!(
        error.contains("参数解析失败"),
        "缺字段错误文案不符：{error}"
    );
}
