use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use image::{Rgba, RgbaImage};
use rustps::engine::Crop;
use rustps::mcp::{SharedSession, execute_tool};
use serde_json::{Value, json};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-undo-{}-{tag}-{id}",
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
    let image = RgbaImage::from_pixel(width, height, Rgba(pixel));
    image.save(path).expect("write png");
}

fn open_shared_image(tag: &str, width: u32, height: u32) -> (TempDir, SharedSession) {
    let temp = TempDir::new(tag);
    let path = temp.path().join("sample.png");
    write_png(&path, width, height, [180, 120, 80, 255]);
    let session: SharedSession = Arc::new(Mutex::new(None));
    let opened = execute_tool(
        &session,
        "open_image",
        &json!({ "path": path.to_string_lossy() }),
    );
    assert_eq!(opened["ok"], true, "open_image failed: {opened}");
    (temp, session)
}

fn assert_ok(value: &Value) {
    assert_eq!(value["ok"], true, "expected ok result: {value}");
}

#[test]
fn executor_adjust_exposure_records_undo_entry() {
    let (_temp, session) = open_shared_image("exposure", 8, 8);
    let adjusted = execute_tool(&session, "adjust_exposure", &json!({ "ev": 1.0 }));
    assert_ok(&adjusted);

    let guard = session.lock().unwrap();
    let edit_session = guard.as_ref().expect("共享会话已打开图片");
    assert_eq!(edit_session.params().exposure_ev, 1.0);
    assert_eq!(edit_session.history().undo_len(), 1);
    assert!(edit_session.can_undo());
}

#[test]
fn executor_crop_and_rotate_record_undo_entries() {
    let (_temp, session) = open_shared_image("crop-rotate", 20, 10);
    assert_ok(&execute_tool(&session, "rotate", &json!({ "degrees": 90.0 })));
    assert_ok(&execute_tool(
        &session,
        "crop",
        &json!({ "x": 0, "y": 0, "width": 5, "height": 5 }),
    ));

    let mut guard = session.lock().unwrap();
    let edit_session = guard.as_mut().expect("共享会话已打开图片");
    assert_eq!(edit_session.params().rotation_degrees, 90.0);
    assert_eq!(edit_session.params().crop, Some(Crop::new(0, 0, 5, 5)));
    assert_eq!(edit_session.history().undo_len(), 2);

    assert!(edit_session.undo());
    assert_eq!(edit_session.params().rotation_degrees, 90.0);
    assert_eq!(edit_session.params().crop, None);
    assert_eq!(edit_session.history().undo_len(), 1);

    assert!(edit_session.undo());
    assert_eq!(edit_session.params().rotation_degrees, 0.0);
    assert_eq!(edit_session.params().crop, None);
    assert!(!edit_session.can_undo());
}

#[test]
fn executor_edits_can_be_undone_in_session() {
    let (_temp, session) = open_shared_image("multi-undo", 8, 8);
    assert_ok(&execute_tool(&session, "adjust_exposure", &json!({ "ev": 1.0 })));
    assert_ok(&execute_tool(
        &session,
        "adjust_white_balance",
        &json!({ "temperature_k": 8000.0, "tint": 0.25 }),
    ));

    let mut guard = session.lock().unwrap();
    let edit_session = guard.as_mut().expect("共享会话已打开图片");
    assert_eq!(edit_session.history().undo_len(), 2);
    assert_eq!(edit_session.params().exposure_ev, 1.0);
    assert_eq!(edit_session.params().temperature_k, 8000.0);
    assert_eq!(edit_session.params().tint, 0.25);

    assert!(edit_session.undo());
    assert_eq!(edit_session.params().exposure_ev, 1.0);
    assert_eq!(edit_session.params().temperature_k, 6500.0);
    assert_eq!(edit_session.params().tint, 0.0);
    assert_eq!(edit_session.history().redo_len(), 1);

    assert!(edit_session.undo());
    assert_eq!(edit_session.params().exposure_ev, 0.0);
    assert!(!edit_session.can_undo());

    assert!(edit_session.redo());
    assert_eq!(edit_session.params().exposure_ev, 1.0);
    assert!(edit_session.redo());
    assert_eq!(edit_session.params().temperature_k, 8000.0);
    assert_eq!(edit_session.params().tint, 0.25);
}

#[test]
fn executor_white_balance_records_undo_entry() {
    let (_temp, session) = open_shared_image("white-balance", 8, 8);
    assert_ok(&execute_tool(
        &session,
        "adjust_white_balance",
        &json!({ "temperature_k": 4200.0, "tint": -0.25 }),
    ));

    let mut guard = session.lock().unwrap();
    let edit_session = guard.as_mut().expect("共享会话已打开图片");
    assert_eq!(edit_session.params().temperature_k, 4200.0);
    assert_eq!(edit_session.params().tint, -0.25);
    assert_eq!(edit_session.history().undo_len(), 1);

    assert!(edit_session.undo());
    assert_eq!(edit_session.params().temperature_k, 6500.0);
    assert_eq!(edit_session.params().tint, 0.0);
    assert!(!edit_session.can_undo());
}
