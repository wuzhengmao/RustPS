//! Image editing engine: pure operations on an [`ImageDocument`].

pub mod background_blur;
pub mod beauty;
pub mod body;
pub mod crop;
pub mod curve;
pub mod cutout;
pub mod detail;
pub mod erase;
pub mod exposure;
pub mod face;
pub mod face_shape;
pub mod filter;
pub mod history;
pub mod image;
pub mod levels;
pub mod makeup;
pub mod mesh;
pub mod portrait;
pub mod recipe;
pub mod recommend;
pub mod region;
pub mod session;
pub mod tone;
pub mod white_balance;

pub use background_blur::{
    BackgroundBlur, MAX_BLUR_RADIUS, MAX_BLUR_STRENGTH, apply_background_blur, blur_radius,
    validate_background_blur,
};
pub use beauty::{SkinBeauty, apply_beauty, feather_radius, validate_beauty};
pub use body::{
    BodyBounds, BodyShape, NeckAnchor, apply_body_shape, body_mask_bounds, body_warp_displacement,
    neck_anchor, validate_body_shape,
};
pub use crop::{Crop, Rotation};
pub use curve::{Curve, apply_curve, build_curve_lut, validate_curve};
pub use cutout::{
    Cutout, DEFAULT_TOLERANCE, MAX_FEATHER, MAX_TOLERANCE, apply_cutout, background_mask,
    border_reference_color, feather_alpha, validate_cutout,
};
pub use detail::{Detail, MAX_DENOISE_STRENGTH, MAX_SHARPEN_AMOUNT, apply_detail, validate_detail};
pub use erase::{EraseRegion, erase_region, validate_erase_region};
pub use exposure::Exposure;
pub use face::{
    FACE_NMS_THRESHOLD, FACE_SCORE_THRESHOLD, Face, YUNET_INPUT_SIZE, decode_yunet_stride,
    detect_faces, nms_faces, preprocess_yunet, scale_faces,
};
pub use face_shape::{FaceShape, apply_face_shape, face_warp_displacement, validate_face_shape};
pub use filter::{FilterPreset, apply_filter};
pub use history::{DEFAULT_HISTORY_LIMIT, EditHistory, HistoryEntry, describe_change};
pub use image::{ImageDocument, save_rgba};
pub use levels::{Levels, apply_levels, validate_levels};
pub use makeup::{Makeup, apply_makeup, validate_makeup};
pub use mesh::{MeshPoints, MeshWarp};
pub use portrait::{person_mask, person_mask_coverage, skin_mask, upsample_mask};
pub use recipe::{Recipe, RecipeId};
pub use recommend::{
    RECOMMEND_ASPECT_SPAN, RECOMMEND_ASPECT_TARGET, RECOMMEND_CHIN_SPAN, RECOMMEND_CHIN_TARGET,
    RECOMMEND_EYE_HEIGHT_SPAN, RECOMMEND_EYE_HEIGHT_TARGET, RECOMMEND_EYE_SPACING_SPAN,
    RECOMMEND_EYE_SPACING_TARGET, RECOMMEND_MOUTH_WIDTH_SPAN, RECOMMEND_MOUTH_WIDTH_TARGET,
    RECOMMEND_NOSE_RATIO_SPAN, RECOMMEND_NOSE_RATIO_TARGET, RECOMMEND_PHILTRUM_SPAN,
    RECOMMEND_PHILTRUM_TARGET, RECOMMEND_STEP, merge_recommendation, recommend_face_shape,
};
pub use region::{
    MAX_REGION_FEATHER, MAX_REGION_LAYERS, REGION_EXPOSURE_MAX, REGION_EXPOSURE_MIN,
    REGION_TEMPERATURE_MAX_K, REGION_TEMPERATURE_MIN_K, REGION_TEMPERATURE_NEUTRAL_K,
    REGION_TINT_MAX, REGION_TINT_MIN, RegionLayer, RegionShape, apply_region_layers, region_alpha,
    validate_region_layer,
};
pub use session::{EditCheckpoint, EditParams, EditSession};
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
