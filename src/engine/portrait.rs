//! 人像与皮肤蒙版：内嵌自拍分割 ONNX 模型推理、双线性掩码上采样与 YCbCr 肤色规则。

use std::io::Cursor;
use std::sync::OnceLock;

use image::imageops::FilterType;
use image::RgbaImage;
use tract_onnx::prelude::*;

const SEGMENTATION_INPUT_SIZE: u32 = 256;
const SEGMENTATION_OUTPUT_NAMES: [&str; 1] = ["alphas"];

type ModelPlan = TypedRunnableModel<TypedModel>;

static SELFIE_PLAN: OnceLock<Result<ModelPlan, String>> = OnceLock::new();

/// 把模型输出按名称重排到指定顺序，后续按固定位置读取即对应名称而非原图输出顺序。
fn reorder_outputs(model: &mut InferenceModel, names: &[&str]) -> TractResult<()> {
    let outlets = model.output_outlets()?.to_vec();
    let mut ordered = Vec::with_capacity(names.len());
    for name in names {
        let outlet = outlets
            .iter()
            .copied()
            .find(|&outlet| model.outlet_label(outlet) == Some(*name))
            .ok_or_else(|| anyhow::anyhow!("模型缺少输出 {name}"))?;
        ordered.push(outlet);
    }
    model.set_output_outlets(&ordered)
}

/// 清除 ONNX 模型 value_info 中的符号维度事实，让推理从具体输入形状重新推导。
fn clear_outlet_facts(model: &mut InferenceModel) -> TractResult<()> {
    let output_counts: Vec<usize> = model
        .nodes()
        .iter()
        .map(|node| node.outputs.len())
        .collect();
    for (node_id, output_count) in output_counts.into_iter().enumerate() {
        for slot in 0..output_count {
            model.set_outlet_fact(OutletId::new(node_id, slot), InferenceFact::default())?;
        }
    }
    Ok(())
}

fn load_plan(
    model_bytes: &'static [u8],
    input_shape: [usize; 4],
    output_names: &[&str],
    error_prefix: &str,
) -> Result<ModelPlan, String> {
    let load = || -> TractResult<ModelPlan> {
        let mut model =
            tract_onnx::onnx().model_for_read(&mut Cursor::new(model_bytes))?;
        clear_outlet_facts(&mut model)?;
        model.set_input_fact(
            0,
            InferenceFact::dt_shape(f32::datum_type(), input_shape),
        )?;
        reorder_outputs(&mut model, output_names)?;
        model.into_optimized()?.into_runnable()
    };
    load().map_err(|error| format!("{error_prefix}：{error}"))
}

