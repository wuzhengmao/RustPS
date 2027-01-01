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
            "rustps-mcp-face-{}-{tag}-{id}",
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
    let image = RgbaImage::from_pixel(32, 32, Rgba([0, 0, 0, 255]));
    image.save(&png).expect("write png");
    let session = empty_session();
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

fn undo_len(session: &SharedSession) -> usize {
    let guard = session.lock().expect("lock session");
    guard
        .as_ref()
        .map(|edit_session| edit_session.history().undo_len())
        .unwrap_or(0)
}

#[test]
fn detect_faces_tool_is_registered() {
    assert!(TOOL_NAMES.contains(&"detect_faces"));
    assert_eq!(TOOL_NAMES.len(), 22);
    assert_eq!(TOOL_NAMES[TOOL_NAMES.len() - 6], "detect_faces");
    assert_eq!(tool_definitions().len(), TOOL_NAMES.len());
    assert_eq!(llm_tools().len(), TOOL_NAMES.len());

    let definition = find_tool("detect_faces").expect("find_tool 应找到 detect_faces");
    assert!(!definition.description.is_empty());
    assert_eq!(definition.parameters["type"], "object");
    let properties = definition.parameters["properties"]
        .as_object()
        .unwrap_or_else(|| panic!("schema properties missing: {}", definition.parameters));
    assert!(properties.is_empty(), "detect_faces 不应有参数: {properties:?}");
}

#[test]
fn execute_detect_faces_returns_empty_faces_for_blank_image() {
    let (_dir, session) = open_session("blank");
    let params_before = state_params(&session);
    let undo_before = undo_len(&session);

    let result = execute_tool(&session, "detect_faces", &json!({}));
    assert_eq!(result["ok"], true, "detect_faces failed: {result}");
    let faces = result["faces"]
        .as_array()
        .unwrap_or_else(|| panic!("faces 应为数组: {result}"));
    assert!(faces.is_empty(), "空白图不应有人脸: {faces:?}");

    assert_eq!(state_params(&session), params_before, "不应修改编辑参数");
    assert_eq!(undo_len(&session), undo_before, "不应记录历史");
}

#[test]
fn execute_detect_faces_requires_open_image() {
    let session = empty_session();
    let result = execute_tool(&session, "detect_faces", &json!({}));
    assert_eq!(result["ok"], false, "expected error result: {result}");
    let error = result["error"]
        .as_str()
        .unwrap_or_else(|| panic!("missing error string: {result}"));
    assert!(error.contains("尚未打开图片"), "error={error}");
}
