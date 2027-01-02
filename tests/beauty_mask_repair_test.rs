use image::{Rgba, RgbaImage};
use rustps::engine::{SkinBeauty, apply_beauty, feather_radius};

fn luma(pixel: &Rgba<u8>) -> f32 {
    0.299 * f32::from(pixel[0]) + 0.587 * f32::from(pixel[1]) + 0.114 * f32::from(pixel[2])
}

#[test]
fn beauty_shadow_skin_is_whitened() {
    // 阴影里的皮肤：Y 略低于旧阈值 60、Cb 贴近旧上界 127，旧实现权重为 0，新权重约 0.385。
    let image = RgbaImage::from_pixel(4, 4, Rgba([70, 52, 55, 255]));
    let beauty = SkinBeauty {
        whiten: 1.0,
        ..SkinBeauty::default()
    };
    let out = apply_beauty(&image, &beauty, &[]);
    let pixel = *out.get_pixel(0, 0);
    assert!(
        pixel[0] > 70 + 20,
        "阴影皮肤应被美白提亮：{pixel:?}"
    );
    assert!(
        luma(&pixel) > luma(&Rgba([70, 52, 55, 255])) + 15.0,
        "亮度应明显提高：{pixel:?}"
    );
}

#[test]
fn beauty_neutral_and_dark_pixels_stay_untouched() {
    let beauty = SkinBeauty {
        smooth: 1.0,
        whiten: 1.0,
        tone: 1.0,
        blemish: 1.0,
        dark_circles: 1.0,
        nasolabial: 1.0,
        neck_lines: 1.0,
        even_tone: 1.0,
        oil_control: 1.0,
    };
    for color in [[128, 128, 128, 255], [45, 40, 45, 255], [110, 120, 140, 255]] {
        let image = RgbaImage::from_pixel(4, 4, Rgba(color));
        let out = apply_beauty(&image, &beauty, &[]);
        assert_eq!(
            *out.get_pixel(1, 1),
            Rgba(color),
            "非肤色像素必须逐字节不变：{color:?}"
        );
    }
}

#[test]
fn beauty_feather_radius_scales_with_short_side() {
    assert_eq!(feather_radius(0, 0), 2);
    assert_eq!(feather_radius(16, 16), 2);
    assert_eq!(feather_radius(64, 64), 2);
    assert_eq!(feather_radius(512, 512), 4);
    assert_eq!(feather_radius(1024, 768), 6);
    assert_eq!(feather_radius(1773, 2364), 15);
    assert_eq!(feather_radius(4000, 4000), 24);
}

#[test]
fn beauty_feather_reaches_far_from_skin_gap() {
    // 512×512 时羽化半径为 4：距 5 像素宽灰色缝隙 4 像素的皮肤像素仍受缝隙影响（蒙版权重 < 1），
    // 再远 1 像素则完全不受影响。旧的固定半径 2 在 (204,256) 处与内部像素相同。
    let mut image = RgbaImage::from_pixel(512, 512, Rgba([210, 160, 140, 255]));
    for y in 0..512 {
        for x in 196..=200 {
            image.put_pixel(x, y, Rgba([128, 128, 128, 255]));
        }
    }
    let beauty = SkinBeauty {
        whiten: 1.0,
        ..SkinBeauty::default()
    };
    let out = apply_beauty(&image, &beauty, &[]);
    let near = luma(&out.get_pixel(204, 256));
    let just_outside = luma(&out.get_pixel(205, 256));
    let interior = luma(&out.get_pixel(300, 256));
    assert!(
        near + 2.0 < just_outside,
        "缝隙附近应被羽化削弱：near={near}, outside={just_outside}"
    );
    assert!(
        (just_outside - interior).abs() < 1.0,
        "远离缝隙的皮肤应与内部一致：outside={just_outside}, interior={interior}"
    );
    assert!(
        near > luma(&Rgba([210, 160, 140, 255])) + 5.0,
        "缝隙附近仍应部分美白：near={near}"
    );
}
