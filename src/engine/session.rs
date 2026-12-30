//! 非破坏性编辑会话：保留原图与编辑参数，按需重新渲染显示用文档。

use anyhow::Result;

use super::exposure::{validate_ev, Exposure};
use super::image::ImageDocument;
use super::ImageOperation;

/// 当前生效的编辑参数（绝对参数，不累加）。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EditParams {
    /// 相对原图的曝光补偿（EV），范围 -5.0..=5.0，默认 0.0。
    pub exposure_ev: f32,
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

    pub fn render(&self) -> ImageDocument {
        let mut rendered = self.original.clone();
        // 参数只经 set_exposure 校验后写入，apply 不会失败。
        let _ = Exposure::new(self.params.exposure_ev).apply(&mut rendered);
        rendered
    }
}
