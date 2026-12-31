use base64::Engine;
use image::{GenericImageView, Rgba, RgbaImage};
use rustps::engine::ImageDocument;
use rustps::llm::vision::{
    PREVIEW_JPEG_QUALITY, PREVIEW_MAX_EDGE, PREVIEW_MEDIA_TYPE, preview_base64, preview_data_url,
    preview_jpeg,
};
use rustps::llm::ChatMessage;
use serde_json::json;

fn rgba_document(width: u32, height: u32, pixel: [u8; 4]) -> ImageDocument {
    let pixels = RgbaImage::from_pixel(width, height, Rgba(pixel));
    ImageDocument::new(pixels, "test")
}

#[test]
fn preview_scales_longest_edge_to_768() {
    assert_eq!(PREVIEW_MAX_EDGE, 768);
    assert_eq!(PREVIEW_JPEG_QUALITY, 80);
    assert_eq!(PREVIEW_MEDIA_TYPE, "image/jpeg");

    for (width, height, expected_width, expected_height) in [
        (1600, 800, 768, 384),
        (800, 1600, 384, 768),
        (2000, 1000, 768, 384),
    ] {
        let document = rgba_document(width, height, [120, 130, 140, 255]);
        let (bytes, out_width, out_height) =
            preview_jpeg(&document).expect("生成预览图应成功");
        assert_eq!(
            (out_width, out_height),
            (expected_width, expected_height),
            "{width}x{height} 应缩放为 {expected_width}x{expected_height}"
        );
        assert!(out_width.max(out_height) == PREVIEW_MAX_EDGE);
        let decoded = image::load_from_memory(&bytes).expect("预览应为可解码 JPEG");
        assert_eq!(decoded.dimensions(), (expected_width, expected_height));
    }
}

#[test]
fn preview_keeps_small_images_unscaled() {
    let document = rgba_document(500, 300, [80, 160, 240, 255]);
    let (bytes, width, height) = preview_jpeg(&document).expect("生成预览图应成功");
    assert_eq!((width, height), (500, 300));
    let decoded = image::load_from_memory(&bytes).expect("预览应为可解码 JPEG");
    assert_eq!(decoded.dimensions(), (500, 300));
}

#[test]
fn preview_jpeg_decodes_and_drops_alpha() {
    let document = rgba_document(64, 48, [255, 0, 0, 0]);
    let (bytes, width, height) = preview_jpeg(&document).expect("生成预览图应成功");
    assert_eq!((width, height), (64, 48));
    let decoded = image::load_from_memory(&bytes).expect("预览应为可解码 JPEG");
    assert_eq!(decoded.color(), image::ColorType::Rgb8, "应为丢弃 alpha 的 RGB8");
    assert_eq!(decoded.dimensions(), (64, 48));
    let rgba = decoded.to_rgba8();
    let pixel = rgba.get_pixel(0, 0).0;
    assert_eq!(pixel[3], 255, "JPEG 解码后应不透明");
    assert!(pixel[0] > 200, "红色通道应保留：{pixel:?}");
    assert!(pixel[1] < 40 && pixel[2] < 40, "其他通道应接近 0：{pixel:?}");
}

#[test]
fn preview_base64_is_valid_jpeg() {
    let document = rgba_document(900, 300, [40, 90, 200, 255]);
    let (encoded, width, height) = preview_base64(&document).expect("生成 base64 预览应成功");
    assert_eq!((width, height), (768, 256));
    assert!(!encoded.contains('\n'), "base64 不应含换行");
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&encoded)
        .expect("应为合法标准 base64");
    assert!(bytes.starts_with(&[0xFF, 0xD8]), "JPEG 应以 FF D8 开头");
    let decoded = image::load_from_memory(&bytes).expect("预览应为可解码 JPEG");
    assert_eq!(decoded.dimensions(), (width, height));
}

#[test]
fn preview_data_url_uses_jpeg_prefix() {
    let document = rgba_document(300, 200, [10, 20, 30, 255]);
    let url = preview_data_url(&document).expect("生成 data URL 应成功");
    let prefix = "data:image/jpeg;base64,";
    assert!(url.starts_with(prefix), "data URL 前缀错误：{url}");
    let encoded = &url[prefix.len()..];
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .expect("data URL 载荷应为合法 base64");
    assert!(bytes.starts_with(&[0xFF, 0xD8]), "载荷应为 JPEG");
    let decoded = image::load_from_memory(&bytes).expect("载荷应为可解码 JPEG");
    assert_eq!(decoded.dimensions(), (300, 200));
}

#[test]
fn user_with_image_message_serializes_content_parts() {
    let message = ChatMessage::user_with_image("看看", "data:image/jpeg;base64,AAAA");
    let expected = json!({
        "role": "user",
        "content": [
            { "type": "text", "text": "看看" },
            { "type": "image_url", "image_url": { "url": "data:image/jpeg;base64,AAAA" } },
        ],
    });
    assert_eq!(message.to_json(), expected);
    let serialized = serde_json::to_value(&message).expect("应可序列化");
    assert_eq!(serialized, expected);
}
