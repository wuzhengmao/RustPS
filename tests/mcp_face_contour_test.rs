//! v0.2.16 面部轮廓精修的 MCP 契约测试（8 字段 adjust_face_shape）。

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
            "rustps-mcp-face-contour-{}-{tag}-{id}",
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

#[test]
fn adjust_face_shape_schema_declares_contour_fields() {
    let definition = find_tool("adjust_face_shape").expect("应存在 adjust_face_shape 工具");
    assert!(!definition.description.is_empty());
    assert!(tool_definitions().len() >= 23);

    let properties = definition.parameters["properties"]
        .as_object()
        .unwrap_or_else(|| panic!("schema properties missing: {}", definition.parameters));
    let required = definition.parameters["required"]
        .as_array()
        .unwrap_or_else(|| panic!("schema required missing: {}", definition.parameters));

    for field in ["slim_face", "big_eyes", "slim_nose"] {
        let range = properties[field]["minimum"]
            .as_f64()
            .unwrap_or_else(|| panic!("{field} 缺少 minimum"));
        let max = properties[field]["maximum"]
            .as_f64()
            .unwrap_or_else(|| panic!("{field} 缺少 maximum"));
        assert_eq!(range, 0.0, "{field} 下界应为 0");
        assert_eq!(max, 1.0, "{field} 上界应为 1");
    }
    // 下巴是有符号参数（正值拉长、负值缩短），范围与其他三项不同。
    assert_eq!(properties["chin"]["minimum"].as_f64(), Some(-1.0), "chin 下界应为 -1");
    assert_eq!(properties["chin"]["maximum"].as_f64(), Some(1.0), "chin 上界应为 1");
    for field in ["cheekbones", "philtrum", "jawline", "brows"] {
        let schema = &properties[field];
        assert!(
            schema.is_object(),
            "schema 缺少轮廓字段 {field}: {}",
            definition.parameters
        );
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
fn execute_adjust_face_shape_applies_contour_fields() {
    let (_dir, session) = open_session();
    let before = state_params(&session);
    for field in ["cheekbones", "philtrum", "jawline", "brows"] {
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
            "cheekbones": 0.6,
            "philtrum": -0.4,
            "jawline": 0.8,
            "brows": 0.2,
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
    assert_eq!(result["ok"], true, "adjust_face_shape 应成功：{result}");
    assert_close(&result["before"]["face_shape"]["cheekbones"], 0.0);
    assert_close(&result["after"]["face_shape"]["cheekbones"], 0.6);
    assert_close(&result["after"]["face_shape"]["philtrum"], -0.4);
    assert_close(&result["after"]["face_shape"]["jawline"], 0.8);
    assert_close(&result["after"]["face_shape"]["brows"], 0.2);

    let after = state_params(&session);
    assert_close(&after["face_shape"]["cheekbones"], 0.6);
    assert_close(&after["face_shape"]["philtrum"], -0.4);
    assert_close(&after["face_shape"]["jawline"], 0.8);
    assert_close(&after["face_shape"]["brows"], 0.2);
    assert_close(&after["face_shape"]["slim_face"], 0.0);
}

#[test]
fn execute_adjust_face_shape_rejects_contour_out_of_range() {
    let (_dir, session) = open_session();
    let before = state_params(&session);

    let cases = [
        ("cheekbones", 1.5, "颧骨强度"),
        ("philtrum", -1.2, "人中强度"),
        ("jawline", 2.0, "下颌线强度"),
        ("brows", -1.05, "眉形强度"),
    ];
    for (field, value, keyword) in cases {
        let result = execute_tool(
            &session,
            "adjust_face_shape",
            &json!({
                "slim_face": 0.0,
                "big_eyes": 0.0,
                "slim_nose": 0.0,
                "chin": 0.0,
                "cheekbones": if field == "cheekbones" { value } else { 0.0 },
                "philtrum": if field == "philtrum" { value } else { 0.0 },
                "jawline": if field == "jawline" { value } else { 0.0 },
                "brows": if field == "brows" { value } else { 0.0 },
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
        assert_eq!(result["ok"], false, "{field} 越界应被拒绝：{result}");
        let error = result["error"].as_str().unwrap_or_default();
        assert!(error.contains("脸型调整失败"), "{error}");
        assert!(error.contains(keyword), "{field} 错误文案缺少「{keyword}」：{error}");
        assert_eq!(state_params(&session), before, "{field} 越界后参数不应改变");
    }
}
