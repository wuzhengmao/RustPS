use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use rustps::engine::filter::FilterPreset;
use rustps::mcp::{SharedSession, execute_tool};
use serde_json::{Value, json};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-mcp-filter-{}-{tag}-{id}",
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

fn write_png(path: &Path, width: u32, height: u32, pixel: [u8; 4]) {
    let image = image::RgbaImage::from_pixel(width, height, image::Rgba(pixel));
    image.save(path).expect("write png");
}

fn empty_session() -> SharedSession {
    Arc::new(Mutex::new(None))
}

fn open_image(session: &SharedSession, path: &Path) -> Value {
    execute_tool(
        session,
        "open_image",
        &json!({ "path": path.to_string_lossy() }),
    )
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
fn apply_filter_sets_preset_and_returns_before_after() {
    let dir = TempDir::new("apply");
    let png = dir.path().join("photo.png");
    write_png(&png, 4, 3, [200, 100, 50, 255]);
    let session = empty_session();
    assert_ok(&open_image(&session, &png));

    let result = execute_tool(&session, "apply_filter", &json!({ "preset": "vivid" }));
    assert_ok(&result);
    assert_eq!(result["before"]["filter"], "none");
    assert_eq!(result["after"]["filter"], "vivid");
    assert_eq!(result["after"]["exposure_ev"], 0.0);

    let params = state_params(&session);
    assert_eq!(params["filter"], "vivid");
}

#[test]
fn apply_filter_rejects_unknown_preset() {
    let dir = TempDir::new("unknown");
    let png = dir.path().join("photo.png");
    write_png(&png, 4, 3, [200, 100, 50, 255]);
    let session = empty_session();
    assert_ok(&open_image(&session, &png));

    let result = execute_tool(&session, "apply_filter", &json!({ "preset": "sketch" }));
    let error = error_text(&result);
    assert!(error.contains("未知滤镜"), "{error}");

    let params = state_params(&session);
    assert_eq!(params["filter"], "none");
}

#[test]
fn apply_filter_rejects_missing_preset() {
    let dir = TempDir::new("missing");
    let png = dir.path().join("photo.png");
    write_png(&png, 4, 3, [200, 100, 50, 255]);
    let session = empty_session();
    assert_ok(&open_image(&session, &png));

    let result = execute_tool(&session, "apply_filter", &json!({}));
    let error = error_text(&result);
    assert!(error.contains("参数解析失败"), "{error}");

    let result = execute_tool(&session, "apply_filter", &json!({ "preset": 42 }));
    let error = error_text(&result);
    assert!(error.contains("参数解析失败"), "{error}");
}

#[test]
fn apply_filter_errors_when_no_image_open() {
    let session = empty_session();
    let result = execute_tool(&session, "apply_filter", &json!({ "preset": "warm" }));
    let error = error_text(&result);
    assert!(error.contains("尚未打开图片"), "{error}");
}

#[test]
fn get_image_state_includes_filter_and_filter_is_undoable() {
    let dir = TempDir::new("undo");
    let png = dir.path().join("photo.png");
    write_png(&png, 4, 3, [200, 100, 50, 255]);
    let session = empty_session();
    assert_ok(&open_image(&session, &png));

    let warm = execute_tool(&session, "apply_filter", &json!({ "preset": "warm" }));
    assert_ok(&warm);
    assert_eq!(state_params(&session)["filter"], "warm");

    {
        let mut guard = session.lock().unwrap();
        let edit_session = guard.as_mut().expect("session open");
        assert!(edit_session.undo());
        assert_eq!(edit_session.params().filter, FilterPreset::None);
    }
    assert_eq!(state_params(&session)["filter"], "none");

    let sepia = execute_tool(&session, "apply_filter", &json!({ "preset": "sepia" }));
    assert_ok(&sepia);
    assert_eq!(state_params(&session)["filter"], "sepia");
}
