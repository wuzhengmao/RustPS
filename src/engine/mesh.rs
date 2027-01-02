//! 参考图网格变形：478 点关键点检测、参考归一化与 468 点三角网格仿射变形。

use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

use image::{Rgba, RgbaImage};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use tract_onnx::prelude::*;

use super::face::{Face, detect_faces};
use super::image::ImageDocument;

/// 关键点模型输入边长（正方形）。
pub const MESH_INPUT_SIZE: u32 = 256;
/// 关键点模型输出的点数（468 个网格顶点 + 10 个虹膜点）。
pub const MESH_POINT_COUNT: usize = 478;
/// 参与网格变形的顶点数（不含虹膜点）。
pub const MESH_VERTEX_COUNT: usize = 468;
/// 右眼外角关键点下标。
pub const MESH_EYE_RIGHT: usize = 33;
/// 左眼外角关键点下标。
pub const MESH_EYE_LEFT: usize = 263;
/// 人脸存在概率阈值。
pub const MESH_PRESENCE_THRESHOLD: f32 = 0.5;
/// 参考变形强度下界。
pub const MESH_STRENGTH_MIN: f32 = 0.0;
/// 参考变形强度上界。
pub const MESH_STRENGTH_MAX: f32 = 1.0;
/// 载入参考照片后默认使用的强度。
pub const MESH_DEFAULT_STRENGTH: f32 = 0.8;
/// 人脸裁剪边长相对人脸框最大边的倍数。
pub const MESH_CROP_SCALE: f32 = 1.5;
/// 人脸裁剪中心在脸框高度方向上的比例。
pub const MESH_CROP_CENTER_Y: f32 = 0.45;
/// 外框环相对网格包围盒最大边的外推比例。
pub const MESH_FRAME_MARGIN: f32 = 0.25;
/// 双眼外角最小距离，小于该值视为退化。
pub const MESH_MIN_EYE_DISTANCE: f32 = 1e-3;

/// 468 个归一化网格顶点的坐标。
pub type MeshPoints = [[f32; 2]; MESH_VERTEX_COUNT];

/// 参考图网格变形参数：强度与归一化参考关键点。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshWarp {
    pub strength: f32,
    pub reference: MeshPoints,
}

impl Default for MeshWarp {
    fn default() -> Self {
        Self {
            strength: 0.0,
            reference: [[0.0; 2]; MESH_VERTEX_COUNT],
        }
    }
}

impl MeshWarp {
    /// 是否已载入参考关键点（任一坐标非零）。
    pub fn has_reference(&self) -> bool {
        self.reference
            .iter()
            .any(|point| point[0] != 0.0 || point[1] != 0.0)
    }

    /// 是否不产生任何变形效果。
    pub fn is_identity(&self) -> bool {
        self.strength == 0.0 || !self.has_reference()
    }
}

impl Serialize for MeshWarp {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        #[derive(Serialize)]
        struct MeshWarpRef<'a> {
            strength: f32,
            reference: &'a [[f32; 2]],
        }
        MeshWarpRef {
            strength: self.strength,
            reference: &self.reference[..],
        }
        .serialize(serializer)
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct MeshWarpRepr {
    strength: f32,
    reference: Vec<[f32; 2]>,
}

impl<'de> Deserialize<'de> for MeshWarp {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let repr = MeshWarpRepr::deserialize(deserializer)?;
        let mut reference = [[0.0f32; 2]; MESH_VERTEX_COUNT];
        if !repr.reference.is_empty() {
            if repr.reference.len() != MESH_VERTEX_COUNT {
                return Err(D::Error::custom("参考关键点数量必须为 468"));
            }
            for (slot, point) in reference.iter_mut().zip(repr.reference.iter()) {
                *slot = *point;
            }
        }
        Ok(MeshWarp {
            strength: repr.strength,
            reference,
        })
    }
}

