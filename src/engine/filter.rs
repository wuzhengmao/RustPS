//! 滤镜预设：纯函数逐像素处理 RGBA 图像，不依赖 GPUI。

use image::RgbaImage;
use serde::{Deserialize, Serialize};

/// 滤镜预设。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FilterPreset {
    /// 原图（不处理）。
    #[default]
    None,
    /// 黑白。
    BlackWhite,
    /// 怀旧（棕褐色）。
    Sepia,
    /// 暖调。
    Warm,
    /// 冷调。
    Cool,
    /// 鲜艳（提高饱和度）。
    Vivid,
}

/// 全部预设，按界面显示顺序排列。
pub const ALL: [FilterPreset; 6] = [
    FilterPreset::None,
    FilterPreset::BlackWhite,
    FilterPreset::Sepia,
    FilterPreset::Warm,
    FilterPreset::Cool,
    FilterPreset::Vivid,
];

impl FilterPreset {
    /// 全部预设（与模块级 [`ALL`] 相同）。
    pub const ALL: [FilterPreset; 6] = ALL;

    /// 稳定的小写标识（用于参数 JSON、MCP 与界面元素 id）。
    pub fn id(&self) -> &'static str {
        match self {
            FilterPreset::None => "none",
            FilterPreset::BlackWhite => "black_white",
            FilterPreset::Sepia => "sepia",
            FilterPreset::Warm => "warm",
            FilterPreset::Cool => "cool",
            FilterPreset::Vivid => "vivid",
        }
    }

    /// 中文显示名称。
    pub fn display_name(&self) -> &'static str {
        match self {
            FilterPreset::None => "原图",
            FilterPreset::BlackWhite => "黑白",
            FilterPreset::Sepia => "怀旧",
            FilterPreset::Warm => "暖调",
            FilterPreset::Cool => "冷调",
            FilterPreset::Vivid => "鲜艳",
        }
    }

    /// 按小写 id 解析预设；未知 id 返回 None。
    pub fn from_id(id: &str) -> Option<FilterPreset> {
        ALL.into_iter().find(|preset| preset.id() == id)
    }
}

fn clamp_channel(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

/// 按预设公式对图像逐像素应用滤镜；尺寸与 alpha 通道保持不变。
pub fn apply_filter(image: &RgbaImage, preset: FilterPreset) -> RgbaImage {
    if preset == FilterPreset::None {
        return image.clone();
    }
    let mut output = image.clone();
    for (source, target) in image.pixels().zip(output.pixels_mut()) {
        let r = f32::from(source[0]);
        let g = f32::from(source[1]);
        let b = f32::from(source[2]);
        let luma = 0.299 * r + 0.587 * g + 0.114 * b;
        let (nr, ng, nb) = match preset {
            FilterPreset::None => (r, g, b),
            FilterPreset::BlackWhite => (luma, luma, luma),
            FilterPreset::Sepia => (
                0.393 * r + 0.769 * g + 0.189 * b,
                0.349 * r + 0.686 * g + 0.168 * b,
                0.272 * r + 0.534 * g + 0.131 * b,
            ),
            FilterPreset::Warm => (1.08 * r + 8.0, g, 0.92 * b),
            FilterPreset::Cool => (0.92 * r, g, 1.08 * b + 8.0),
            FilterPreset::Vivid => (
                luma + (r - luma) * 1.35,
                luma + (g - luma) * 1.35,
                luma + (b - luma) * 1.35,
            ),
        };
        target[0] = clamp_channel(nr);
        target[1] = clamp_channel(ng);
        target[2] = clamp_channel(nb);
        target[3] = source[3];
    }
    output
}
