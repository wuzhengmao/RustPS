//! 非破坏性编辑会话：保留原图与编辑参数，按需重新渲染显示用文档。

use anyhow::Result;

use super::crop::{Crop, Rotation, normalize_rotation, rotated_dimensions, validate_crop};
use super::exposure::{Exposure, validate_ev};
use super::image::ImageDocument;
use super::ImageOperation;

/// 当前生效的编辑参数（绝对参数，不累加）。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EditParams {
    /// 相对原图的曝光补偿（EV），范围 -5.0..=5.0，默认 0.0。
    pub exposure_ev: f32,
    /// 相对原图的顺时针旋转角度，规范化到 [0, 360)，默认 0.0。
    pub rotation_degrees: f32,
    /// 旋转后图像坐标系中的裁剪矩形，默认 None。
    pub crop: Option<Crop>,
}

/// 非破坏性编辑会话：`original` 永不修改，`render` 每次都从原图按参数重渲染。
#[derive(Debug, Clone)]
pub struct EditSession {
    original: ImageDocument,
    params: EditParams,
}

impl EditSession {
    pub fn new(original: ImageDocument) -> Self {
        Self {
            original,
            params: EditParams::default(),
        }
    }

    pub fn original(&self) -> &ImageDocument {
        &self.original
    }

    pub fn params(&self) -> EditParams {
        self.params
    }

    pub fn set_exposure(&mut self, ev: f32) -> Result<()> {
        validate_ev(ev)?;
        self.params.exposure_ev = ev;
        Ok(())
    }

    /// 设置顺时针旋转角度：非有限值返回错误；角度变化时清空裁剪区域。
    pub fn set_rotation(&mut self, degrees: f32) -> Result<()> {
        let normalized = normalize_rotation(degrees)?;
        if (normalized - self.params.rotation_degrees).abs() < 1e-6 {
            return Ok(());
        }
        self.params.rotation_degrees = normalized;
        self.params.crop = None;
        Ok(())
    }

    /// 设置裁剪矩形（按当前旋转后的尺寸校验），不合法时返回错误且不改动参数。
    pub fn set_crop(&mut self, crop: Option<Crop>) -> Result<()> {
        match crop {
            None => {
                self.params.crop = None;
                Ok(())
            }
            Some(crop) => {
                let (width, height) = self.original.dimensions();
                let (rotated_width, rotated_height) =
                    rotated_dimensions(width, height, self.params.rotation_degrees);
                validate_crop(crop, rotated_width, rotated_height)?;
                self.params.crop = Some(crop);
                Ok(())
            }
        }
    }

    pub fn render(&self) -> ImageDocument {
        let mut rendered = self.original.clone();
        // 参数只经 set_* 校验后写入，apply 不会失败；按固定顺序渲染。
        let _ = Rotation::new(self.params.rotation_degrees).apply(&mut rendered);
        if let Some(crop) = self.params.crop {
            let _ = crop.apply(&mut rendered);
        }
        let _ = Exposure::new(self.params.exposure_ev).apply(&mut rendered);
        rendered
    }
}
