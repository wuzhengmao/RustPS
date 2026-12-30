use anyhow::Result;

use super::image::ImageDocument;
use super::ImageOperation;

/// Exposure compensation in stops (EV): positive brightens, negative darkens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Exposure {
    pub ev: f32,
}

impl Exposure {
    pub const fn new(ev: f32) -> Self {
        Self { ev }
    }
}

impl ImageOperation for Exposure {
    fn name(&self) -> &'static str {
        "exposure"
    }

    fn apply(&self, _image: &mut ImageDocument) -> Result<()> {
        // TODO: scale linear-light RGB values by 2^self.ev.
        Ok(())
    }
}
