//! 左侧面板通用行控件几何与数值解析（v0.2.7）。
//!
//! 本模块集中承载「每行一个动作」的单列面板几何常量与纯函数：
//! 行宽/行高、滑块命中换算、手动输入数值的解析与预填文本，
//! 以及所有 bar 共用的单列行元素（标签 + 铺满行宽的滑块 + 可点击数值）。

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    Bounds, ClickEvent, Context, CursorStyle, Entity, FontFeatures, Hsla, IntoElement, MouseButton,
    MouseDownEvent, Pixels, canvas, div, px, relative,
};

use crate::app::App;
use crate::ui::text_input::TextInput;
use crate::ui::theme::Theme;

/// 面板内容区宽度（px）：`SIDEBAR_PANEL_WIDTH(340) − 左右内边距 12 × 2`。
pub const PANEL_INNER_WIDTH: f32 = 316.0;
/// 面板左右内边距（px），与 `sidebar::panel` 的 `p_3` 保持一致。
pub const PANEL_PADDING: f32 = 12.0;
/// 行首标签宽度（px）。
pub const ROW_LABEL_WIDTH: f32 = 56.0;
/// 行尾数值宽度（px）。
pub const ROW_VALUE_WIDTH: f32 = 56.0;
/// 行内与行间共用的间距（px）。
pub const ROW_GAP: f32 = 8.0;
/// 滑块轨道宽度（px）：内容宽度减去标签、数值与两段间距。
pub const ROW_TRACK_WIDTH: f32 =
    PANEL_INNER_WIDTH - ROW_LABEL_WIDTH - ROW_VALUE_WIDTH - 2.0 * ROW_GAP;
/// 参数行高度（px）。
pub const ROW_HEIGHT: f32 = 32.0;
/// 按钮行高度（px）。
pub const BUTTON_ROW_HEIGHT: f32 = 30.0;
/// 数值编辑输入框的元素 id。
pub const VALUE_INPUT_ID: &str = "value-edit-input";

/// 面板内容高度（px）：`rows` 行参数行加行间距，零行为零。
pub fn panel_height(rows: usize) -> f32 {
    if rows == 0 {
        return 0.0;
    }
    rows as f32 * ROW_HEIGHT + (rows - 1) as f32 * ROW_GAP
}

/// 单行总宽度（px），恒等于 `PANEL_INNER_WIDTH`，用于布局回归断言。
pub fn row_total_width() -> f32 {
    ROW_LABEL_WIDTH + ROW_GAP + ROW_TRACK_WIDTH + ROW_GAP + ROW_VALUE_WIDTH
}

/// 把鼠标横坐标换算为轨道位置比例：轨道铺满自身 bounds，结果钳制 `0.0..=1.0`。
pub fn fraction_in_bounds(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32 {
    let width = f32::from(bounds.size.width);
    if width <= 0.0 {
        return 0.0;
    }
    let ratio = (f32::from(mouse_x) - f32::from(bounds.origin.x)) / width;
    ratio.clamp(0.0, 1.0)
}

/// 解析手动输入的数值：拒绝空串、非数字、NaN 与无穷，钳制到 `min..=max`，
/// `step > 0` 时按步进四舍五入量化（最多保留三位小数以消除浮点尾差）并再次钳制。
pub fn parse_number(text: &str, min: f32, max: f32, step: f32) -> Option<f32> {
    if !min.is_finite() || !max.is_finite() || min > max {
        return None;
    }
    let value: f32 = text.trim().parse().ok()?;
    if !value.is_finite() {
        return None;
    }
    let clamped = value.clamp(min, max);
    if step.is_finite() && step > 0.0 {
        let stepped = (clamped / step).round() * step;
        let quantized = (stepped * 1000.0).round() / 1000.0;
        return Some(quantized.clamp(min, max));
    }
    Some(clamped)
}

/// 面板中可手动输入数值的参数标识。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueField {
    Exposure,
    Temperature,
    Tint,
    LevelsBlack,
    LevelsWhite,
    LevelsGamma,
    CurveShadows,
    CurveMidtones,
    CurveHighlights,
    DetailSharpen,
    DetailDenoise,
    CutoutTolerance,
    CutoutFeather,
    ToneShadows,
    ToneHighlights,
    RegionExposure,
    RegionFeather,
    BeautySmooth,
    BeautyWhiten,
    BeautyTone,
    BeautyBlemish,
    BeautyDarkCircles,
    BeautyNasolabial,
    BeautyNeckLines,
    BeautyEvenTone,
    BeautyOilControl,
    FaceSlim,
    FaceEyes,
    FaceNose,
    FaceChin,
    FaceCheekbones,
    FacePhiltrum,
    FaceJawline,
    FaceBrows,
    FaceEyeSpacing,
    FaceInnerCorner,
    FaceOuterCorner,
    FaceLowerLid,
    FaceAegyoSal,
    FaceEyeBags,
    FaceNoseWidth,
    FaceNoseLength,
    FaceMouthCorner,
    FaceLips,
    FaceForeheadHeight,
    FaceHairline,
    FaceTemples,
    FaceCrown,
    BodySlim,
    BodyWaist,
    BodyLegs,
    BodyLongLegs,
    BodyNeck,
    BodyShoulders,
    BodyTrapezius,
    BodyArms,
    MakeupLipstick,
    MakeupBlush,
    MakeupEyeshadow,
    MakeupContour,
    MakeupHighlight,
    MakeupDoubleEyelid,
    MakeupBrows,
    MakeupNoseShadow,
    MakeupHairlineShadow,
    MakeupContacts,
    BackgroundBlur,
    MeshWarpStrength,
}

