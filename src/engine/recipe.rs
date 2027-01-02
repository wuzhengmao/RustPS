//! 美颜配方：5 个内置配方组合五项人像参数的绝对取值，支持一键套用与校验。

use super::background_blur::{BackgroundBlur, validate_background_blur};
use super::beauty::{SkinBeauty, validate_beauty};
use super::body::{BodyShape, validate_body_shape};
use super::face_shape::{FaceShape, validate_face_shape};
use super::makeup::{Makeup, validate_makeup};

/// 内置配方标识。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecipeId {
    Natural,
    Refined,
    Sweet,
    Contour,
    Studio,
}

impl RecipeId {
    /// 全部内置配方（顺序与面板呈现顺序一致）。
    pub const ALL: &'static [RecipeId] = &[
        RecipeId::Natural,
        RecipeId::Refined,
        RecipeId::Sweet,
        RecipeId::Contour,
        RecipeId::Studio,
    ];

    /// 稳定英文标识。
    pub fn id(self) -> &'static str {
        match self {
            RecipeId::Natural => "natural",
            RecipeId::Refined => "refined",
            RecipeId::Sweet => "sweet",
            RecipeId::Contour => "contour",
            RecipeId::Studio => "studio",
        }
    }

    /// 界面显示名。
    pub fn label(self) -> &'static str {
        match self {
            RecipeId::Natural => "自然",
            RecipeId::Refined => "精致",
            RecipeId::Sweet => "甜美",
            RecipeId::Contour => "立体",
            RecipeId::Studio => "影棚",
        }
    }

    /// 由英文标识解析配方，未知返回 `None`。
    pub fn from_id(id: &str) -> Option<RecipeId> {
        match id {
            "natural" => Some(RecipeId::Natural),
            "refined" => Some(RecipeId::Refined),
            "sweet" => Some(RecipeId::Sweet),
            "contour" => Some(RecipeId::Contour),
            "studio" => Some(RecipeId::Studio),
            _ => None,
        }
    }

    /// 该配方的内置参数。
    pub fn recipe(self) -> Recipe {
        match self {
            RecipeId::Natural => Recipe {
                beauty: SkinBeauty {
                    smooth: 0.30,
                    whiten: 0.15,
                    tone: 0.05,
                    blemish: 0.20,
                    dark_circles: 0.0,
                    nasolabial: 0.0,
                    neck_lines: 0.0,
                    even_tone: 0.0,
                    oil_control: 0.0,
                },
                face_shape: FaceShape {
                    slim_face: 0.20,
                    big_eyes: 0.15,
                    slim_nose: 0.10,
                    chin: 0.00,
                    cheekbones: 0.00,
                    philtrum: 0.00,
                    jawline: 0.00,
                    brows: 0.00,
                    eye_spacing: 0.00,
                    inner_corner: 0.00,
                    outer_corner: 0.00,
                    lower_lid: 0.00,
                    aegyo_sal: 0.00,
                    eye_bags: 0.00,
                    nose_width: 0.00,
                    nose_length: 0.00,
                    mouth_corner: 0.00,
                    lips: 0.00,
                    forehead_height: 0.00,
                    hairline: 0.00,
                    temples: 0.00,
                    crown: 0.00,
                },
                body: BodyShape {
                    slim_body: 0.15,
                    slim_waist: 0.15,
                    slim_legs: 0.10,
                    long_legs: 0.05,
                    neck: 0.00,
                    shoulders: 0.00,
                    trapezius: 0.00,
                    arms: 0.00,
                },
                makeup: Makeup {
                    lipstick: 0.20,
                    blush: 0.15,
                    eyeshadow: 0.10,
                    contour: 0.10,
                    highlight: 0.10,
                    double_eyelid: 0.0,
                    brows: 0.0,
                    nose_shadow: 0.0,
                    hairline_shadow: 0.0,
                    contacts: 0.0,
                },
                background_blur: BackgroundBlur { strength: 0.15 },
            },
            RecipeId::Refined => Recipe {
                beauty: SkinBeauty {
                    smooth: 0.50,
                    whiten: 0.30,
                    tone: 0.10,
                    blemish: 0.40,
                    dark_circles: 0.0,
                    nasolabial: 0.0,
                    neck_lines: 0.0,
                    even_tone: 0.0,
                    oil_control: 0.0,
                },
                face_shape: FaceShape {
                    slim_face: 0.35,
                    big_eyes: 0.30,
                    slim_nose: 0.20,
                    chin: 0.10,
                    cheekbones: 0.00,
                    philtrum: 0.00,
                    jawline: 0.00,
                    brows: 0.00,
                    eye_spacing: 0.00,
                    inner_corner: 0.00,
                    outer_corner: 0.00,
                    lower_lid: 0.00,
                    aegyo_sal: 0.00,
                    eye_bags: 0.00,
                    nose_width: 0.00,
                    nose_length: 0.00,
                    mouth_corner: 0.00,
                    lips: 0.00,
                    forehead_height: 0.00,
                    hairline: 0.00,
                    temples: 0.00,
                    crown: 0.00,
                },
                body: BodyShape {
                    slim_body: 0.25,
                    slim_waist: 0.30,
                    slim_legs: 0.20,
                    long_legs: 0.15,
                    neck: 0.00,
                    shoulders: 0.00,
                    trapezius: 0.00,
                    arms: 0.00,
                },
                makeup: Makeup {
                    lipstick: 0.40,
                    blush: 0.30,
                    eyeshadow: 0.25,
                    contour: 0.25,
                    highlight: 0.25,
                    double_eyelid: 0.0,
                    brows: 0.0,
                    nose_shadow: 0.0,
                    hairline_shadow: 0.0,
                    contacts: 0.0,
                },
                background_blur: BackgroundBlur { strength: 0.35 },
            },
            RecipeId::Sweet => Recipe {
                beauty: SkinBeauty {
                    smooth: 0.45,
                    whiten: 0.40,
                    tone: 0.20,
                    blemish: 0.30,
                    dark_circles: 0.0,
                    nasolabial: 0.0,
                    neck_lines: 0.0,
                    even_tone: 0.0,
                    oil_control: 0.0,
                },
                face_shape: FaceShape {
                    slim_face: 0.25,
                    big_eyes: 0.35,
                    slim_nose: 0.15,
                    chin: 0.05,
                    cheekbones: 0.00,
                    philtrum: 0.00,
                    jawline: 0.00,
                    brows: 0.00,
                    eye_spacing: 0.00,
                    inner_corner: 0.00,
                    outer_corner: 0.00,
                    lower_lid: 0.00,
                    aegyo_sal: 0.00,
                    eye_bags: 0.00,
                    nose_width: 0.00,
                    nose_length: 0.00,
                    mouth_corner: 0.00,
                    lips: 0.00,
                    forehead_height: 0.00,
                    hairline: 0.00,
                    temples: 0.00,
                    crown: 0.00,
                },
                body: BodyShape {
                    slim_body: 0.20,
                    slim_waist: 0.25,
                    slim_legs: 0.15,
                    long_legs: 0.10,
                    neck: 0.00,
                    shoulders: 0.00,
                    trapezius: 0.00,
                    arms: 0.00,
                },
                makeup: Makeup {
                    lipstick: 0.55,
                    blush: 0.50,
                    eyeshadow: 0.20,
                    contour: 0.05,
                    highlight: 0.20,
                    double_eyelid: 0.0,
                    brows: 0.0,
                    nose_shadow: 0.0,
                    hairline_shadow: 0.0,
                    contacts: 0.0,
                },
                background_blur: BackgroundBlur { strength: 0.40 },
            },
            RecipeId::Contour => Recipe {
                beauty: SkinBeauty {
                    smooth: 0.30,
                    whiten: 0.15,
                    tone: 0.00,
                    blemish: 0.15,
                    dark_circles: 0.0,
                    nasolabial: 0.0,
                    neck_lines: 0.0,
                    even_tone: 0.0,
                    oil_control: 0.0,
                },
                face_shape: FaceShape {
                    slim_face: 0.40,
                    big_eyes: 0.10,
                    slim_nose: 0.30,
                    chin: 0.10,
                    cheekbones: 0.00,
                    philtrum: 0.00,
                    jawline: 0.00,
                    brows: 0.00,
                    eye_spacing: 0.00,
                    inner_corner: 0.00,
                    outer_corner: 0.00,
                    lower_lid: 0.00,
                    aegyo_sal: 0.00,
                    eye_bags: 0.00,
                    nose_width: 0.00,
                    nose_length: 0.00,
                    mouth_corner: 0.00,
                    lips: 0.00,
                    forehead_height: 0.00,
                    hairline: 0.00,
                    temples: 0.00,
                    crown: 0.00,
                },
                body: BodyShape {
                    slim_body: 0.25,
                    slim_waist: 0.20,
                    slim_legs: 0.15,
                    long_legs: 0.10,
                    neck: 0.00,
                    shoulders: 0.00,
                    trapezius: 0.00,
                    arms: 0.00,
                },
                makeup: Makeup {
                    lipstick: 0.25,
                    blush: 0.20,
                    eyeshadow: 0.30,
                    contour: 0.50,
                    highlight: 0.45,
                    double_eyelid: 0.0,
                    brows: 0.0,
                    nose_shadow: 0.0,
                    hairline_shadow: 0.0,
                    contacts: 0.0,
                },
                background_blur: BackgroundBlur { strength: 0.25 },
            },
            RecipeId::Studio => Recipe {
                beauty: SkinBeauty {
                    smooth: 0.60,
                    whiten: 0.35,
                    tone: 0.05,
                    blemish: 0.50,
                    dark_circles: 0.0,
                    nasolabial: 0.0,
                    neck_lines: 0.0,
                    even_tone: 0.0,
                    oil_control: 0.0,
                },
                face_shape: FaceShape {
                    slim_face: 0.30,
                    big_eyes: 0.20,
                    slim_nose: 0.15,
                    chin: 0.00,
                    cheekbones: 0.00,
                    philtrum: 0.00,
                    jawline: 0.00,
                    brows: 0.00,
                    eye_spacing: 0.00,
                    inner_corner: 0.00,
                    outer_corner: 0.00,
                    lower_lid: 0.00,
                    aegyo_sal: 0.00,
                    eye_bags: 0.00,
                    nose_width: 0.00,
                    nose_length: 0.00,
                    mouth_corner: 0.00,
                    lips: 0.00,
                    forehead_height: 0.00,
                    hairline: 0.00,
                    temples: 0.00,
                    crown: 0.00,
                },
                body: BodyShape {
                    slim_body: 0.20,
                    slim_waist: 0.25,
                    slim_legs: 0.20,
                    long_legs: 0.10,
                    neck: 0.00,
                    shoulders: 0.00,
                    trapezius: 0.00,
                    arms: 0.00,
                },
                makeup: Makeup {
                    lipstick: 0.35,
                    blush: 0.25,
                    eyeshadow: 0.35,
                    contour: 0.40,
                    highlight: 0.35,
                    double_eyelid: 0.0,
                    brows: 0.0,
                    nose_shadow: 0.0,
                    hairline_shadow: 0.0,
                    contacts: 0.0,
                },
                background_blur: BackgroundBlur { strength: 0.60 },
            },
        }
    }
}

/// 组合五项人像参数的配方（绝对参数）。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Recipe {
    pub beauty: SkinBeauty,
    pub face_shape: FaceShape,
    pub body: BodyShape,
    pub makeup: Makeup,
    pub background_blur: BackgroundBlur,
}

impl Recipe {
    /// 五项均为默认/恒等参数时返回 true。
    pub fn is_identity(&self) -> bool {
        self.beauty.is_identity()
            && self.face_shape.is_identity()
            && self.body.is_identity()
            && self.makeup.is_identity()
            && self.background_blur.is_identity()
    }

    /// 依次校验五项参数，首个错误原样返回。
    pub fn validate(&self) -> Result<(), String> {
        validate_beauty(&self.beauty)?;
        validate_face_shape(&self.face_shape)?;
        validate_body_shape(&self.body)?;
        validate_makeup(&self.makeup)?;
        validate_background_blur(&self.background_blur)?;
        Ok(())
    }
}