/// 校验参考变形参数：强度须为有限值且在 [0, 1]，参考坐标须全部有限。
pub fn validate_mesh_warp(warp: &MeshWarp) -> Result<(), String> {
    if !warp.strength.is_finite() {
        return Err("参考变形强度必须是有限数值".to_string());
    }
    if warp.strength < MESH_STRENGTH_MIN || warp.strength > MESH_STRENGTH_MAX {
        return Err(format!(
            "参考变形强度 {} 超出允许范围 [0, 1]",
            warp.strength
        ));
    }
    for point in &warp.reference {
        if !point[0].is_finite() || !point[1].is_finite() {
            return Err("参考关键点必须是有限数值".to_string());
        }
    }
    Ok(())
}

/// 由双眼外角建立正交坐标系：原点、u 轴、v 轴与眼距。
fn eye_frame(points: &[[f32; 2]; MESH_POINT_COUNT]) -> Option<([f32; 2], [f32; 2], [f32; 2], f32)> {
    let right = points[MESH_EYE_RIGHT];
    let left = points[MESH_EYE_LEFT];
    let dx = left[0] - right[0];
    let dy = left[1] - right[1];
    let distance = (dx * dx + dy * dy).sqrt();
    if !distance.is_finite() || distance < MESH_MIN_EYE_DISTANCE {
        return None;
    }
    let origin = [(right[0] + left[0]) / 2.0, (right[1] + left[1]) / 2.0];
    let u = [dx / distance, dy / distance];
    let v = [-u[1], u[0]];
    Some((origin, u, v, distance))
}

/// 把 478 点关键点归一化到双眼外角坐标系（眼距 = 1、双眼水平、原点为眼中点）。
pub fn normalize_reference(points: &[[f32; 2]; MESH_POINT_COUNT]) -> Option<MeshPoints> {
    let (origin, u, v, distance) = eye_frame(points)?;
    let mut output = [[0.0f32; 2]; MESH_VERTEX_COUNT];
    for (index, slot) in output.iter_mut().enumerate() {
        let rel_x = points[index][0] - origin[0];
        let rel_y = points[index][1] - origin[1];
        *slot = [
            (rel_x * u[0] + rel_y * u[1]) / distance,
            (rel_x * v[0] + rel_y * v[1]) / distance,
        ];
    }
    Some(output)
}

/// 按当前人脸的双眼坐标系把归一化参考还原到当前图像坐标。
pub fn align_reference(
    reference: &MeshPoints,
    source: &[[f32; 2]; MESH_POINT_COUNT],
) -> Option<MeshPoints> {
    let (origin, u, v, distance) = eye_frame(source)?;
    let mut output = [[0.0f32; 2]; MESH_VERTEX_COUNT];
    for (index, slot) in output.iter_mut().enumerate() {
        let along_u = reference[index][0] * distance;
        let along_v = reference[index][1] * distance;
        *slot = [
            origin[0] + u[0] * along_u + v[0] * along_v,
            origin[1] + u[1] * along_u + v[1] * along_v,
        ];
    }
    Some(output)
}

/// 按强度线性混合当前顶点与目标顶点（强度钳制到 [0, 1]）。
pub fn blend_mesh_points(source: &MeshPoints, target: &MeshPoints, strength: f32) -> MeshPoints {
    let s = strength.clamp(0.0, 1.0);
    std::array::from_fn(|index| {
        [
            source[index][0] + s * (target[index][0] - source[index][0]),
            source[index][1] + s * (target[index][1] - source[index][1]),
        ]
    })
}

/// MediaPipe 规范人脸网格拓扑：顶点、三角形与有序边界闭环。
pub struct MeshTopology {
    pub vertices: Vec<[f32; 3]>,
    pub triangles: Vec<[u16; 3]>,
    pub boundary: Vec<u16>,
}

static MESH_TOPOLOGY: OnceLock<MeshTopology> = OnceLock::new();