impl ValueField {
    /// 全部可输入字段（顺序与面板呈现顺序一致）。
    pub const ALL: &'static [ValueField] = &[
        ValueField::Exposure,
        ValueField::Temperature,
        ValueField::Tint,
        ValueField::LevelsBlack,
        ValueField::LevelsWhite,
        ValueField::LevelsGamma,
        ValueField::CurveShadows,
        ValueField::CurveMidtones,
        ValueField::CurveHighlights,
        ValueField::DetailSharpen,
        ValueField::DetailDenoise,
        ValueField::CutoutTolerance,
        ValueField::CutoutFeather,
        ValueField::ToneShadows,
        ValueField::ToneHighlights,
        ValueField::RegionExposure,
        ValueField::RegionFeather,
        ValueField::BeautySmooth,
        ValueField::BeautyWhiten,
        ValueField::BeautyTone,
        ValueField::BeautyBlemish,
        ValueField::BeautyDarkCircles,
        ValueField::BeautyNasolabial,
        ValueField::BeautyNeckLines,
        ValueField::BeautyEvenTone,
        ValueField::BeautyOilControl,
        ValueField::FaceSlim,
        ValueField::FaceEyes,
        ValueField::FaceNose,
        ValueField::FaceChin,
        ValueField::FaceCheekbones,
        ValueField::FacePhiltrum,
        ValueField::FaceJawline,
        ValueField::FaceBrows,
        ValueField::FaceEyeSpacing,
        ValueField::FaceInnerCorner,
        ValueField::FaceOuterCorner,
        ValueField::FaceLowerLid,
        ValueField::FaceAegyoSal,
        ValueField::FaceEyeBags,
        ValueField::FaceNoseWidth,
        ValueField::FaceNoseLength,
        ValueField::FaceMouthCorner,
        ValueField::FaceLips,
        ValueField::FaceForeheadHeight,
        ValueField::FaceHairline,
        ValueField::FaceTemples,
        ValueField::FaceCrown,
        ValueField::BodySlim,
        ValueField::BodyWaist,
        ValueField::BodyLegs,
        ValueField::BodyLongLegs,
        ValueField::BodyNeck,
        ValueField::BodyShoulders,
        ValueField::BodyTrapezius,
        ValueField::BodyArms,
        ValueField::MakeupLipstick,
        ValueField::MakeupBlush,
        ValueField::MakeupEyeshadow,
        ValueField::MakeupContour,
        ValueField::MakeupHighlight,
        ValueField::MakeupDoubleEyelid,
        ValueField::MakeupBrows,
        ValueField::MakeupNoseShadow,
        ValueField::MakeupHairlineShadow,
        ValueField::MakeupContacts,
        ValueField::BackgroundBlur,
        ValueField::MeshWarpStrength,
    ];

    /// 元素 id 后缀（kebab-case），用于 `value-edit-{id}` 之类的定位。
    pub fn id(self) -> &'static str {
        match self {
            ValueField::Exposure => "exposure",
            ValueField::Temperature => "temperature",
            ValueField::Tint => "tint",
            ValueField::LevelsBlack => "levels-black",
            ValueField::LevelsWhite => "levels-white",
            ValueField::LevelsGamma => "levels-gamma",
            ValueField::CurveShadows => "curve-shadows",
            ValueField::CurveMidtones => "curve-midtones",
            ValueField::CurveHighlights => "curve-highlights",
            ValueField::DetailSharpen => "detail-sharpen",
            ValueField::DetailDenoise => "detail-denoise",
            ValueField::CutoutTolerance => "cutout-tolerance",
            ValueField::CutoutFeather => "cutout-feather",
            ValueField::ToneShadows => "tone-shadows",
            ValueField::ToneHighlights => "tone-highlights",
            ValueField::RegionExposure => "region-exposure",
            ValueField::RegionFeather => "region-feather",
            ValueField::BeautySmooth => "beauty-smooth",
            ValueField::BeautyWhiten => "beauty-whiten",
            ValueField::BeautyTone => "beauty-tone",
            ValueField::BeautyBlemish => "beauty-blemish",
            ValueField::BeautyDarkCircles => "beauty-dark-circles",
            ValueField::BeautyNasolabial => "beauty-nasolabial",
            ValueField::BeautyNeckLines => "beauty-neck-lines",
            ValueField::BeautyEvenTone => "beauty-even-tone",
            ValueField::BeautyOilControl => "beauty-oil-control",
            ValueField::FaceSlim => "face-slim",
            ValueField::FaceEyes => "face-eyes",
            ValueField::FaceNose => "face-nose",
            ValueField::FaceChin => "face-chin",
            ValueField::FaceCheekbones => "face-cheekbones",
            ValueField::FacePhiltrum => "face-philtrum",
            ValueField::FaceJawline => "face-jawline",
            ValueField::FaceBrows => "face-brows",
            ValueField::FaceEyeSpacing => "face-eye-spacing",
            ValueField::FaceInnerCorner => "face-inner-corner",
            ValueField::FaceOuterCorner => "face-outer-corner",
            ValueField::FaceLowerLid => "face-lower-lid",
            ValueField::FaceAegyoSal => "face-aegyo-sal",
            ValueField::FaceEyeBags => "face-eye-bags",
            ValueField::FaceNoseWidth => "face-nose-width",
            ValueField::FaceNoseLength => "face-nose-length",
            ValueField::FaceMouthCorner => "face-mouth-corner",
            ValueField::FaceLips => "face-lips",
            ValueField::FaceForeheadHeight => "face-forehead-height",
            ValueField::FaceHairline => "face-hairline",
            ValueField::FaceTemples => "face-temples",
            ValueField::FaceCrown => "face-crown",
            ValueField::BodySlim => "body-slim",
            ValueField::BodyWaist => "body-waist",
            ValueField::BodyLegs => "body-legs",
            ValueField::BodyLongLegs => "body-long-legs",
            ValueField::BodyNeck => "body-neck",
            ValueField::BodyShoulders => "body-shoulders",
            ValueField::BodyTrapezius => "body-trapezius",
            ValueField::BodyArms => "body-arms",
            ValueField::MakeupLipstick => "makeup-lipstick",
            ValueField::MakeupBlush => "makeup-blush",
            ValueField::MakeupEyeshadow => "makeup-eyeshadow",
            ValueField::MakeupContour => "makeup-contour",
            ValueField::MakeupHighlight => "makeup-highlight",
            ValueField::MakeupDoubleEyelid => "makeup-double-eyelid",
            ValueField::MakeupBrows => "makeup-brows",
            ValueField::MakeupNoseShadow => "makeup-nose-shadow",
            ValueField::MakeupHairlineShadow => "makeup-hairline-shadow",
            ValueField::MakeupContacts => "makeup-contacts",
            ValueField::BackgroundBlur => "background-blur",
            ValueField::MeshWarpStrength => "mesh-warp-strength",
        }
    }

    /// 在 `ALL` 中的下标：App 侧按此索引存放滑块 bounds 与拖动状态。
    pub fn index(self) -> usize {
        ValueField::ALL
            .iter()
            .position(|&candidate| candidate == self)
            .unwrap_or(0)
    }

    /// 面板行首的中文标签。
    pub fn label(self) -> &'static str {
        match self {
            ValueField::Exposure => "曝光",
            ValueField::Temperature => "色温",
            ValueField::Tint => "色调",
            ValueField::LevelsBlack => "黑场",
            ValueField::LevelsWhite => "白场",
            ValueField::LevelsGamma => "伽马",
            ValueField::CurveShadows => "暗部",
            ValueField::CurveMidtones => "中间调",
            ValueField::CurveHighlights => "高光",
            ValueField::DetailSharpen => "锐化",
            ValueField::DetailDenoise => "降噪",
            ValueField::CutoutTolerance => "容差",
            ValueField::CutoutFeather => "羽化",
            ValueField::ToneShadows => "阴影",
            ValueField::ToneHighlights => "高光",
            ValueField::RegionExposure => "曝光",
            ValueField::RegionFeather => "羽化",
            ValueField::BeautySmooth => "磨皮",
            ValueField::BeautyWhiten => "美白",
            ValueField::BeautyTone => "肤色",
            ValueField::BeautyBlemish => "祛斑",
            ValueField::BeautyDarkCircles => "黑眼圈",
            ValueField::BeautyNasolabial => "法令纹",
            ValueField::BeautyNeckLines => "颈纹",
            ValueField::BeautyEvenTone => "肤色均匀",
            ValueField::BeautyOilControl => "油光控制",
            ValueField::FaceSlim => "瘦脸",
            ValueField::FaceEyes => "大眼",
            ValueField::FaceNose => "瘦鼻",
            ValueField::FaceChin => "下巴",
            ValueField::FaceCheekbones => "颧骨",
            ValueField::FacePhiltrum => "人中",
            ValueField::FaceJawline => "下颌线",
            ValueField::FaceBrows => "眉形",
            ValueField::FaceEyeSpacing => "眼距",
            ValueField::FaceInnerCorner => "开眼角",
            ValueField::FaceOuterCorner => "眼尾",
            ValueField::FaceLowerLid => "眼睑下至",
            ValueField::FaceAegyoSal => "卧蚕",
            ValueField::FaceEyeBags => "眼袋",
            ValueField::FaceNoseWidth => "鼻翼",
            ValueField::FaceNoseLength => "鼻梁",
            ValueField::FaceMouthCorner => "嘴角",
            ValueField::FaceLips => "唇厚",
            ValueField::FaceForeheadHeight => "额头高度",
            ValueField::FaceHairline => "发际线",
            ValueField::FaceTemples => "太阳穴",
            ValueField::FaceCrown => "颅顶高度",
            ValueField::BodySlim => "瘦身",
            ValueField::BodyWaist => "瘦腰",
            ValueField::BodyLegs => "瘦腿",
            ValueField::BodyLongLegs => "长腿",
            ValueField::BodyNeck => "颈部",
            ValueField::BodyShoulders => "肩宽",
            ValueField::BodyTrapezius => "斜方肌",
            ValueField::BodyArms => "手臂",
            ValueField::MakeupLipstick => "口红",
            ValueField::MakeupBlush => "腮红",
            ValueField::MakeupEyeshadow => "眼影",
            ValueField::MakeupContour => "修容",
            ValueField::MakeupHighlight => "高光",
            ValueField::MakeupDoubleEyelid => "双眼皮",
            ValueField::MakeupBrows => "眉毛",
            ValueField::MakeupNoseShadow => "鼻影",
            ValueField::MakeupHairlineShadow => "发际线阴影",
            ValueField::MakeupContacts => "美瞳",
            ValueField::BackgroundBlur => "虚化",
            ValueField::MeshWarpStrength => "参考强度",
        }
    }
}

