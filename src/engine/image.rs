use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};
use image::RgbaImage;

/// In-memory representation of the image currently being edited.
#[derive(Debug, Clone)]
pub struct ImageDocument {
    /// Path the image was loaded from (or last saved to), if any.
    pub path: Option<PathBuf>,
    /// Display name, usually the file name.
    pub name: String,
    /// Decoded pixels in RGBA8.
    pub pixels: RgbaImage,
}

impl ImageDocument {
    /// Wrap already-decoded RGBA8 pixels as a document.
    pub fn new(pixels: RgbaImage, name: impl Into<String>) -> Self {
        Self {
            path: None,
            name: name.into(),
            pixels,
        }
    }

    /// Load and decode an image file from disk.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let decoded = image::open(path)
            .with_context(|| format!("failed to open image {}", path.display()))?;
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled".to_owned());
        Ok(Self {
            path: Some(path.to_path_buf()),
            name,
            pixels: decoded.to_rgba8(),
        })
    }

    /// Encode and write the current pixels to disk.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        self.pixels
            .save(path)
            .with_context(|| format!("failed to save image {}", path.display()))
    }

    pub fn width(&self) -> u32 {
        self.pixels.width()
    }

    pub fn height(&self) -> u32 {
        self.pixels.height()
    }

    pub fn dimensions(&self) -> (u32, u32) {
        (self.width(), self.height())
    }
}

/// 把 RGBA8 像素写出到 `path`；JPEG 扩展名（忽略大小写）转为 RGB 保存以丢弃 alpha。
pub fn save_rgba(image: &image::RgbaImage, path: &std::path::Path) -> Result<(), String> {
    let is_jpeg = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("jpg") || extension.eq_ignore_ascii_case("jpeg")
        });
    if is_jpeg {
        image::DynamicImage::ImageRgba8(image.clone())
            .to_rgb8()
            .save(path)
            .map_err(|error| format!("保存图片失败：{error}"))
    } else {
        image
            .save(path)
            .map_err(|error| format!("保存图片失败：{error}"))
    }
}
