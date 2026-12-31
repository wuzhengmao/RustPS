//! Image editing engine: pure operations on an [`ImageDocument`].

pub mod crop;
pub mod curve;
pub mod cutout;
pub mod detail;
pub mod erase;
pub mod exposure;
pub mod filter;
pub mod history;
pub mod image;
pub mod levels;
pub mod region;
pub mod session;
pub mod tone;
pub mod white_balance;

pub use crop::{Crop, Rotation};
pub use curve::{Curve, apply_curve, build_curve_lut, validate_curve};
pub use cutout::{
    Cutout, DEFAULT_TOLERANCE, MAX_FEATHER, MAX_TOLERANCE, apply_cutout, background_mask,
    border_reference_color, feather_alpha, validate_cutout,
};
pub use detail::{
    Detail, MAX_DENOISE_STRENGTH, MAX_SHARPEN_AMOUNT, apply_detail, validate_detail,
};
pub use erase::{EraseRegion, erase_region, validate_erase_region};
pub use exposure::Exposure;
pub use filter::{FilterPreset, apply_filter};
pub use history::{DEFAULT_HISTORY_LIMIT, EditHistory, HistoryEntry, describe_change};
pub use image::ImageDocument;
pub use levels::{Levels, apply_levels, validate_levels};
pub use region::{
    MAX_REGION_FEATHER, MAX_REGION_LAYERS, REGION_EXPOSURE_MAX, REGION_EXPOSURE_MIN,
    REGION_TEMPERATURE_MAX_K, REGION_TEMPERATURE_MIN_K, REGION_TEMPERATURE_NEUTRAL_K,
    REGION_TINT_MAX, REGION_TINT_MIN, RegionLayer, RegionShape, apply_region_layers,
    region_alpha, validate_region_layer,
};
pub use session::{EditParams, EditSession};
pub use tone::{TONE_MAX, TONE_MIN, TONE_STEP, ToneMapping, apply_tone_mapping, validate_tone};
pub use white_balance::WhiteBalance;

use anyhow::Result;

/// A single edit operation that can be applied to an image document.
pub trait ImageOperation {
    /// Stable operation name.
    fn name(&self) -> &'static str;

    /// Apply the operation to `image` in place.
    fn apply(&self, image: &mut ImageDocument) -> Result<()>;
}