/// 参数的取值范围与步进（下界, 上界, 步进），与各 bar 现有换算函数保持一致。
pub fn value_range(field: ValueField) -> (f32, f32, f32) {
    match field {
        ValueField::Exposure => (-5.0, 5.0, 0.05),
        ValueField::Temperature => (2000.0, 50000.0, 50.0),
        ValueField::Tint => (-1.0, 1.0, 0.01),
        ValueField::LevelsBlack => (0.0, 254.0, 1.0),
        ValueField::LevelsWhite => (1.0, 255.0, 1.0),
        ValueField::LevelsGamma => (0.1, 10.0, 0.05),
        ValueField::CurveShadows | ValueField::CurveMidtones | ValueField::CurveHighlights => {
            (0.0, 255.0, 1.0)
        }
        ValueField::DetailSharpen => (0.0, 3.0, 0.05),
        ValueField::DetailDenoise => (0.0, 1.0, 0.01),
        ValueField::CutoutTolerance => (0.0, 100.0, 1.0),
        ValueField::CutoutFeather => (0.0, 10.0, 1.0),
        ValueField::ToneShadows | ValueField::ToneHighlights => (-1.0, 1.0, 0.05),
        ValueField::RegionExposure => (-5.0, 5.0, 0.05),
        ValueField::RegionFeather => (0.0, 50.0, 1.0),
        ValueField::BeautySmooth
        | ValueField::BeautyWhiten
        | ValueField::BeautyTone
        | ValueField::BeautyBlemish
        | ValueField::BeautyDarkCircles
        | ValueField::BeautyNasolabial
        | ValueField::BeautyNeckLines
        | ValueField::BeautyEvenTone
        | ValueField::BeautyOilControl => (0.0, 1.0, 0.05),
        ValueField::FaceSlim | ValueField::FaceEyes | ValueField::FaceNose => (0.0, 1.0, 0.05),
        ValueField::FaceChin
        | ValueField::FaceCheekbones
        | ValueField::FacePhiltrum
        | ValueField::FaceJawline
        | ValueField::FaceBrows
        | ValueField::FaceEyeSpacing
        | ValueField::FaceInnerCorner
        | ValueField::FaceOuterCorner
        | ValueField::FaceLowerLid
        | ValueField::FaceAegyoSal
        | ValueField::FaceEyeBags
        | ValueField::FaceNoseWidth
        | ValueField::FaceNoseLength
        | ValueField::FaceMouthCorner
        | ValueField::FaceLips
        | ValueField::FaceForeheadHeight
        | ValueField::FaceHairline
        | ValueField::FaceTemples
        | ValueField::FaceCrown
        | ValueField::BodyNeck
        | ValueField::BodyShoulders
        | ValueField::BodyTrapezius
        | ValueField::BodyArms => (-1.0, 1.0, 0.05),
        ValueField::BodySlim
        | ValueField::BodyWaist
        | ValueField::BodyLegs
        | ValueField::BodyLongLegs => (0.0, 1.0, 0.05),
        ValueField::MakeupLipstick
        | ValueField::MakeupBlush
        | ValueField::MakeupEyeshadow
        | ValueField::MakeupContour
        | ValueField::MakeupHighlight
        | ValueField::MakeupDoubleEyelid
        | ValueField::MakeupBrows
        | ValueField::MakeupNoseShadow
        | ValueField::MakeupHairlineShadow
        | ValueField::MakeupContacts
        | ValueField::BackgroundBlur
        | ValueField::MeshWarpStrength => (0.0, 1.0, 0.05),
    }
}

