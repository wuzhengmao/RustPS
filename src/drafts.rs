//! 草稿存储：修图参数快照 + 对话消息，持久化到 `drafts.json`。

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::chat_sessions::SessionMessage;
use crate::engine::EditParams;
use crate::settings::SettingsPlatform;

/// 草稿文件名。
pub const DRAFTS_FILE_NAME: &str = "drafts.json";
/// 最多保留的草稿条数。
pub const MAX_DRAFTS: usize = 50;

/// 单个草稿：参数快照与对话消息。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Draft {
    pub id: String,
    pub title: String,
    pub image_path: String,
    pub params: EditParams,
    pub messages: Vec<SessionMessage>,
    pub updated_at: u64,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            id: String::new(),
            title: String::new(),
            image_path: String::new(),
            params: EditParams::default(),
            messages: Vec::new(),
            updated_at: 0,
        }
    }
}

/// 持久化到 `drafts.json` 的草稿集合。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct DraftStore {
    pub drafts: Vec<Draft>,
}

impl DraftStore {
    /// 生成下一个草稿 id：取已有 `draft-<数字>` 的最大数字 + 1。
    pub fn next_id(&self) -> String {
        let max = self
            .drafts
            .iter()
            .filter_map(|draft| draft.id.strip_prefix("draft-"))
            .filter_map(|suffix| suffix.parse::<usize>().ok())
            .max()
            .unwrap_or(0);
        format!("draft-{}", max + 1)
    }

    /// 按 id 替换已有草稿或追加；超过上限时丢弃 `updated_at` 最旧的草稿。
    pub fn upsert(&mut self, draft: Draft) {
        if let Some(existing) = self.drafts.iter_mut().find(|item| item.id == draft.id) {
            *existing = draft;
        } else {
            self.drafts.push(draft);
        }
        while self.drafts.len() > MAX_DRAFTS {
            if let Some((position, _)) = self
                .drafts
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| a.updated_at.cmp(&b.updated_at).then_with(|| a.id.cmp(&b.id)))
            {
                self.drafts.remove(position);
            } else {
                break;
            }
        }
    }

    /// 按 id 查找草稿。
    pub fn get(&self, id: &str) -> Option<&Draft> {
        self.drafts.iter().find(|draft| draft.id == id)
    }

    /// 按 id 删除草稿；返回是否删除成功。
    pub fn remove(&mut self, id: &str) -> bool {
        let Some(position) = self.drafts.iter().position(|draft| draft.id == id) else {
            return false;
        };
        self.drafts.remove(position);
        true
    }

    /// 按更新时间降序排列；同值时按 id 升序。
    pub fn sorted(&self) -> Vec<&Draft> {
        let mut drafts: Vec<&Draft> = self.drafts.iter().collect();
        drafts.sort_by(|a, b| {
            b.updated_at
                .cmp(&a.updated_at)
                .then_with(|| a.id.cmp(&b.id))
        });
        drafts
    }
}

/// 由图片路径生成草稿标题：取最后一段去掉扩展名；空或取不到时返回「草稿」。
pub fn draft_title(image_path: &str) -> String {
    let segment = image_path
        .trim()
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("");
    let stem = match segment.rsplit_once('.') {
        Some((before, _)) if !before.is_empty() => before,
        _ => segment,
    };
    let stem = stem.trim();
    if stem.is_empty() {
        "草稿".to_string()
    } else {
        stem.to_string()
    }
}

/// 计算 `drafts.json` 路径：与 `sessions.json` 同目录规则。
pub fn drafts_path_for(
    platform: SettingsPlatform,
    env: &impl Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    match platform {
        SettingsPlatform::Windows => env("APPDATA")
            .filter(|value| !value.is_empty())
            .map(|value| PathBuf::from(value).join("RustPS").join(DRAFTS_FILE_NAME)),
        SettingsPlatform::Other => {
            let xdg_config_home = env("XDG_CONFIG_HOME")
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .map(|path| path.join("rustps"));
            if let Some(dir) = xdg_config_home {
                return Some(dir.join(DRAFTS_FILE_NAME));
            }
            env("HOME").filter(|value| !value.is_empty()).map(|value| {
                PathBuf::from(value)
                    .join(".config")
                    .join("rustps")
                    .join(DRAFTS_FILE_NAME)
            })
        }
    }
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

/// 平台默认草稿文件路径。
pub fn drafts_path() -> Option<PathBuf> {
    drafts_path_for(current_platform(), &|key| std::env::var_os(key))
}

/// 从指定路径加载草稿；缺失、损坏或格式不符时回落空集合，不 panic。
pub fn load_from(path: &Path) -> DraftStore {
    let Ok(text) = fs::read_to_string(path) else {
        return DraftStore::default();
    };
    serde_json::from_str::<DraftStore>(&text).unwrap_or_default()
}

/// 以格式化 JSON 保存草稿到指定路径，自动创建父目录。
pub fn save_to(path: &Path, store: &DraftStore) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(store).map_err(io::Error::other)?;
    fs::write(path, json)
}
