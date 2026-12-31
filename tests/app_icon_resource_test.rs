use rustps::ui::app_icon::{APP_ICON_PNG, app_icon_rgba};

#[test]
fn app_rc_uses_numeric_icon_id() {
    let rc = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/app.rc"))
        .expect("读取 assets/app.rc");
    let has_numeric_icon = rc.lines().any(|line| {
        let upper = line.to_ascii_uppercase();
        line.starts_with("1 ") && upper.contains("ICON") && upper.contains("ICON.ICO")
    });
    assert!(has_numeric_icon, "app.rc 应包含数字 ID 1 的图标行：{rc}");
    assert!(
        !rc.contains("IDI_APP_ICON"),
        "app.rc 不应再包含命名资源 IDI_APP_ICON：{rc}"
    );
}

#[test]
fn ico_file_has_directory_entries() {
    let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/icon.ico"))
        .expect("读取 assets/icon.ico");
    assert!(bytes.len() > 6, "ICO 文件过短");
    assert_eq!(
        &bytes[0..4],
        &[0, 0, 1, 0],
        "ICO 头应为保留字节 0、类型 1"
    );
    let count = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
    assert!(count >= 1, "ICO 至少应有一个目录项");
    assert!(
        6 + 16 * count <= bytes.len(),
        "目录项区域超出文件长度：6 + 16 * {count} > {}",
        bytes.len()
    );
    for i in 0..count {
        let width = bytes[6 + i * 16];
        assert!(
            width == 0 || (16..=128).contains(&width),
            "第 {i} 项宽度字节 {width} 应为 0（代表 256）或常见尺寸"
        );
    }
}

#[test]
fn window_icon_is_still_available() {
    let rgba = app_icon_rgba();
    assert!(
        rgba.width() >= 256 && rgba.height() >= 256,
        "内嵌图标尺寸应不小于 256×256：{}×{}",
        rgba.width(),
        rgba.height()
    );
    let center = rgba.get_pixel(rgba.width() / 2, rgba.height() / 2);
    assert_eq!(center[3], 255, "内嵌图标中心像素应不透明");
    assert_eq!(
        &APP_ICON_PNG[..8],
        &[137, 80, 78, 71, 13, 10, 26, 10],
        "内嵌 PNG 魔数应为 PNG 文件头"
    );
}