/// 统计只属于一个三角形的无向边并追踪成有序边界闭环。
fn boundary_loop(triangles: &[[u16; 3]]) -> Vec<u16> {
    let mut edge_counts: HashMap<(u16, u16), usize> = HashMap::new();
    for triangle in triangles {
        for (a, b) in [
            (triangle[0], triangle[1]),
            (triangle[1], triangle[2]),
            (triangle[2], triangle[0]),
        ] {
            let key = if a <= b { (a, b) } else { (b, a) };
            *edge_counts.entry(key).or_insert(0) += 1;
        }
    }
    let mut adjacency: HashMap<u16, Vec<u16>> = HashMap::new();
    for (&(a, b), &count) in &edge_counts {
        if count == 1 {
            adjacency.entry(a).or_default().push(b);
            adjacency.entry(b).or_default().push(a);
        }
    }
    let Some(&start) = adjacency.keys().min() else {
        return Vec::new();
    };
    let mut ordered = Vec::new();
    let mut visited = std::collections::HashSet::new();
    let mut current = start;
    loop {
        ordered.push(current);
        visited.insert(current);
        let Some(neighbors) = adjacency.get(&current) else {
            break;
        };
        let Some(&next) = neighbors.iter().find(|&&neighbor| !visited.contains(&neighbor)) else {
            break;
        };
        current = next;
    }
    ordered
}

fn parse_topology() -> MeshTopology {
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    for line in include_str!("../../assets/models/canonical_face_model.obj").lines() {
        let mut parts = line.split_whitespace();
        match parts.next() {
            Some("v") => {
                let x = parts.next().and_then(|token| token.parse().ok()).unwrap_or(0.0);
                let y = parts.next().and_then(|token| token.parse().ok()).unwrap_or(0.0);
                let z = parts.next().and_then(|token| token.parse().ok()).unwrap_or(0.0);
                vertices.push([x, y, z]);
            }
            Some("f") => {
                let mut indices = [0u16; 3];
                let mut count = 0;
                for token in parts {
                    if count >= 3 {
                        break;
                    }
                    let value = token
                        .split('/')
                        .next()
                        .and_then(|number| number.parse::<u16>().ok())
                        .unwrap_or(0);
                    indices[count] = value.saturating_sub(1);
                    count += 1;
                }
                if count == 3 {
                    triangles.push(indices);
                }
            }
            _ => {}
        }
    }
    let boundary = boundary_loop(&triangles);
    MeshTopology {
        vertices,
        triangles,
        boundary,
    }
}

/// 解析内嵌的规范人脸网格（468 顶点、898 三角形、36 个边界顶点），只解析一次。
pub fn mesh_topology() -> &'static MeshTopology {
    MESH_TOPOLOGY.get_or_init(parse_topology)
}

/// 双线性采样 RGBA（坐标钳制到图像范围，四通道插值并四舍五入）。
fn sample_bilinear(image: &RgbaImage, x: f32, y: f32) -> [u8; 4] {
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return [0; 4];
    }
    let max_x = (width - 1) as f32;
    let max_y = (height - 1) as f32;
    let x = if x.is_finite() { x.clamp(0.0, max_x) } else { 0.0 };
    let y = if y.is_finite() { y.clamp(0.0, max_y) } else { 0.0 };
    let x0 = x.floor();
    let y0 = y.floor();
    let fx = x - x0;
    let fy = y - y0;
    let x0 = x0 as u32;
    let y0 = y0 as u32;
    let x1 = (x0 + 1).min(width - 1);
    let y1 = (y0 + 1).min(height - 1);
    let top_left = image.get_pixel(x0, y0).0;
    let top_right = image.get_pixel(x1, y0).0;
    let bottom_left = image.get_pixel(x0, y1).0;
    let bottom_right = image.get_pixel(x1, y1).0;
    let mut out = [0u8; 4];
    for channel in 0..4 {
        let top = f32::from(top_left[channel]) * (1.0 - fx) + f32::from(top_right[channel]) * fx;
        let bottom =
            f32::from(bottom_left[channel]) * (1.0 - fx) + f32::from(bottom_right[channel]) * fx;
        let value = top * (1.0 - fy) + bottom * fy;
        out[channel] = value.round().clamp(0.0, 255.0) as u8;
    }
    out
}

fn cross(ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    ax * by - ay * bx
}

