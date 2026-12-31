use image::{Rgba, RgbaImage};
use rustps::engine::{person_mask, person_mask_coverage, skin_mask, upsample_mask};

#[test]
fn skin_mask_detects_skin_tones() {
    let skin_colors = [
        [224u8, 172, 140],
        [241, 194, 125],
        [200, 150, 120],
        [180, 130, 100],
    ];
    let mut image = RgbaImage::new(4, 1);
    for (x, color) in skin_colors.iter().enumerate() {
        image.put_pixel(x as u32, 0, Rgba([color[0], color[1], color[2], 255]));
    }
    let mask = skin_mask(&image);
    assert_eq!(mask.len(), 4);
    for (index, color) in skin_colors.iter().enumerate() {
        assert_eq!(mask[index], 255, "肤色 {color:?} 应被识别为皮肤");
    }
    // 固定用例
    assert_eq!(mask[0], 255);
    assert_eq!(mask[1], 255);
}

#[test]
fn skin_mask_rejects_non_skin_colors() {
    let non_skin_colors = [
        [0u8, 0, 255],
        [128, 128, 128],
        [255, 255, 255],
        [255, 0, 0],
    ];
    let mut image = RgbaImage::new(4, 1);
    for (x, color) in non_skin_colors.iter().enumerate() {
        image.put_pixel(x as u32, 0, Rgba([color[0], color[1], color[2], 255]));
    }
    let mask = skin_mask(&image);
    assert_eq!(mask, vec![0, 0, 0, 0]);
}

#[test]
fn skin_mask_matches_dimensions() {
    let image = RgbaImage::from_pixel(5, 3, Rgba([224, 172, 140, 255]));
    let mask = skin_mask(&image);
    assert_eq!(mask.len(), 15);
    for y in 0..3u32 {
        for x in 0..5u32 {
            assert_eq!(mask[(y * 5 + x) as usize], 255, "索引 ({x}, {y}) 应为肤色");
        }
    }
}

#[test]
fn upsample_mask_bilinear_matches_expected_values() {
    let source = [0.0f32, 1.0, 1.0, 0.0];
    let upsampled = upsample_mask(&source, 2, 2, 4, 4);
    assert_eq!(upsampled.len(), 16);
    let row0 = [0.0, 0.25, 0.75, 1.0];
    let row1 = [0.25, 0.375, 0.625, 0.75];
    for (x, wanted) in row0.iter().enumerate() {
        let actual = upsampled[x];
        assert!(
            (actual - wanted).abs() < 1e-4,
            "第一行第 {x} 列期望 {wanted}，实际 {actual}"
        );
    }
    for (x, wanted) in row1.iter().enumerate() {
        let actual = upsampled[4 + x];
        assert!(
            (actual - wanted).abs() < 1e-4,
            "第二行第 {x} 列期望 {wanted}，实际 {actual}"
        );
    }
    assert!(upsampled.iter().all(|&v| (0.0..=1.0).contains(&v)));
    assert!(upsample_mask(&[], 2, 2, 4, 4).is_empty());
    assert!(upsample_mask(&source, 0, 2, 4, 4).is_empty());
}

#[test]
fn person_mask_coverage_averages_values() {
    assert!((person_mask_coverage(&[1.0, 0.0, 1.0, 0.0]) - 0.5).abs() < 1e-6);
    assert_eq!(person_mask_coverage(&[]), 0.0);
    assert!((person_mask_coverage(&[2.0, -1.0]) - 0.5).abs() < 1e-6);
}

#[test]
fn person_mask_on_blank_image_has_expected_size() {
    let image = RgbaImage::from_pixel(40, 24, Rgba([0, 0, 0, 255]));
    let mask = person_mask(&image).expect("空白图应成功返回人像蒙版");
    assert_eq!(mask.len(), 960);
    for (index, value) in mask.iter().enumerate() {
        assert!(value.is_finite(), "索引 {index} 不是有限值: {value}");
        assert!(
            (0.0..=1.0).contains(value),
            "索引 {index} 超出 0..=1: {value}"
        );
    }
}
