//! MCP tool parameter definitions and their mapping onto engine operations.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::engine::{Crop, Exposure, Rotation, WhiteBalance};

/// Parameters for the `adjust_exposure` tool.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ExposureParams {
    /// Exposure compensation in stops (EV). Positive values brighten, negative values darken.
    pub ev: f32,
}

impl ExposureParams {
    pub fn into_operation(self) -> Exposure {
        Exposure::new(self.ev)
    }
}

/// Parameters for the `crop` tool.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CropParams {
    /// Left edge of the crop rectangle, in pixels.
    pub x: u32,
    /// Top edge of the crop rectangle, in pixels.
    pub y: u32,
    /// Width of the crop rectangle, in pixels.
    pub width: u32,
    /// Height of the crop rectangle, in pixels.
    pub height: u32,
}

impl CropParams {
    pub fn into_operation(self) -> Crop {
        Crop::new(self.x, self.y, self.width, self.height)
    }
}

/// Parameters for the `rotate` tool.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RotateParams {
    /// Clockwise rotation angle in degrees.
    pub degrees: f32,
}

impl RotateParams {
    pub fn into_operation(self) -> Rotation {
        Rotation::new(self.degrees)
    }
}

/// Parameters for the `adjust_white_balance` tool.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct WhiteBalanceParams {
    /// Colour temperature in kelvin (6500 is neutral; higher is warmer, lower is cooler).
    pub temperature_k: f32,
    /// Green/magenta tint, 0.0 is neutral.
    #[serde(default)]
    pub tint: f32,
}

impl WhiteBalanceParams {
    pub fn into_operation(self) -> WhiteBalance {
        WhiteBalance::new(self.temperature_k, self.tint)
    }
}