/// 对当前图像按源网格到目标网格做分段仿射逆映射变形（外框环渐隐到 0）。
pub fn warp_mesh(image: &RgbaImage, source: &MeshPoints, target: &MeshPoints) -> RgbaImage {
    let topology = mesh_topology();
    let boundary = &topology.boundary;

    let mut centroid = [0.0f32; 2];
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for point in source {
        centroid[0] += point[0];
        centroid[1] += point[1];
        min_x = min_x.min(point[0]);
        max_x = max_x.max(point[0]);
        min_y = min_y.min(point[1]);
        max_y = max_y.max(point[1]);
    }
    let scale = 1.0 / MESH_VERTEX_COUNT as f32;
    centroid[0] *= scale;
    centroid[1] *= scale;
    let hull_width = max_x - min_x;
    let hull_height = max_y - min_y;
    let margin = MESH_FRAME_MARGIN * hull_width.max(hull_height);

    let frame_vertices: Vec<[f32; 2]> = boundary
        .iter()
        .map(|&vertex| {
            let point = source[vertex as usize];
            let dir_x = point[0] - centroid[0];
            let dir_y = point[1] - centroid[1];
            let length = (dir_x * dir_x + dir_y * dir_y).sqrt();
            if length.is_finite() && length > 0.0 {
                [
                    point[0] + dir_x / length * margin,
                    point[1] + dir_y / length * margin,
                ]
            } else {
                point
            }
        })
        .collect();
    let frame_index = |vertex: u16| -> usize {
        boundary
            .iter()
            .position(|&candidate| candidate == vertex)
            .map(|index| MESH_VERTEX_COUNT + index)
            .unwrap_or(MESH_VERTEX_COUNT)
    };

    let mut source_all: Vec<[f32; 2]> = Vec::with_capacity(MESH_VERTEX_COUNT + frame_vertices.len());
    source_all.extend_from_slice(&source[..]);
    source_all.extend_from_slice(&frame_vertices);
    let mut target_all: Vec<[f32; 2]> = Vec::with_capacity(MESH_VERTEX_COUNT + frame_vertices.len());
    target_all.extend_from_slice(&target[..]);
    target_all.extend_from_slice(&frame_vertices);

    let mut triangles: Vec<[u16; 3]> = topology.triangles.clone();
    if boundary.len() >= 2 {
        for index in 0..boundary.len() {
            let a = boundary[index];
            let b = boundary[(index + 1) % boundary.len()];
            let frame_a = frame_index(a) as u16;
            let frame_b = frame_index(b) as u16;
            triangles.push([a, b, frame_b]);
            triangles.push([a, frame_b, frame_a]);
        }
    }

    let (width, height) = image.dimensions();
    let mut output = image.clone();
    if width == 0 || height == 0 {
        return output;
    }
    let mut written = vec![false; (width as usize) * (height as usize)];
    for &[i0, i1, i2] in &triangles {
        let a = target_all[i0 as usize];
        let b = target_all[i1 as usize];
        let c = target_all[i2 as usize];
        if !a[0].is_finite()
            || !a[1].is_finite()
            || !b[0].is_finite()
            || !b[1].is_finite()
            || !c[0].is_finite()
            || !c[1].is_finite()
        {
            continue;
        }
        let area = cross(b[0] - a[0], b[1] - a[1], c[0] - a[0], c[1] - a[1]);
        if !area.is_finite() || area.abs() < 1e-6 {
            continue;
        }
        let min_px = a[0].min(b[0]).min(c[0]).floor() as i64;
        let max_px = a[0].max(b[0]).max(c[0]).ceil() as i64;
        let min_py = a[1].min(b[1]).min(c[1]).floor() as i64;
        let max_py = a[1].max(b[1]).max(c[1]).ceil() as i64;
        let start_x = min_px.max(0);
        let end_x = max_px.min(width as i64 - 1);
        let start_y = min_py.max(0);
        let end_y = max_py.min(height as i64 - 1);
        if start_x > end_x || start_y > end_y {
            continue;
        }
        let s0 = source_all[i0 as usize];
        let s1 = source_all[i1 as usize];
        let s2 = source_all[i2 as usize];
        for y in start_y..=end_y {
            for x in start_x..=end_x {
                let index = y as usize * width as usize + x as usize;
                if written[index] {
                    continue;
                }
                let px = x as f32;
                let py = y as f32;
                let w1 = cross(b[0] - px, b[1] - py, c[0] - px, c[1] - py) / area;
                let w2 = cross(c[0] - px, c[1] - py, a[0] - px, a[1] - py) / area;
                let w3 = 1.0 - w1 - w2;
                if w1 < -1e-4 || w2 < -1e-4 || w3 < -1e-4 {
                    continue;
                }
                let qx = w1 * s0[0] + w2 * s1[0] + w3 * s2[0];
                let qy = w1 * s0[1] + w2 * s1[1] + w3 * s2[1];
                output.put_pixel(
                    x as u32,
                    y as u32,
                    Rgba(sample_bilinear(image, qx, qy)),
                );
                written[index] = true;
            }
        }
    }
    output
}