fn selfie_plan() -> Result<&'static ModelPlan, String> {
    let size = SEGMENTATION_INPUT_SIZE as usize;
    SELFIE_PLAN
        .get_or_init(|| {
            load_plan(
                include_bytes!("../../assets/models/selfie_segmentation.onnx"),
                [1, 3, size, size],
                &SEGMENTATION_OUTPUT_NAMES,
                "人像分割失败",
            )
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// 中心对齐双线性上采样蒙版：源值先钳制到 0..1，结果同样钳制到 0..1。
pub fn upsample_mask(
    mask: &[f32],
    src_width: u32,
    src_height: u32,
    dst_width: u32,
    dst_height: u32,
) -> Vec<f32> {
    if src_width == 0 || src_height == 0 || dst_width == 0 || dst_height == 0 {
        return Vec::new();
    }
    let src_w = src_width as usize;
    let src_h = src_height as usize;
    if mask.len() < src_w.saturating_mul(src_h) {
        return Vec::new();
    }
    let clamped: Vec<f32> = mask.iter().map(|value| value.clamp(0.0, 1.0)).collect();
    let dst_w = dst_width as usize;
    let dst_h = dst_height as usize;
    let max_x = (src_w - 1) as f32;
    let max_y = (src_h - 1) as f32;
    let mut output = vec![0.0f32; dst_w * dst_h];
    for dy in 0..dst_h {
        let sy = ((dy as f32 + 0.5) * src_height as f32 / dst_height as f32 - 0.5)
            .clamp(0.0, max_y);
        let y0 = sy.floor() as usize;
        let y1 = (y0 + 1).min(src_h - 1);
        let fy = sy - y0 as f32;
        for dx in 0..dst_w {
            let sx = ((dx as f32 + 0.5) * src_width as f32 / dst_width as f32 - 0.5)
                .clamp(0.0, max_x);
            let x0 = sx.floor() as usize;
            let x1 = (x0 + 1).min(src_w - 1);
            let fx = sx - x0 as f32;
            let top_left = clamped[y0 * src_w + x0];
            let top_right = clamped[y0 * src_w + x1];
            let bottom_left = clamped[y1 * src_w + x0];
            let bottom_right = clamped[y1 * src_w + x1];
            let value = (1.0 - fx) * (1.0 - fy) * top_left
                + fx * (1.0 - fy) * top_right
                + (1.0 - fx) * fy * bottom_left
                + fx * fy * bottom_right;
            output[dy * dst_w + dx] = value.clamp(0.0, 1.0);
        }
    }
    output
}

fn preprocess_selfie(image: &RgbaImage) -> Vec<f32> {
    let size = SEGMENTATION_INPUT_SIZE as usize;
    let plane = size * size;
    if image.width() == 0 || image.height() == 0 {
        return vec![0.0; 3 * plane];
    }
    let resized = image::imageops::resize(
        image,
        SEGMENTATION_INPUT_SIZE,
        SEGMENTATION_INPUT_SIZE,
        FilterType::Triangle,
    );
    let mut output = vec![0.0f32; 3 * plane];
    for (index, pixel) in resized.pixels().enumerate() {
        let [r, g, b, _] = pixel.0;
        output[index] = f32::from(r) / 255.0;
        output[plane + index] = f32::from(g) / 255.0;
        output[2 * plane + index] = f32::from(b) / 255.0;
    }
    output
}

fn run_selfie(input: Vec<f32>) -> Result<Vec<f32>, String> {
    let plan = selfie_plan()?;
    let size = SEGMENTATION_INPUT_SIZE as usize;
    let tensor = Tensor::from_shape(&[1, 3, size, size], &input)
        .map_err(|error| format!("人像分割失败：{error}"))?;
    let outputs = plan
        .run(tvec![tensor.into_tvalue()])
        .map_err(|error| format!("人像分割失败：{error}"))?;
    let Some(output) = outputs.first() else {
        return Err("人像分割失败：模型没有输出".to_string());
    };
    let view = output
        .to_array_view::<f32>()
        .map_err(|error| format!("人像分割失败：{error}"))?;
    let mut values: Vec<f32> = view.iter().copied().collect();
    if values.len() < size * size {
        return Err(format!(
            "人像分割失败：模型输出尺寸异常（期望至少 {}，实际 {}）",
            size * size,
            values.len()
        ));
    }
    values.truncate(size * size);
    Ok(values)
}

/// 返回与原图同尺寸的人像概率蒙版（0..1）。
pub fn person_mask(image: &RgbaImage) -> Result<Vec<f32>, String> {
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return Ok(Vec::new());
    }
    let input = preprocess_selfie(image);
    let probabilities = run_selfie(input)?;
    Ok(upsample_mask(
        &probabilities,
        SEGMENTATION_INPUT_SIZE,
        SEGMENTATION_INPUT_SIZE,
        width,
        height,
    ))
}

/// 蒙版平均覆盖度；空蒙版返回 0.0。
pub fn person_mask_coverage(mask: &[f32]) -> f32 {
    if mask.is_empty() {
        return 0.0;
    }
    mask.iter().map(|value| value.clamp(0.0, 1.0)).sum::<f32>() / mask.len() as f32
}

/// 基于 YCbCr 颜色规则的皮肤蒙版（255 为肤色，0 为非肤色），索引 `y * width + x`。
pub fn skin_mask(image: &RgbaImage) -> Vec<u8> {
    let (width, height) = image.dimensions();
    let mut mask = vec![0u8; (width as usize) * (height as usize)];
    for (x, y, pixel) in image.enumerate_pixels() {
        let [r, g, b, _] = pixel.0;
        let r = f32::from(r);
        let g = f32::from(g);
        let b = f32::from(b);
        let y_value = 0.299 * r + 0.587 * g + 0.114 * b;
        let cb = 128.0 - 0.168736 * r - 0.331264 * g + 0.5 * b;
        let cr = 128.0 + 0.5 * r - 0.418688 * g - 0.081312 * b;
        if y_value >= 60.0 && (77.0..=127.0).contains(&cb) && (133.0..=173.0).contains(&cr) {
            mask[y as usize * width as usize + x as usize] = 255;
        }
    }
    mask
}