/// 数值输入框的预填文本：不带符号前缀与单位的纯数字，小数位由步进决定。
pub fn number_input_text(field: ValueField, value: f32) -> String {
    let (_, _, step) = value_range(field);
    if !value.is_finite() {
        return String::new();
    }
    if step >= 1.0 {
        format!("{value:.0}")
    } else if step >= 0.1 {
        format!("{value:.1}")
    } else {
        format!("{value:.2}")
    }
}

/// 数值非法时的状态栏提示文案：「请输入 {min}–{max} 之间的数值」。
pub fn value_hint_text(field: ValueField) -> String {
    let (min, max, _) = value_range(field);
    format!(
        "请输入 {}–{} 之间的数值",
        trim_number(min),
        trim_number(max)
    )
}

/// 去掉整数值多余的小数位（`2000.0` → `2000`，`0.05` → `0.05`）。
fn trim_number(value: f32) -> String {
    if value == value.trunc() {
        format!("{}", value as i64)
    } else {
        value.to_string()
    }
}

/// 滑块轨道高度（px）。
pub const TRACK_HEIGHT: f32 = 4.0;
/// 滑块可点击区域高度（px）。
pub const SLIDER_HEIGHT: f32 = 24.0;
/// 滑块手柄直径（px）。
pub const HANDLE_SIZE: f32 = 12.0;
/// 手柄悬停时的直径（px）。
pub const HANDLE_HOVER_SIZE: f32 = 14.0;
/// 面板按钮高度（px）。
pub const BUTTON_HEIGHT: f32 = 28.0;

