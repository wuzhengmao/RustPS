//! 长期记忆：按行拆分的用户偏好提示与 `memory.json` 持久化。

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::settings::{SettingsPlatform, settings_path_for};

/// 系统提示中记忆段落的固定前缀。
pub const MEMORY_PROMPT_PREFIX: &str = "用户长期偏好与约定（请在修图时遵循）：";

/// 持久化到 `memory.json` 的内容。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct MemoryFile {
    notes: String,
}

/// 按行拆分记忆文本，去首尾空白并丢弃空行（保留重复条目）。
pub fn normalize_memory_notes(text: &str) -> Vec<String> {
    text.split('\n')
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

/// 生成系统提示中的记忆片段；无有效条目返回空串。
pub fn memory_prompt(notes: &str) -> String {
    let entries = normalize_memory_notes(notes);
    if entries.is_empty() {
        return String::new();
    }
    let mut prompt = format!("\n\n{MEMORY_PROMPT_PREFIX}");
    for entry in entries {
        prompt.push_str(&format!("\n- {entry}"));
    }
    prompt
}

fn current_platform() -> SettingsPlatform {
    #[cfg(target_os = "windows")]
    {
        SettingsPlatform::Windows
    }
    #[cfg(not(target_os = "windows"))]
    {
        SettingsPlatform::Other
    }
}

/// 配置目录（与 `settings.json` 同目录）下的 `memory.json` 路径。
pub fn memory_path_for(
    platform: SettingsPlatform,
    env: impl Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    settings_path_for(platform, env)
        .and_then(|path| path.parent().map(|parent| parent.join("memory.json")))
}

/// 从指定路径加载记忆文本；文件缺失或 JSON 非法返回空串。
pub fn load_memory_from(path: &Path) -> String {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<MemoryFile>(&text).ok())
        .map(|file| file.notes)
        .unwrap_or_default()
}

/// 从平台默认配置目录加载记忆文本。
pub fn load_memory() -> String {
    memory_path_for(current_platform(), |key| std::env::var_os(key))
        .map(|path| load_memory_from(&path))
        .unwrap_or_default()
}

/// 以格式化 JSON 保存记忆到指定路径，自动创建父目录。
pub fn save_memory_to(path: &Path, notes: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let file = MemoryFile {
        notes: notes.to_string(),
    };
    let json = serde_json::to_string_pretty(&file).map_err(io::Error::other)?;
    fs::write(path, json)
}

/// 保存记忆到平台默认配置目录。
pub fn save_memory(notes: &str) -> io::Result<()> {
    let path = memory_path_for(current_platform(), |key| std::env::var_os(key))
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "memory directory unavailable"))?;
    save_memory_to(&path, notes)
}
