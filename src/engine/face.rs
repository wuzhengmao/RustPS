//! 人脸检测：内嵌 YuNet ONNX 模型的本机离线推理、解码、NMS 与坐标换算。

use std::cmp::Ordering;
use std::io::Cursor;
use std::sync::OnceLock;

use image::imageops::FilterType;
use image::RgbaImage;
use tract_onnx::prelude::*;

/// YuNet 模型输入边长（正方形）。
pub const YUNET_INPUT_SIZE: u32 = 640;
/// 人脸候选置信度阈值。
pub const FACE_SCORE_THRESHOLD: f32 = 0.9;
/// 人脸框 NMS 的 IoU 阈值。
pub const FACE_NMS_THRESHOLD: f32 = 0.3;

/// 一张人脸框、置信度与 5 个关键点（右眼、左眼、鼻尖、右嘴角、左嘴角）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Face {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub confidence: f32,
    pub landmarks: [[f32; 2]; 5],
}

const YUNET_OUTPUT_NAMES: [&str; 12] = [
    "cls_8", "cls_16", "cls_32", "obj_8", "obj_16", "obj_32", "bbox_8", "bbox_16", "bbox_32",
    "kps_8", "kps_16", "kps_32",
];

pub(crate) type ModelPlan = TypedRunnableModel<TypedModel>;

static YUNET_PLAN: OnceLock<Result<ModelPlan, String>> = OnceLock::new();

