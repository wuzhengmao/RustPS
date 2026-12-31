use std::path::PathBuf;

use image::GenericImageView;
use rustps::ui::app_icon::{APP_ICON_PNG, app_icon_rgba, window_icon};

fn asset_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join(name)
}

#[test]
fn app_icon_png_decodes_to_256_rgba() {
    let rgba = app_icon_rgba();
    assert_eq!(rgba.dimensions(), (256, 256));
    assert!(
        rgba.pixels().any(|pixel| pixel[3] == 255),
        "应存在不透明像素"
    );
    assert!(
        rgba.pixels().any(|pixel| pixel[3] < 255),
        "圆角外应存在半透明或透明像素"
    );
    let decoded = image::load_from_memory(APP_ICON_PNG).expect("内嵌 PNG 应可解码");
    assert_eq!(decoded.dimensions(), (256, 256));
}

#[test]
fn window_icon_is_256_square() {
    assert_eq!(window_icon().dimensions(), (256, 256));
}

#[test]
fn icon_ico_contains_multiple_sizes() {
    let bytes = std::fs::read(asset_path("icon.ico")).expect("读取 icon.ico");
    assert!(bytes.len() >= 6, "ICO 文件过短");
    let reserved = u16::from_le_bytes([bytes[0], bytes[1]]);
    let kind = u16::from_le_bytes([bytes[2], bytes[3]]);
    let count = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
    assert_eq!(reserved, 0);
    assert_eq!(kind, 1);
    assert!(count >= 5, "ICO 条目数不足：{count}");
    assert!(bytes.len() >= 6 + 16 * count, "ICO 目录被截断");

    let mut widths = Vec::new();
    for index in 0..count {
        let entry = &bytes[6 + index * 16..6 + (index + 1) * 16];
        widths.push(entry[0]);
    }
    for expected in [16u8, 32, 48, 0] {
        assert!(
            widths.contains(&expected),
            "ICO 缺少宽度 {expected} 的条目：{widths:?}"
        );
    }
}

#[test]
fn icon_assets_exist() {
    let svg = std::fs::read_to_string(asset_path("icon.svg")).expect("读取 icon.svg");
    assert!(
        svg.trim_start().starts_with("<svg") || svg.contains("<svg"),
        "icon.svg 应为 SVG 文档"
    );
    let png = std::fs::read(asset_path("icon.png")).expect("读取 icon.png");
    assert!(!png.is_empty());
    let ico = std::fs::read(asset_path("icon.ico")).expect("读取 icon.ico");
    assert!(!ico.is_empty());
    let rc = std::fs::read_to_string(asset_path("app.rc")).expect("读取 app.rc");
    assert!(rc.contains("icon.ico"), "app.rc 应引用 icon.ico: {rc}");
}
