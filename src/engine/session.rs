//! 非破坏性编辑会话：保留原图与编辑参数，按需重新渲染显示用文档。

use anyhow::Result;

use super::crop::{Crop, Rotation, normalize_rotation, rotated_dimensions, validate_crop};
use super::exposure::{Exposure, validate_ev};
use super::image::ImageDocument;
use super::white_balance::{WhiteBalance, validate_white_balance};
use super::ImageOperation;

/// 当前生效的编辑参数（绝对参数，不累加）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EditParams {
    /// 相对原图的曝光补偿（EV），范围 -5.0..=5.0，默认 0.0。
    pub exposure_ev: f32,
    /// 相对原图的顺时针旋转角度，规范化到 [0, 360)，默认 0.0。
    pub rotation_degrees: f32,
    /// 旋转后图像坐标系中的裁剪矩形，默认 None。
    pub crop: Option<Crop>,
    /// 色温（K），范围 2000.0..=50000.0，默认 6500.0（中性）。
    pub temperature_k: f32,
    /// 色调，范围 -1.0..=1.0，默认 0.0（中性）。
    pub tint: f32,
}

impl Default for EditParams {
    fn default() -> Self {
        Self {
            exposure_ev: 0.0,
            rotation_degrees: 0.0,
            crop: None,
            temperature_k: 6500.0,
            tint: 0.0,
        }
    }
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

    /// 设置白平衡参数：任一非法（非有限或越界）返回错误且不改动参数。
    pub fn set_white_balance(&mut self, temperature_k: f32, tint: f32) -> Result<()> {
        validate_white_balance(temperature_k, tint)?;
        if self.params.temperature_k == temperature_k && self.params.tint == tint {
            return Ok(());
        }
        self.params.temperature_k = temperature_k;
        self.params.tint = tint;
        Ok(())
    }

    /// 由原图估算白平衡参数并写入；失败时返回错误且不改动参数。
    pub fn auto_white_balance(&mut self) -> Result<()> {
        let estimate = WhiteBalance::auto_from(&self.original)?;
        self.set_white_balance(estimate.temperature_k, estimate.tint)
    }

    pub fn render(&self) -> ImageDocument {
        let mut rendered = self.original.clone();
        // 参数只经 set_* 校验后写入，apply 不会失败；按固定顺序渲染。
        let _ = Rotation::new(self.params.rotation_degrees).apply(&mut rendered);
        if let Some(crop) = self.params.crop {
            let _ = crop.apply(&mut rendered);
        }
        let _ = Exposure::new(self.params.exposure_ev).apply(&mut rendered);
        let _ = WhiteBalance::new(self.params.temperature_k, self.params.tint).apply(&mut rendered);
        rendered
    }
}
