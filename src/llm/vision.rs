//! 视觉上下文：生成当前渲染结果的缩略 JPEG 预览（base64 / data URL）。

use base64::Engine;
use image::imageops;
use image::{DynamicImage, RgbImage};

use crate::engine::ImageDocument;

/// 预览图最长边上限（像素）。
pub const PREVIEW_MAX_EDGE: u32 = 768;
/// 预览图 JPEG 编码质量。
pub const PREVIEW_JPEG_QUALITY: u8 = 80;
/// 预览图 MIME 类型。
pub const PREVIEW_MEDIA_TYPE: &str = "image/jpeg";

/// 生成缩略 JPEG：最长边超过上限时等比缩放，转 RGB8（丢弃 alpha）后编码。
pub fn preview_jpeg(document: &ImageDocument) -> Result<(Vec<u8>, u32, u32), String> {
    let (width, height) = document.dimensions();
    let longest = width.max(height);
    let (out_width, out_height) = if longest > PREVIEW_MAX_EDGE {
        let ratio = PREVIEW_MAX_EDGE as f32 / longest as f32;
        (
            ((width as f32 * ratio).round() as u32).max(1),
            ((height as f32 * ratio).round() as u32).max(1),
        )
    } else {
        (width, height)
    };
    let rgb: RgbImage = if (out_width, out_height) == (width, height) {
        DynamicImage::ImageRgba8(document.pixels.clone()).to_rgb8()
    } else {
        let resized = imageops::resize(
            &document.pixels,
            out_width,
            out_height,
            imageops::FilterType::Triangle,
        );
        DynamicImage::ImageRgba8(resized).to_rgb8()
    };
    let mut buffer = Vec::new();
    let mut encoder =
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buffer, PREVIEW_JPEG_QUALITY);
    encoder
        .encode_image(&rgb)
        .map_err(|error| format!("生成预览图失败：{error}"))?;
    Ok((buffer, out_width, out_height))
}

/// 返回缩略 JPEG 的标准 base64（无换行）与尺寸。
pub fn preview_base64(document: &ImageDocument) -> Result<(String, u32, u32), String> {
    let (bytes, width, height) = preview_jpeg(document)?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok((encoded, width, height))
}

/// 本轮发送了图片且失败源于模型响应时，给出可操作的补充提示。
pub fn failure_hint(error: &str, sent_image: bool) -> Option<String> {
    if !sent_image {
        return None;
    }
    if error.starts_with("LLM 网络请求失败") || error.starts_with("读取 LLM 响应失败") {
        return None;
    }
    if error.starts_with("LLM 请求失败")
        || error.starts_with("LLM 流式响应错误")
        || error.contains("SSE")
        || error.contains("流式响应")
    {
        return Some(
            "（本轮包含图片上下文；若该模型不支持图片输入，请在模型档案中关闭「支持视觉」后重试）"
                .to_string(),
        );
    }
    None
}

/// 返回缩略 JPEG 的 data URL。
pub fn preview_data_url(document: &ImageDocument) -> Result<String, String> {
    let (encoded, _, _) = preview_base64(document)?;
    Ok(format!("data:{PREVIEW_MEDIA_TYPE};base64,{encoded}"))
}
