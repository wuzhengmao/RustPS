//! v0.2.22 皮肤细节的 MCP 契约测试（九字段 adjust_beauty）。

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
            "rustps-mcp-skin-detail-{}-{tag}-{id}",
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
    RgbaImage::from_pixel(8, 8, Rgba([250, 220, 205, 255]))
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

const ALL_FIELDS: [&str; 9] = [
    "smooth",
    "whiten",
    "tone",
    "blemish",
    "dark_circles",
    "nasolabial",
    "neck_lines",
    "even_tone",
    "oil_control",
];

const SKIN_FIELDS: [(&str, &str); 5] = [
    ("dark_circles", "黑眼圈强度"),
    ("nasolabial", "法令纹强度"),
    ("neck_lines", "颈纹强度"),
    ("even_tone", "肤色均匀强度"),
    ("oil_control", "油光控制强度"),
];

fn beauty_payload(field: &str, value: f32) -> Value {
    let mut object = serde_json::Map::new();
    for name in ALL_FIELDS {
        let v = if name == field { value } else { 0.0 };
        object.insert(name.to_string(), json!(v));
    }
    Value::Object(object)
}

#[test]
fn adjust_beauty_schema_covers_nine_fields_with_unit_range() {
    assert_eq!(TOOL_NAMES.len(), 23);
    let definition = find_tool("adjust_beauty").expect("应找到 adjust_beauty 工具定义");
    assert!(
        definition.description.contains("黑眼圈")
            && definition.description.contains("法令纹")
            && definition.description.contains("颈纹")
            && definition.description.contains("肤色均匀")
            && definition.description.contains("油光控制"),
        "description 应说明新增参数: {}",
        definition.description
    );
    let properties = definition.parameters["properties"]
        .as_object()
        .unwrap_or_else(|| panic!("schema properties missing: {}", definition.parameters));
    let required = definition.parameters["required"]
        .as_array()
        .unwrap_or_else(|| panic!("schema required missing: {}", definition.parameters));
    for field in ALL_FIELDS {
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
    for (field, _) in SKIN_FIELDS {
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
fn adjust_beauty_applies_nine_fields() {
    let (_dir, session) = open_session("nine-fields");
    let payload = json!({
        "smooth": 0.1,
        "whiten": 0.2,
        "tone": 0.1,
        "blemish": 0.3,
        "dark_circles": 0.4,
        "nasolabial": 0.5,
        "neck_lines": 0.6,
        "even_tone": 0.7,
        "oil_control": 0.8
    });
    let result = execute_tool(&session, "adjust_beauty", &payload);
    assert_eq!(result["ok"], true, "adjust_beauty failed: {result}");
    for (field, expected) in [
        ("smooth", 0.1),
        ("whiten", 0.2),
        ("tone", 0.1),
        ("blemish", 0.3),
        ("dark_circles", 0.4),
        ("nasolabial", 0.5),
        ("neck_lines", 0.6),
        ("even_tone", 0.7),
        ("oil_control", 0.8),
    ] {
        assert_close(&result["before"]["beauty"][field], 0.0);
        assert_close(&result["after"]["beauty"][field], expected);
    }
    let state = state_params(&session);
    for (field, expected) in [
        ("dark_circles", 0.4),
        ("nasolabial", 0.5),
        ("neck_lines", 0.6),
        ("even_tone", 0.7),
        ("oil_control", 0.8),
    ] {
        assert_close(&state["beauty"][field], expected);
    }

    // 只开油光控制时，高亮皮肤按 +1 档压暗为固定值。
    let oil_only = execute_tool(&session, "adjust_beauty", &beauty_payload("oil_control", 1.0));
    assert_eq!(oil_only["ok"], true, "oil only failed: {oil_only}");
    let rendered = {
        let guard = session.lock().unwrap();
        let edit_session = guard.as_ref().expect("session open");
        edit_session.render()
    };
    assert_eq!(rendered.dimensions(), (8, 8));
    assert_eq!(
        rendered.pixels.get_pixel(0, 0).0,
        [225, 198, 185, 255],
        "油光控制 +1 应把 [250,220,205] 压暗"
    );
}

#[test]
fn adjust_beauty_rejects_out_of_range_or_missing_skin_detail() {
    let (_dir, session) = open_session("reject-range");
    let before = state_params(&session);
    let cases = [
        ("dark_circles", 1.05_f32),
        ("nasolabial", -0.05),
        ("neck_lines", 1.3),
        ("even_tone", 2.0),
        ("oil_control", 1.01),
    ];
    for (field, value) in cases {
        let result = execute_tool(&session, "adjust_beauty", &beauty_payload(field, value));
        assert_eq!(result["ok"], false, "{field} 越界应被拒绝：{result}");
        let error = result["error"].as_str().unwrap_or_default();
        assert!(error.contains("美颜调整失败"), "{error}");
        let keyword = SKIN_FIELDS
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
        "adjust_beauty",
        &json!({"smooth": 0.5, "whiten": 0.3, "tone": 0.1, "blemish": 0.4}),
    );
    assert_eq!(missing["ok"], false, "缺少新字段应失败：{missing}");
    let error = missing["error"].as_str().unwrap_or_default();
    assert!(
        error.contains("参数解析失败"),
        "缺字段错误文案不符：{error}"
    );
}
