//! 自定义配方存储：配方快照持久化到 `recipes.json`。

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::engine::Recipe;
use crate::settings::SettingsPlatform;

/// 自定义配方文件名。
pub const RECIPES_FILE_NAME: &str = "recipes.json";
/// 最多保留的自定义配方条数。
pub const MAX_CUSTOM_RECIPES: usize = 50;
/// 未命名配方的默认名称前缀。
pub const DEFAULT_RECIPE_NAME_PREFIX: &str = "自定义 ";
/// 配方名称最大字符数。
pub const MAX_RECIPE_NAME_CHARS: usize = 24;

/// 单条自定义配方。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CustomRecipe {
    pub id: String,
    pub name: String,
    pub recipe: Recipe,
    pub updated_at: u64,
}

/// 持久化到 `recipes.json` 的自定义配方集合。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CustomRecipeStore {
    pub recipes: Vec<CustomRecipe>,
}

impl CustomRecipeStore {
    /// 下一个编号：取已有 `custom-<数字>` 的最大数字 + 1，无则 1。
    pub fn next_number(&self) -> usize {
        let max = self
            .recipes
            .iter()
            .filter_map(|recipe| recipe.id.strip_prefix("custom-"))
            .filter_map(|suffix| suffix.parse::<usize>().ok())
            .max()
            .unwrap_or(0);
        max + 1
    }

    /// 生成下一个配方 id：`custom-{数字}`。
    pub fn next_id(&self) -> String {
        format!("custom-{}", self.next_number())
    }

    /// 按 id 替换已有配方或追加；超过上限时丢弃 `updated_at` 最旧的一条。
    pub fn upsert(&mut self, recipe: CustomRecipe) {
        if let Some(existing) = self.recipes.iter_mut().find(|item| item.id == recipe.id) {
            *existing = recipe;
        } else {
            self.recipes.push(recipe);
        }
        while self.recipes.len() > MAX_CUSTOM_RECIPES {
            if let Some((position, _)) = self
                .recipes
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    a.updated_at
                        .cmp(&b.updated_at)
                        .then_with(|| a.id.cmp(&b.id))
                })
            {
                self.recipes.remove(position);
            } else {
                break;
            }
        }
    }

    /// 按 id 查找自定义配方。
    pub fn get(&self, id: &str) -> Option<&CustomRecipe> {
        self.recipes.iter().find(|recipe| recipe.id == id)
    }

    /// 按 id 删除自定义配方；返回是否删除成功。
    pub fn remove(&mut self, id: &str) -> bool {
        let Some(position) = self.recipes.iter().position(|recipe| recipe.id == id) else {
            return false;
        };
        self.recipes.remove(position);
        true
    }

    /// 按更新时间降序排列；同值时按 id 升序。
    pub fn sorted(&self) -> Vec<&CustomRecipe> {
        let mut recipes: Vec<&CustomRecipe> = self.recipes.iter().collect();
        recipes.sort_by(|a, b| {
            b.updated_at
                .cmp(&a.updated_at)
                .then_with(|| a.id.cmp(&b.id))
        });
        recipes
    }

    /// 没有自定义配方时返回 true。
    pub fn is_empty(&self) -> bool {
        self.recipes.is_empty()
    }
}

/// 默认配方名称：`自定义 {number}`。
pub fn default_recipe_name(number: usize) -> String {
    format!("{DEFAULT_RECIPE_NAME_PREFIX}{number}")
}

/// 规范化配方名称：去首尾空白，按字符截断到 24 个字符；结果为空则回退默认名称。
pub fn normalize_recipe_name(name: &str, number: usize) -> String {
    let trimmed = name.trim();
    let truncated: String = trimmed.chars().take(MAX_RECIPE_NAME_CHARS).collect();
    if truncated.is_empty() {
        default_recipe_name(number)
    } else {
        truncated
    }
}

/// 计算 `recipes.json` 路径：与 `drafts.json` 同目录规则。
pub fn recipes_path_for(
    platform: SettingsPlatform,
    env: impl Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    match platform {
        SettingsPlatform::Windows => env("APPDATA")
            .filter(|value| !value.is_empty())
            .map(|value| {
                let mut dir = value;
                dir.push("\\RustPS");
                PathBuf::from(dir).join(RECIPES_FILE_NAME)
            }),
        SettingsPlatform::Other => {
            let xdg_config_home = env("XDG_CONFIG_HOME")
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .map(|path| path.join("rustps"));
            if let Some(dir) = xdg_config_home {
                return Some(dir.join(RECIPES_FILE_NAME));
            }
            env("HOME").filter(|value| !value.is_empty()).map(|value| {
                PathBuf::from(value)
                    .join(".config")
                    .join("rustps")
                    .join(RECIPES_FILE_NAME)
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

/// 平台默认配方文件路径。
pub fn recipes_path() -> Option<PathBuf> {
    recipes_path_for(current_platform(), |key| std::env::var_os(key))
}

/// 从指定路径加载自定义配方；缺失、损坏或格式不符时回落空集合，不 panic。
pub fn load_from(path: &Path) -> CustomRecipeStore {
    let Ok(text) = fs::read_to_string(path) else {
        return CustomRecipeStore::default();
    };
    serde_json::from_str::<CustomRecipeStore>(&text).unwrap_or_default()
}

/// 以格式化 JSON 保存自定义配方到指定路径，自动创建父目录。
pub fn save_to(path: &Path, store: &CustomRecipeStore) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(store).map_err(io::Error::other)?;
    fs::write(path, json)
}
