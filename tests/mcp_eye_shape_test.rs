//! v0.2.17 眼部精修的 MCP 契约测试（14 字段 adjust_face_shape）。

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
            "rustps-mcp-eye-shape-{}-{tag}-{id}",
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

fn eye_payload(field: &str, value: f64) -> Value {
    let pick = |name: &str| if name == field { value } else { 0.0 };
    json!({
        "slim_face": 0.0,
        "big_eyes": 0.0,
        "slim_nose": 0.0,
        "chin": 0.0,
        "cheekbones": 0.0,
        "philtrum": 0.0,
        "jawline": 0.0,
        "brows": 0.0,
        "eye_spacing": pick("eye_spacing"),
        "inner_corner": pick("inner_corner"),
        "outer_corner": pick("outer_corner"),
        "lower_lid": pick("lower_lid"),
        "aegyo_sal": pick("aegyo_sal"),
        "eye_bags": pick("eye_bags"),
        "nose_width": pick("nose_width"),
        "nose_length": pick("nose_length"),
        "mouth_corner": pick("mouth_corner"),
        "lips": pick("lips"),
        "forehead_height": pick("forehead_height"),
        "hairline": pick("hairline"),
        "temples": pick("temples"),
        "crown": pick("crown"),
    })
}

#[test]
fn adjust_face_shape_schema_declares_eye_fields() {
    let definition = find_tool("adjust_face_shape").expect("应存在 adjust_face_shape 工具");
    assert!(!definition.description.is_empty());
    assert!(tool_definitions().len() >= 23);

    let properties = definition.parameters["properties"]
        .as_object()
        .unwrap_or_else(|| panic!("schema properties missing: {}", definition.parameters));
    let required = definition.parameters["required"]
        .as_array()
        .unwrap_or_else(|| panic!("schema required missing: {}", definition.parameters));

    for field in [
        "eye_spacing",
        "inner_corner",
        "outer_corner",
        "lower_lid",
        "aegyo_sal",
        "eye_bags",
        "nose_width",
        "nose_length",
        "mouth_corner",
        "lips",
    ] {
        let schema = properties
            .get(field)
            .unwrap_or_else(|| panic!("schema 缺少字段 {field}: {}", definition.parameters));
        assert_eq!(
            schema["minimum"].as_f64(),
            Some(-1.0),
            "{field} 下界应为 -1"
        );
        assert_eq!(schema["maximum"].as_f64(), Some(1.0), "{field} 上界应为 1");
        assert!(
            required.iter().any(|value| value.as_str() == Some(field)),
            "schema required 缺少 {field}: {}",
            definition.parameters
        );
    }
}

#[test]
fn execute_adjust_face_shape_applies_eye_fields() {
    let (_dir, session) = open_session();
    let before = state_params(&session);
    for field in [
        "eye_spacing",
        "inner_corner",
        "outer_corner",
        "lower_lid",
        "aegyo_sal",
        "eye_bags",
        "nose_width",
        "nose_length",
        "mouth_corner",
        "lips",
    ] {
        assert_close(&before["face_shape"][field], 0.0);
    }

    let result = execute_tool(
        &session,
        "adjust_face_shape",
        &json!({
            "slim_face": 0.0,
            "big_eyes": 0.0,
            "slim_nose": 0.0,
            "chin": 0.0,
            "cheekbones": 0.0,
            "philtrum": 0.0,
            "jawline": 0.0,
            "brows": 0.0,
            "eye_spacing": 0.55,
            "inner_corner": 0.35,
            "outer_corner": -0.25,
            "lower_lid": 0.45,
            "aegyo_sal": 0.65,
            "eye_bags": -0.15,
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
    assert_eq!(result["ok"], true, "adjust_face_shape failed: {result}");
    for field in [
        "eye_spacing",
        "inner_corner",
        "outer_corner",
        "lower_lid",
        "aegyo_sal",
        "eye_bags",
        "nose_width",
        "nose_length",
        "mouth_corner",
        "lips",
    ] {
        assert_close(&result["before"]["face_shape"][field], 0.0);
    }
    assert_close(&result["after"]["face_shape"]["eye_spacing"], 0.55);
    assert_close(&result["after"]["face_shape"]["inner_corner"], 0.35);
    assert_close(&result["after"]["face_shape"]["outer_corner"], -0.25);
    assert_close(&result["after"]["face_shape"]["lower_lid"], 0.45);
    assert_close(&result["after"]["face_shape"]["aegyo_sal"], 0.65);
    assert_close(&result["after"]["face_shape"]["eye_bags"], -0.15);

    let state = state_params(&session);
    assert_close(&state["face_shape"]["eye_spacing"], 0.55);
    assert_close(&state["face_shape"]["inner_corner"], 0.35);
    assert_close(&state["face_shape"]["outer_corner"], -0.25);
    assert_close(&state["face_shape"]["lower_lid"], 0.45);
    assert_close(&state["face_shape"]["aegyo_sal"], 0.65);
    assert_close(&state["face_shape"]["eye_bags"], -0.15);
}

#[test]
fn execute_adjust_face_shape_rejects_eye_out_of_range() {
    let (_dir, session) = open_session();
    let before = state_params(&session);

    let cases = [
        ("eye_spacing", 1.5, "眼距强度"),
        ("inner_corner", -1.2, "开眼角强度"),
        ("outer_corner", 2.0, "眼尾强度"),
        ("lower_lid", -1.05, "眼睑下至强度"),
        ("aegyo_sal", 1.2, "卧蚕强度"),
        ("eye_bags", -1.5, "眼袋强度"),
    ];
    for (field, value, keyword) in cases {
        let result = execute_tool(&session, "adjust_face_shape", &eye_payload(field, value));
        assert_eq!(result["ok"], false, "{field} 越界应被拒绝：{result}");
        let error = result["error"].as_str().unwrap_or_default();
        assert!(error.contains("脸型调整失败"), "{error}");
        assert!(error.contains(keyword), "{field} 错误文案缺少「{keyword}」：{error}");
        assert_eq!(state_params(&session), before, "{field} 越界后参数不应改变");
    }
}
