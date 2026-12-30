use anyhow::Result;

use super::image::ImageDocument;
use super::ImageOperation;

/// Rectangular crop in image pixel coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Crop {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Crop {
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

impl ImageOperation for Crop {
    fn name(&self) -> &'static str {
        "crop"
    }

    fn apply(&self, _image: &mut ImageDocument) -> Result<()> {
        // TODO: validate the rectangle against the image bounds and crop the RGBA buffer.
        Ok(())
    }
}

/// Clockwise rotation around the image centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rotation {
    pub degrees: f32,
}

impl Rotation {
    pub const fn new(degrees: f32) -> Self {
        Self { degrees }
    }
}

impl ImageOperation for Rotation {
    fn name(&self) -> &'static str {
        "rotate"
    }

    fn apply(&self, _image: &mut ImageDocument) -> Result<()> {
        // TODO: rotate the RGBA buffer, expanding the canvas for non-multiples of 90 degrees.
        Ok(())
    }
}
