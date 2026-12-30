use anyhow::Result;

use super::image::ImageDocument;
use super::ImageOperation;

/// White balance: colour temperature in kelvin (6500 K is neutral) and green/magenta tint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WhiteBalance {
    pub temperature_k: f32,
    pub tint: f32,
}

impl Default for WhiteBalance {
    fn default() -> Self {
        Self {
            temperature_k: 6500.0,
            tint: 0.0,
        }
    }
}

impl WhiteBalance {
    pub const fn new(temperature_k: f32, tint: f32) -> Self {
        Self {
            temperature_k,
            tint,
        }
    }
}

impl ImageOperation for WhiteBalance {
    fn name(&self) -> &'static str {
        "white_balance"
    }

    fn apply(&self, _image: &mut ImageDocument) -> Result<()> {
        // TODO: derive per-channel gains from temperature_k and tint, then apply them.
        Ok(())
    }
}