/// 所有 `ValueField` 的滑块 bounds 采集槽：App 持有，按字段下标取用。
#[derive(Debug, Default)]
pub struct SliderSlots {
    items: Vec<Rc<Cell<Bounds<Pixels>>>>,
}

impl SliderSlots {
    /// 为每个可输入字段各建一个采集槽。
    pub fn new() -> Self {
        Self {
            items: ValueField::ALL
                .iter()
                .map(|_| Rc::new(Cell::new(Bounds::default())))
                .collect(),
        }
    }

    /// 取指定字段的采集槽（克隆 `Rc` 供渲染层写入）。
    pub fn get(&self, field: ValueField) -> Rc<Cell<Bounds<Pixels>>> {
        Rc::clone(&self.items[field.index()])
    }
}

/// 单列行的渲染上下文：滑块槽位与当前数值编辑态。
pub struct RowContext<'a> {
    /// 滑块 bounds 采集槽集合。
    pub slots: &'a SliderSlots,
    /// 正在手动输入数值的字段（最多一个）。
    pub editing: Option<ValueField>,
    /// 共享的数值编辑输入框。
    pub input: Option<&'a Entity<TextInput>>,
}

impl<'a> RowContext<'a> {
    pub fn new(
        slots: &'a SliderSlots,
        editing: Option<ValueField>,
        input: Option<&'a Entity<TextInput>>,
    ) -> Self {
        Self {
            slots,
            editing,
            input,
        }
    }

