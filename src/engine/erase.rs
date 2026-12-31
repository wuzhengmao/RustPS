//! AI 擦除/修复：按矩形选区对区域像素做分层扩散填充。

use image::RgbaImage;
use serde::{Deserialize, Serialize};

/// 擦除区域矩形（像素坐标，相对当前渲染结果）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct EraseRegion {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl EraseRegion {
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// 校验擦除区域宽高非零且完全位于 `width × height` 图像内（64 位运算防止溢出）。
pub fn validate_erase_region(region: EraseRegion, width: u32, height: u32) -> Result<(), String> {
    if region.width == 0 || region.height == 0 {
        return Err("擦除区域宽高必须大于 0".to_string());
    }
    if u64::from(region.x) + u64::from(region.width) > u64::from(width)
        || u64::from(region.y) + u64::from(region.height) > u64::from(height)
    {
        return Err("擦除区域超出图像范围".to_string());
    }
    Ok(())
}

/// 区域越界或零宽高时返回原图副本（防御，不 panic）。
fn region_in_bounds(region: EraseRegion, width: u32, height: u32) -> bool {
    region.width > 0
        && region.height > 0
        && u64::from(region.x) + u64::from(region.width) <= u64::from(width)
        && u64::from(region.y) + u64::from(region.height) <= u64::from(height)
}

/// 对矩形区域内的像素做分层扩散填充：区域外像素为已知，按到区域外的最小 4 邻域步数分层，
/// 逐层取已知 4 邻域像素的通道均值（四舍五入），同层像素互不影响。
pub fn erase_region(image: &RgbaImage, region: EraseRegion) -> RgbaImage {
    let (width, height) = image.dimensions();
    if !region_in_bounds(region, width, height) {
        return image.clone();
    }
    if region.x == 0 && region.y == 0 && region.width >= width && region.height >= height {
        return image.clone();
    }

    let w = width as usize;
    let h = height as usize;
    let mut layers = vec![0u32; w * h];
    let mut queue: std::collections::VecDeque<(usize, usize)> = std::collections::VecDeque::new();
    for y in region.y..region.y + region.height {
        for x in region.x..region.x + region.width {
            layers[y as usize * w + x as usize] = u32::MAX;
        }
    }
    // 与区域外 4 邻接的区域像素为第 1 层。
    for y in region.y..region.y + region.height {
        for x in region.x..region.x + region.width {
            let ux = x as usize;
            let uy = y as usize;
            let touches_outside = [
                (ux.wrapping_sub(1), uy),
                (ux + 1, uy),
                (ux, uy.wrapping_sub(1)),
                (ux, uy + 1),
            ]
            .iter()
            .any(|&(nx, ny)| nx < w && ny < h && layers[ny * w + nx] == 0);
            if touches_outside {
                layers[uy * w + ux] = 1;
                queue.push_back((ux, uy));
            }
        }
    }
    // 向区域内部按层扩展。
    while let Some((x, y)) = queue.pop_front() {
        let layer = layers[y * w + x];
        let neighbors = [
            (x.wrapping_sub(1), y),
            (x + 1, y),
            (x, y.wrapping_sub(1)),
            (x, y + 1),
        ];
        for (nx, ny) in neighbors {
            if nx < w && ny < h && layers[ny * w + nx] == u32::MAX {
                layers[ny * w + nx] = layer + 1;
                queue.push_back((nx, ny));
            }
        }
    }

    let mut output = image.clone();
    let max_layer = layers.iter().copied().filter(|&l| l != u32::MAX).max().unwrap_or(0);
    for layer in 1..=max_layer {
        let mut updates: Vec<(u32, u32, [u8; 4])> = Vec::new();
        for y in region.y..region.y + region.height {
            for x in region.x..region.x + region.width {
                let ux = x as usize;
                let uy = y as usize;
                if layers[uy * w + ux] != layer {
                    continue;
                }
                let neighbors = [
                    (ux.wrapping_sub(1), uy),
                    (ux + 1, uy),
                    (ux, uy.wrapping_sub(1)),
                    (ux, uy + 1),
                ];
                let mut sums = [0u32; 4];
                let mut count = 0u32;
                for &(nx, ny) in &neighbors {
                    if nx >= w || ny >= h {
                        continue;
                    }
                    let neighbor_layer = layers[ny * w + nx];
                    if neighbor_layer >= layer {
                        continue;
                    }
                    let pixel = output.get_pixel(nx as u32, ny as u32);
                    for (channel, sum) in sums.iter_mut().enumerate() {
                        *sum += u32::from(pixel[channel]);
                    }
                    count += 1;
                }
                if count == 0 {
                    continue;
                }
                let mut filled = [0u8; 4];
                for (channel, value) in filled.iter_mut().enumerate() {
                    *value = ((sums[channel] + count / 2) / count) as u8;
                }
                updates.push((x, y, filled));
            }
        }
        for (x, y, pixel) in updates {
            output.put_pixel(x, y, image::Rgba(pixel));
        }
    }
    output
}