const MESH_OUTPUT_NAMES: [&str; 3] = ["Identity", "Identity_1", "Identity_2"];

type ModelPlan = TypedRunnableModel<TypedModel>;

static MESH_PLAN: OnceLock<Result<ModelPlan, String>> = OnceLock::new();

fn mesh_plan() -> Result<&'static ModelPlan, String> {
    let size = MESH_INPUT_SIZE as usize;
    MESH_PLAN
        .get_or_init(|| {
            super::face::load_plan(
                include_bytes!("../../assets/models/face_landmarks_478.onnx"),
                [1, size, size, 3],
                &MESH_OUTPUT_NAMES,
                "人脸关键点检测失败",
            )
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// 双线性采样 RGB（clamp 到图像范围），返回 0..255 浮点通道值。
fn sample_bilinear_rgb(image: &RgbaImage, x: f32, y: f32) -> [f32; 3] {
    let (width, height) = image.dimensions();
    let max_x = (width - 1) as f32;
    let max_y = (height - 1) as f32;
    let x = if x.is_finite() { x.clamp(0.0, max_x) } else { 0.0 };
    let y = if y.is_finite() { y.clamp(0.0, max_y) } else { 0.0 };
    let x0 = x.floor();
    let y0 = y.floor();
    let fx = x - x0;
    let fy = y - y0;
    let x0 = x0 as u32;
    let y0 = y0 as u32;
    let x1 = (x0 + 1).min(width - 1);
    let y1 = (y0 + 1).min(height - 1);
    let top_left = image.get_pixel(x0, y0).0;
    let top_right = image.get_pixel(x1, y0).0;
    let bottom_left = image.get_pixel(x0, y1).0;
    let bottom_right = image.get_pixel(x1, y1).0;
    let mut out = [0.0f32; 3];
    for channel in 0..3 {
        let top = f32::from(top_left[channel]) * (1.0 - fx) + f32::from(top_right[channel]) * fx;
        let bottom =
            f32::from(bottom_left[channel]) * (1.0 - fx) + f32::from(bottom_right[channel]) * fx;
        out[channel] = top * (1.0 - fy) + bottom * fy;
    }
    out
}

/// 在最大人脸方裁 256×256 上检测 478 点关键点并映射回原图坐标。
pub fn detect_mesh_landmarks(
    image: &RgbaImage,
    face: &Face,
) -> Result<[[f32; 2]; MESH_POINT_COUNT], String> {
    let (image_width, image_height) = image.dimensions();
    if face.width <= 0.0 || face.height <= 0.0 || image_width == 0 || image_height == 0 {
        return Err("人脸关键点检测失败：人脸尺寸无效".to_string());
    }
    let right_eye = face.landmarks[0];
    let left_eye = face.landmarks[1];
    let angle = (left_eye[1] - right_eye[1]).atan2(left_eye[0] - right_eye[0]);
    let center = [
        face.x + 0.5 * face.width,
        face.y + MESH_CROP_CENTER_Y * face.height,
    ];
    let side = MESH_CROP_SCALE * face.width.max(face.height);
    let size = MESH_INPUT_SIZE as usize;
    let cos = angle.cos();
    let sin = angle.sin();
    let mut input = vec![0.0f32; size * size * 3];
    for py in 0..size {
        let dy = (py as f32 / size as f32 - 0.5) * side;
        for px in 0..size {
            let dx = (px as f32 / size as f32 - 0.5) * side;
            let sx = center[0] + cos * dx - sin * dy;
            let sy = center[1] + sin * dx + cos * dy;
            let rgb = sample_bilinear_rgb(image, sx, sy);
            let offset = (py * size + px) * 3;
            input[offset] = rgb[0] / 255.0;
            input[offset + 1] = rgb[1] / 255.0;
            input[offset + 2] = rgb[2] / 255.0;
        }
    }

    let plan = mesh_plan()?;
    let tensor = Tensor::from_shape(&[1, size, size, 3], &input)
        .map_err(|error| format!("人脸关键点检测失败：{error}"))?;
    let outputs = plan
        .run(tvec![tensor.into_tvalue()])
        .map_err(|error| format!("人脸关键点检测失败：{error}"))?;
    if outputs.len() != MESH_OUTPUT_NAMES.len() {
        return Err(format!(
            "人脸关键点检测失败：模型输出数量异常（期望 {}，实际 {}）",
            MESH_OUTPUT_NAMES.len(),
            outputs.len()
        ));
    }
    let presence_view = outputs[1]
        .to_array_view::<f32>()
        .map_err(|error| format!("人脸关键点检测失败：{error}"))?;
    let raw = presence_view.iter().next().copied().unwrap_or(0.0);
    let presence = 1.0 / (1.0 + (-raw).exp());
    if !(presence >= MESH_PRESENCE_THRESHOLD) {
        return Err("人脸关键点检测失败：未检测到人脸".to_string());
    }
    let landmark_view = outputs[0]
        .to_array_view::<f32>()
        .map_err(|error| format!("人脸关键点检测失败：{error}"))?;
    let flat: Vec<f32> = landmark_view.iter().copied().collect();
    if flat.len() < MESH_POINT_COUNT * 3 {
        return Err(format!(
            "人脸关键点检测失败：关键点输出长度异常（期望至少 {}，实际 {}）",
            MESH_POINT_COUNT * 3,
            flat.len()
        ));
    }
    let mut points = [[0.0f32; 2]; MESH_POINT_COUNT];
    for (index, point) in points.iter_mut().enumerate() {
        let px = flat[index * 3];
        let py = flat[index * 3 + 1];
        let dx = (px / MESH_INPUT_SIZE as f32 - 0.5) * side;
        let dy = (py / MESH_INPUT_SIZE as f32 - 0.5) * side;
        point[0] = center[0] + cos * dx - sin * dy;
        point[1] = center[1] + sin * dx + cos * dy;
    }
    Ok(points)
}

/// 从图像检测最大人脸并提取归一化参考关键点；无脸返回 `Ok(None)`。
pub fn extract_reference_landmarks(image: &RgbaImage) -> Result<Option<MeshPoints>, String> {
    let faces = detect_faces(image).map_err(|error| format!("参考关键点检测失败：{error}"))?;
    let Some(face) = faces
        .iter()
        .max_by(|a, b| (a.width * a.height).total_cmp(&(b.width * b.height)))
    else {
        return Ok(None);
    };
    let points = detect_mesh_landmarks(image, face)
        .map_err(|error| format!("参考关键点检测失败：{error}"))?;
    let reference = normalize_reference(&points)
        .ok_or_else(|| "参考关键点检测失败：人脸关键点退化".to_string())?;
    Ok(Some(reference))
}

/// 读取参考照片文件并提取归一化参考关键点。
pub fn extract_reference_from_file(path: &Path) -> Result<Option<MeshPoints>, String> {
    let document =
        ImageDocument::open(path).map_err(|error| format!("参考照片加载失败：{error}"))?;
    extract_reference_landmarks(&document.pixels)
}

/// 对当前人脸应用参考变形：检测关键点、对齐参考、按强度混合并做网格仿射变形。
pub fn apply_mesh_warp(
    image: &RgbaImage,
    face: &Face,
    warp: &MeshWarp,
) -> Result<RgbaImage, String> {
    if warp.is_identity() {
        return Ok(image.clone());
    }
    let points = detect_mesh_landmarks(image, face)?;
    let aligned = align_reference(&warp.reference, &points)
        .ok_or_else(|| "参考变形失败：人脸关键点退化".to_string())?;
    let source: MeshPoints = std::array::from_fn(|index| [points[index][0], points[index][1]]);
    let target = blend_mesh_points(&source, &aligned, warp.strength);
    Ok(warp_mesh(image, &source, &target))
}