    /// 指定字段是否处于编辑态。
    fn editing_field(&self, field: ValueField) -> bool {
        self.editing == Some(field)
    }
}

/// 采集元素自身 bounds 的透明画布层。
fn bounds_probe(slot: Rc<Cell<Bounds<Pixels>>>) -> impl IntoElement {
    canvas(
        move |bounds, _window, _app| slot.set(bounds),
        |_bounds, _state, _window, _app| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

fn tabular_numbers() -> FontFeatures {
    FontFeatures(Arc::new(vec![("tnum".to_string(), 1)]))
}

/// 滑块轨道 id：`slider-{字段 id}`。
pub fn slider_id(field: ValueField) -> String {
    format!("slider-{}", field.id())
}

/// 数值单元格 id：`value-{字段 id}`。
pub fn value_cell_id(field: ValueField) -> String {
    format!("value-{}", field.id())
}

/// 单个参数行：标签（56）+ 铺满剩余宽度的滑块轨道 + 行尾数值（56，点击可手动输入）。
pub fn slider_row(
    field: ValueField,
    fraction: f32,
    display: String,
    row: &RowContext,
    palette: &'static Theme,
    cx: &mut Context<App>,
) -> impl IntoElement + use<> {
    let fraction = fraction.clamp(0.0, 1.0);
    let id = slider_id(field);
    let handle_hover_color = Hsla {
        l: (palette.accent.l + 0.12).min(1.0),
        ..palette.accent
    };
    let handle_top = (TRACK_HEIGHT - HANDLE_SIZE) / 2.0;
    let handle_hover_top = (TRACK_HEIGHT - HANDLE_HOVER_SIZE) / 2.0;

    // 手柄挂在「已填充」段的右缘，因此始终落在 fraction 对应刻度上（含 0 与 1）。
    let filled = div()
        .absolute()
        .top_0()
        .left_0()
        .h_full()
        .w(relative(fraction))
        .rounded_full()
        .bg(palette.accent)
        .child(
            div()
                .absolute()
                .top(px(handle_top))
                .right(px(-HANDLE_SIZE / 2.0))
                .w(px(HANDLE_SIZE))
                .h(px(HANDLE_SIZE))
                .rounded_full()
                .bg(palette.text)
                .group_hover(id.as_str(), move |style| {
                    style
                        .bg(handle_hover_color)
                        .w(px(HANDLE_HOVER_SIZE))
                        .h(px(HANDLE_HOVER_SIZE))
                        .right(px(-HANDLE_HOVER_SIZE / 2.0))
                        .top(px(handle_hover_top))
                }),
        );

    let track = div()
        .relative()
        .w_full()
        .h(px(TRACK_HEIGHT))
        .rounded_full()
        .bg(palette.surface)
        .child(filled);

    let slider = div()
        .id(id.clone())
        .group(id.as_str())
        .relative()
        .flex()
        .flex_1()
        .min_w(px(0.0))
        .items_center()
        .h(px(SLIDER_HEIGHT))
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                this.on_field_slider_mouse_down(field, event, cx);
            }),
        )
        .child(bounds_probe(row.slots.get(field)))
        .child(track);

    let value = if row.editing_field(field) {
        match row.input {
            Some(input) => div()
                .id(value_cell_id(field))
                .flex()
                .flex_shrink_0()
                .items_center()
                .w(px(ROW_VALUE_WIDTH))
                .on_mouse_down_out(cx.listener(|this, _: &MouseDownEvent, _window, cx| {
                    this.commit_value_edit(cx);
                }))
                .child(input.clone())
                .into_any_element(),
            None => value_display(field, display, palette, cx).into_any_element(),
        }
    } else {
        value_display(field, display, palette, cx).into_any_element()
    };

    div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .w_full()
        .h(px(ROW_HEIGHT))
        .gap(px(ROW_GAP))
        .child(
            div()
                .flex_shrink_0()
                .w(px(ROW_LABEL_WIDTH))
                .text_sm()
                .text_color(palette.text_muted)
                .truncate()
                .child(field.label()),
        )
        .child(slider)
        .child(value)
}

