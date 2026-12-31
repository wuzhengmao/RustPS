//! 保存辅助纯函数：建议文件名与另存为对话框默认值。

use std::path::{Path, PathBuf};

/// 由原文件名生成建议的保存文件名：`{stem}-edited.png`，空主干回退 `image`。
pub fn suggested_save_name(original_name: &str) -> String {
    let stem = Path::new(original_name)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .unwrap_or("image");
    format!("{stem}-edited.png")
}

/// 另存为对话框的默认目录与文件名：目录取原图父目录（非空）否则 `fallback_dir`。
pub fn save_dialog_defaults(
    original_path: Option<&Path>,
    fallback_dir: &Path,
) -> (PathBuf, String) {
    let dir = original_path
        .and_then(Path::parent)
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| fallback_dir.to_path_buf());
    let name = original_path
        .and_then(Path::file_name)
        .and_then(|name| name.to_str())
        .map(suggested_save_name)
        .unwrap_or_else(|| suggested_save_name("image"));
    (dir, name)
}
