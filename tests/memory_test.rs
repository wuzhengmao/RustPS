use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use rustps::llm::memory::{
    MEMORY_PROMPT_PREFIX, load_memory_from, memory_path_for, memory_prompt, normalize_memory_notes,
    save_memory_to,
};
use rustps::settings::SettingsPlatform;
use serde_json::json;

fn env_from<const N: usize>(pairs: [(&str, &str); N]) -> impl Fn(&str) -> Option<OsString> {
    let map: HashMap<String, String> = pairs
        .into_iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect();
    move |key| map.get(key).map(OsString::from)
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-memory-{}-{tag}-{id}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("创建临时目录");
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

#[test]
fn normalize_memory_notes_splits_and_trims() {
    let notes = normalize_memory_notes("  喜欢明亮 \n\n 避免过曝\t\r\n喜欢明亮\n");
    assert_eq!(
        notes,
        vec![
            "喜欢明亮".to_string(),
            "避免过曝".to_string(),
            "喜欢明亮".to_string(),
        ],
        "应逐行 trim、丢弃空行并保留重复条目"
    );
    assert!(normalize_memory_notes("").is_empty());
    assert!(normalize_memory_notes(" \n\n\t\n").is_empty());
}

#[test]
fn memory_prompt_empty_for_blank_notes() {
    assert_eq!(memory_prompt(""), "");
    assert_eq!(memory_prompt("   \n\n\t  "), "");
    assert_eq!(memory_prompt("\r\n\n"), "");
}

#[test]
fn memory_prompt_lists_entries() {
    assert_eq!(MEMORY_PROMPT_PREFIX, "用户长期偏好与约定（请在修图时遵循）：");
    let prompt = memory_prompt("  喜欢明亮通透的风格\n\n避免过曝  \n喜欢明亮通透的风格");
    assert_eq!(
        prompt,
        format!(
            "\n\n{MEMORY_PROMPT_PREFIX}\n- 喜欢明亮通透的风格\n- 避免过曝\n- 喜欢明亮通透的风格"
        )
    );
    assert!(prompt.starts_with("\n\n用户长期偏好与约定"), "{prompt}");
}

#[test]
fn memory_load_from_missing_file_is_empty() {
    let dir = TempDir::new("missing");
    let missing = dir.path().join("nested").join("memory.json");
    assert_eq!(load_memory_from(&missing), "");
}

#[test]
fn memory_save_roundtrip() {
    let dir = TempDir::new("roundtrip");
    let path = dir.path().join("nested").join("config").join("memory.json");
    assert!(!path.parent().unwrap().exists());

    let notes = "喜欢明亮通透的风格\n避免过度锐化";
    save_memory_to(&path, notes).expect("保存记忆应自动创建父目录");
    assert!(path.exists());
    assert_eq!(load_memory_from(&path), notes);

    let raw = std::fs::read_to_string(&path).unwrap();
    let value: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(value, json!({ "notes": notes }));
    assert!(raw.contains('\n'), "应使用格式化 JSON：{raw}");

    // 空记忆也能往返保存与读取
    save_memory_to(&path, "").expect("保存空记忆");
    assert_eq!(load_memory_from(&path), "");

    // memory.json 与 settings.json 位于同一配置目录
    assert_eq!(
        memory_path_for(
            SettingsPlatform::Windows,
            env_from([("APPDATA", "/tmp/x")])
        ),
        Some(PathBuf::from("/tmp/x/RustPS/memory.json"))
    );
    assert_eq!(
        memory_path_for(SettingsPlatform::Windows, env_from([])),
        None
    );
    assert_eq!(
        memory_path_for(
            SettingsPlatform::Other,
            env_from([("XDG_CONFIG_HOME", "/tmp/y")])
        ),
        Some(PathBuf::from("/tmp/y/rustps/memory.json"))
    );
    assert_eq!(
        memory_path_for(
            SettingsPlatform::Other,
            env_from([("XDG_CONFIG_HOME", ""), ("HOME", "/tmp/h")])
        ),
        Some(PathBuf::from("/tmp/h/.config/rustps/memory.json"))
    );
    assert_eq!(
        memory_path_for(
            SettingsPlatform::Other,
            env_from([("XDG_CONFIG_HOME", "relative/cfg"), ("HOME", "/tmp/h")])
        ),
        Some(PathBuf::from("/tmp/h/.config/rustps/memory.json"))
    );
    assert_eq!(
        memory_path_for(SettingsPlatform::Other, env_from([("HOME", "/tmp/h")])),
        Some(PathBuf::from("/tmp/h/.config/rustps/memory.json"))
    );
    assert_eq!(
        memory_path_for(SettingsPlatform::Other, env_from([])),
        None
    );
}

#[test]
fn memory_load_from_invalid_file_is_empty() {
    let dir = TempDir::new("invalid");
    let cases = [
        "",
        "not json",
        "{",
        "[]",
        "null",
        "{\"notes\": 123}",
        "{\"other\": \"x\"}",
    ];
    for (index, contents) in cases.iter().enumerate() {
        let path = dir.path().join(format!("invalid-{index}.json"));
        std::fs::write(&path, contents).unwrap();
        assert_eq!(
            load_memory_from(&path),
            "",
            "内容 {contents:?} 应视为无记忆"
        );
    }
}