/// 行尾数值单元格：显示既有 `format_*` 文案，点击切换到手动输入。
fn value_display(
    field: ValueField,
    display: String,
    palette: &'static Theme,
    cx: &mut Context<App>,
) -> impl IntoElement {
    div()
        .id(value_cell_id(field))
        .flex()
        .flex_shrink_0()
        .items_center()
        .w(px(ROW_VALUE_WIDTH))
        .h(px(SLIDER_HEIGHT))
        .px_1()
        .rounded_md()
        .text_sm()
        .font_features(tabular_numbers())
        .whitespace_nowrap()
        .text_color(palette.text)
        .cursor(CursorStyle::IBeam)
        .hover(move |style| style.bg(palette.surface))
        .tooltip(crate::ui::tooltip::build_tooltip("点击输入数值", palette))
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.begin_value_edit(field, window, cx);
        }))
        .child(display)
}

/// 按钮行容器：独占整行、左对齐，可容纳多个按钮。
pub fn button_row() -> gpui::Div {
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .w_full()
        .min_h(px(BUTTON_ROW_HEIGHT))
        .gap(px(ROW_GAP))
}

/// 面板内的通用按钮（重置、自动、启停、形状切换等）。
pub fn panel_button(
    id: impl Into<gpui::ElementId>,
    label: &'static str,
    palette: &'static Theme,
    cx: &mut Context<App>,
    on_click: fn(&mut App, &mut Context<App>),
) -> impl IntoElement {
    panel_button_selectable(id, label, false, None, palette, cx, move |this, cx| {
        on_click(this, cx)
    })
}

/// 带选中态与可选固定宽度的面板按钮。
pub fn panel_button_selectable(
    id: impl Into<gpui::ElementId>,
    label: impl AsRef<str>,
    selected: bool,
    width: Option<f32>,
    palette: &'static Theme,
    cx: &mut Context<App>,
    on_click: impl Fn(&mut App, &mut Context<App>) + 'static,
) -> impl IntoElement {
    let label: gpui::SharedString = label.as_ref().to_string().into();
    let mut button = div()
        .id(id)
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .h(px(BUTTON_HEIGHT))
        .rounded_md()
        .border_1()
        .text_sm()
        .cursor_pointer();
    button = match width {
        Some(width) => button.w(px(width)),
        None => button.px_2(),
    };
    if selected {
        button = button
            .bg(palette.accent)
            .border_color(palette.accent)
            .text_color(palette.background);
    } else {
        button = button
            .bg(palette.surface)
            .border_color(palette.border)
            .text_color(palette.text)
            .hover(move |style| style.border_color(palette.accent).bg(palette.panel));
    }
    button
        .tooltip(crate::ui::tooltip::build_tooltip(
            label.to_string(),
            palette,
        ))
        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
            on_click(this, cx);
        }))
        .child(label)
}
