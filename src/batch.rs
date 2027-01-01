//! 批量处理：把同一套编辑参数或配方套用到目录中的受支持图片。

use std::fs;
use std::path::{Path, PathBuf};

use crate::engine::{EditParams, EditSession, ImageDocument, RecipeId, save_rgba};

/// 默认输出文件名后缀。
pub const DEFAULT_SUFFIX: &str = "_edited";
/// 规范化后的后缀最大字符数。
pub const MAX_SUFFIX_CHARS: usize = 32;

/// 批量处理的参数来源：当前编辑参数或某个内置配方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchSource {
    Current,
    Recipe(RecipeId),
}

impl BatchSource {
    /// 参数来源标识：`current` 或 `recipe-{配方 id}`。
    pub fn id(self) -> String {
        match self {
            BatchSource::Current => "current".to_string(),
            BatchSource::Recipe(id) => format!("recipe-{}", id.id()),
        }
    }

    /// 参数来源的展示名称。
    pub fn label(self) -> String {
        match self {
            BatchSource::Current => "当前编辑参数".to_string(),
            BatchSource::Recipe(id) => format!("配方：{}", id.label()),
        }
    }

    /// 解析出要套用的完整编辑参数：当前参数原样返回，配方只取五项人像参数。
    pub fn params(self, current: EditParams) -> EditParams {
        match self {
            BatchSource::Current => current,
            BatchSource::Recipe(id) => {
                let recipe = id.recipe();
                EditParams {
                    beauty: recipe.beauty,
                    face_shape: recipe.face_shape,
                    body: recipe.body,
                    makeup: recipe.makeup,
                    background_blur: recipe.background_blur,
                    ..EditParams::default()
                }
            }
        }
    }
}

/// 规范化文件名后缀：去首尾空白、非法字符换下划线、去尾部点与空格、截断到 32 字符，
/// 结果为空时回落默认后缀。
pub fn normalize_suffix(input: &str) -> String {
    let mut cleaned = String::with_capacity(input.len());
    for ch in input.trim().chars() {
        let mapped = if ch.is_control()
            || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
        {
            '_'
        } else {
            ch
        };
        cleaned.push(mapped);
    }
    let trimmed = cleaned.trim_end_matches(['.', ' ']);
    let truncated: String = trimmed.chars().take(MAX_SUFFIX_CHARS).collect();
    if truncated.is_empty() {
        DEFAULT_SUFFIX.to_string()
    } else {
        truncated
    }
}

/// 批量输出文件名：原文件名主干 + 规范化后缀 + 原扩展名（无扩展名用 `png`）。
pub fn output_file_name(input: &Path, suffix: &str) -> String {
    let stem = input
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| "image".to_string());
    let extension = input
        .extension()
        .map(|extension| extension.to_string_lossy().into_owned())
        .unwrap_or_else(|| "png".to_string());
    format!("{stem}{}.{extension}", normalize_suffix(suffix))
}

/// 非递归收集目录中的受支持图片，按文件名小写升序排序；目录不存在或不可读返回空列表。
pub fn collect_batch_inputs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && crate::app::is_image_path(path))
        .collect();
    paths.sort_by_key(|path| {
        path.file_name()
            .map(|name| name.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    });
    paths
}

/// 单张图片的处理结果。
#[derive(Debug, Clone, PartialEq)]
pub struct BatchItemResult {
    pub input: PathBuf,
    pub output: Option<PathBuf>,
    pub ok: bool,
    pub error: Option<String>,
}

/// 一次批量处理的汇总结果。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BatchReport {
    pub total: usize,
    pub items: Vec<BatchItemResult>,
    pub canceled: bool,
    pub error: Option<String>,
}

impl BatchReport {
    /// 成功处理的张数。
    pub fn succeeded(&self) -> usize {
        self.items.iter().filter(|item| item.ok).count()
    }

    /// 处理失败的张数。
    pub fn failed(&self) -> usize {
        self.items.iter().filter(|item| !item.ok).count()
    }
}

/// 处理单张图片：打开原图、恢复参数、渲染并保存到输出路径。
fn process_item(input: &Path, output: &Path, params: &EditParams) -> Result<(), String> {
    let document = ImageDocument::open(input).map_err(|error| format!("打开失败：{error}"))?;
    let mut session = EditSession::new(document);
    session
        .restore_params(*params)
        .map_err(|error| format!("参数不适用：{error}"))?;
    let rendered = session.render();
    save_rgba(&rendered.pixels, output)
}

/// 逐张处理输入图片；单张失败记录错误并继续，取消在下一张开始前生效。
pub fn run_batch<F: FnMut(usize, usize), C: Fn() -> bool>(
    inputs: &[PathBuf],
    output_dir: &Path,
    suffix: &str,
    params: &EditParams,
    mut on_progress: F,
    should_cancel: C,
) -> BatchReport {
    let mut report = BatchReport {
        total: inputs.len(),
        ..BatchReport::default()
    };
    if let Err(error) = fs::create_dir_all(output_dir) {
        report.error = Some(format!("无法创建输出目录：{error}"));
        return report;
    }
    let mut done = 0usize;
    for input in inputs {
        if should_cancel() {
            report.canceled = true;
            break;
        }
        let output = output_dir.join(output_file_name(input, suffix));
        match process_item(input, &output, params) {
            Ok(()) => report.items.push(BatchItemResult {
                input: input.clone(),
                output: Some(output),
                ok: true,
                error: None,
            }),
            Err(error) => report.items.push(BatchItemResult {
                input: input.clone(),
                output: None,
                ok: false,
                error: Some(error),
            }),
        }
        done += 1;
        on_progress(done, inputs.len());
    }
    report
}