/// 把模型输出按名称重排到指定顺序，后续按固定位置读取即对应名称而非原图输出顺序。
pub(crate) fn reorder_outputs(model: &mut InferenceModel, names: &[&str]) -> TractResult<()> {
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

pub(crate) fn load_plan(
    model_bytes: &'static [u8],
    input_shape: [usize; 4],
    output_names: &[&str],
    error_prefix: &str,
) -> Result<ModelPlan, String> {
    let load = || -> TractResult<ModelPlan> {
        let mut model =
            tract_onnx::onnx().model_for_read(&mut Cursor::new(model_bytes))?;
        model.set_input_fact(
            0,
            InferenceFact::dt_shape(f32::datum_type(), input_shape),
        )?;
        reorder_outputs(&mut model, output_names)?;
        model.into_optimized()?.into_runnable()
    };
    load().map_err(|error| format!("{error_prefix}：{error}"))
}

fn yunet_plan() -> Result<&'static ModelPlan, String> {
    let size = YUNET_INPUT_SIZE as usize;
    YUNET_PLAN
        .get_or_init(|| {
            load_plan(
                include_bytes!("../../assets/models/face_detection_yunet_2023mar.onnx"),
                [1, 3, size, size],
                &YUNET_OUTPUT_NAMES,
                "人脸检测失败",
            )
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// RGBA 双线性缩放到 640×640，转 BGR 后按 NCHW 组织为 f32（值 0..255，无归一化）。
pub fn preprocess_yunet(image: &RgbaImage) -> Vec<f32> {
    let size = YUNET_INPUT_SIZE as usize;
    let plane = size * size;
    if image.width() == 0 || image.height() == 0 {
        return vec![0.0; 3 * plane];
    }
    let resized = image::imageops::resize(
        image,
        YUNET_INPUT_SIZE,
        YUNET_INPUT_SIZE,
        FilterType::Triangle,
    );
    let mut output = vec![0.0f32; 3 * plane];
    for (index, pixel) in resized.pixels().enumerate() {
        let [r, g, b, _] = pixel.0;
        output[index] = f32::from(b);
        output[plane + index] = f32::from(g);
        output[2 * plane + index] = f32::from(r);
    }
    output
}

/// 按 YuNet 解码公式处理单个 stride 的候选，坐标位于 640×640 模型输入空间。
pub fn decode_yunet_stride(
    cls: &[f32],
    obj: &[f32],
    bbox: &[f32],
    kps: &[f32],
    cols: usize,
    rows: usize,
    stride: u32,
    score_threshold: f32,
) -> Vec<Face> {
    let count = cols.saturating_mul(rows);
    if cls.len() < count
        || obj.len() < count
        || bbox.len() < count.saturating_mul(4)
        || kps.len() < count.saturating_mul(10)
    {
        return Vec::new();
    }
    let stride = stride as f32;
    let mut faces = Vec::new();
    for row in 0..rows {
        for col in 0..cols {
            let index = row * cols + col;
            let cls_score = cls[index].clamp(0.0, 1.0);
            let obj_score = obj[index].clamp(0.0, 1.0);
            let score = (cls_score * obj_score).sqrt();
            if !(score >= score_threshold) {
                continue;
            }
            let bbox_start = index * 4;
            let dx = bbox[bbox_start];
            let dy = bbox[bbox_start + 1];
            let log_w = bbox[bbox_start + 2];
            let log_h = bbox[bbox_start + 3];
            let cx = (col as f32 + dx) * stride;
            let cy = (row as f32 + dy) * stride;
            let width = log_w.exp() * stride;
            let height = log_h.exp() * stride;
            let kps_start = index * 10;
            let mut landmarks = [[0.0f32; 2]; 5];
            for (n, landmark) in landmarks.iter_mut().enumerate() {
                let lx = (kps[kps_start + 2 * n] + col as f32) * stride;
                let ly = (kps[kps_start + 2 * n + 1] + row as f32) * stride;
                *landmark = [lx, ly];
            }
            faces.push(Face {
                x: cx - width / 2.0,
                y: cy - height / 2.0,
                width,
                height,
                confidence: score,
                landmarks,
            });
        }
    }
    faces
}

fn box_iou(a: &Face, b: &Face) -> f32 {
    let ax2 = a.x + a.width;
    let ay2 = a.y + a.height;
    let bx2 = b.x + b.width;
    let by2 = b.y + b.height;
    let inter_width = (ax2.min(bx2) - a.x.max(b.x)).max(0.0);
    let inter_height = (ay2.min(by2) - a.y.max(b.y)).max(0.0);
    let intersection = inter_width * inter_height;
    let union = a.width * a.height + b.width * b.height - intersection;
    if union <= 0.0 {
        0.0
    } else {
        intersection / union
    }
}

/// 按置信度降序贪心 NMS：与已保留框的 IoU 大于阈值则抑制。
pub fn nms_faces(faces: &[Face], iou_threshold: f32) -> Vec<Face> {
    let mut sorted = faces.to_vec();
    sorted.sort_by(|left, right| {
        right
            .confidence
            .partial_cmp(&left.confidence)
            .unwrap_or(Ordering::Equal)
    });
    let mut kept: Vec<Face> = Vec::new();
    for candidate in sorted {
        let suppressed = kept
            .iter()
            .any(|existing| box_iou(&candidate, existing) > iou_threshold);
        if !suppressed {
            kept.push(candidate);
        }
    }
    kept
}

/// 把 640×640 模型空间的坐标缩放到目标图像并钳制到图像边界，保持输入顺序。
pub fn scale_faces(
    faces: &[Face],
    scale_x: f32,
    scale_y: f32,
    width: u32,
    height: u32,
) -> Vec<Face> {
    let max_x = width as f32;
    let max_y = height as f32;
    faces
        .iter()
        .map(|face| {
            let x = face.x * scale_x;
            let y = face.y * scale_y;
            let w = face.width * scale_x;
            let h = face.height * scale_y;
            let x1 = x.clamp(0.0, max_x);
            let y1 = y.clamp(0.0, max_y);
            let x2 = (x + w).clamp(0.0, max_x);
            let y2 = (y + h).clamp(0.0, max_y);
            let mut landmarks = [[0.0f32; 2]; 5];
            for (landmark, source) in landmarks.iter_mut().zip(face.landmarks.iter()) {
                *landmark = [
                    (source[0] * scale_x).clamp(0.0, max_x),
                    (source[1] * scale_y).clamp(0.0, max_y),
                ];
            }
            Face {
                x: x1,
                y: y1,
                width: x2 - x1,
                height: y2 - y1,
                confidence: face.confidence,
                landmarks,
            }
        })
        .collect()
}

fn run_yunet(input: Vec<f32>) -> Result<Vec<Vec<f32>>, String> {
    let plan = yunet_plan()?;
    let size = YUNET_INPUT_SIZE as usize;
    let tensor = Tensor::from_shape(&[1, 3, size, size], &input)
        .map_err(|error| format!("人脸检测失败：{error}"))?;
    let outputs = plan
        .run(tvec![tensor.into_tvalue()])
        .map_err(|error| format!("人脸检测失败：{error}"))?;
    if outputs.len() != YUNET_OUTPUT_NAMES.len() {
        return Err(format!(
            "人脸检测失败：模型输出数量异常（期望 {}，实际 {}）",
            YUNET_OUTPUT_NAMES.len(),
            outputs.len()
        ));
    }
    let mut flattened = Vec::with_capacity(outputs.len());
    for output in &outputs {
        let view = output
            .to_array_view::<f32>()
            .map_err(|error| format!("人脸检测失败：{error}"))?;
        flattened.push(view.iter().copied().collect::<Vec<f32>>());
    }
    Ok(flattened)
}

/// 检测图像中的人脸，返回按置信度降序排列、已换算到图像像素坐标的人脸列表。
pub fn detect_faces(image: &RgbaImage) -> Result<Vec<Face>, String> {
    let input = preprocess_yunet(image);
    let outputs = run_yunet(input)?;
    let output_by_name = |name: &str| -> Result<&[f32], String> {
        let index = YUNET_OUTPUT_NAMES
            .iter()
            .position(|&candidate| candidate == name)
            .ok_or_else(|| format!("人脸检测失败：未知输出名 {name}"))?;
        Ok(&outputs[index])
    };

    let mut candidates = Vec::new();
    for stride in [8u32, 16, 32] {
        let cols = (YUNET_INPUT_SIZE / stride) as usize;
        let rows = cols;
        let cls = output_by_name(&format!("cls_{stride}"))?;
        let obj = output_by_name(&format!("obj_{stride}"))?;
        let bbox = output_by_name(&format!("bbox_{stride}"))?;
        let kps = output_by_name(&format!("kps_{stride}"))?;
        let mut decoded = decode_yunet_stride(
            cls,
            obj,
            bbox,
            kps,
            cols,
            rows,
            stride,
            FACE_SCORE_THRESHOLD,
        );
        candidates.append(&mut decoded);
    }

    let faces = nms_faces(&candidates, FACE_NMS_THRESHOLD);
    let (width, height) = image.dimensions();
    let scale_x = width as f32 / YUNET_INPUT_SIZE as f32;
    let scale_y = height as f32 / YUNET_INPUT_SIZE as f32;
    let mut scaled = scale_faces(&faces, scale_x, scale_y, width, height);
    scaled.sort_by(|left, right| {
        right
            .confidence
            .partial_cmp(&left.confidence)
            .unwrap_or(Ordering::Equal)
    });
    Ok(scaled)
}
