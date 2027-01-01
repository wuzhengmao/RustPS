use image::{Rgba, RgbaImage};
use rustps::engine::{Face, Makeup, apply_makeup};

fn sample_face() -> Face {
    Face {
        x: 20.0,
        y: 10.0,
        width: 40.0,
        height: 48.0,
        confidence: 0.9,
        landmarks: [[30.0, 30.0], [50.0, 30.0], [40.0, 38.0], [33.0, 50.0], [47.0, 50.0]],
    }
}

fn with_lips(image: &mut RgbaImage, center: (f32, f32), rx: f32, ry: f32) {
    let (cx, cy) = center;
    for y in 0..image.height() {
        for x in 0..image.width() {
            let dx = (x as f32 - cx) / rx;
            let dy = (y as f32 - cy) / ry;
            if dx * dx + dy * dy <= 1.0 {
                image.put_pixel(x, y, Rgba([200, 120, 125, 255]));
            }
        }
    }
}

#[test]
fn lipstick_fit_centers_on_detected_lips() {
    // 真实嘴唇在嘴角关键点下方 (40,54)，拟合椭圆应跟随实际唇色而不是沿用关键点 (40,50)。
    let mut image = RgbaImage::from_pixel(96, 96, Rgba([210, 160, 140, 255]));
    with_lips(&mut image, (40.0, 54.0), 7.0, 3.0);
    let before_lip_center = *image.get_pixel(40, 54);
    let before_lower_lip = *image.get_pixel(40, 56);
    let before_upper_skin = *image.get_pixel(40, 48);

    let makeup = Makeup {
        lipstick: 1.0,
        ..Makeup::default()
    };
    let out = apply_makeup(&image, &makeup, &[sample_face()]);

    assert!(
        out.get_pixel(40, 54)[1] + 15 < before_lip_center[1],
        "新唇中心应被明显染红：{:?} -> {:?}",
        before_lip_center,
        out.get_pixel(40, 54)
    );
    assert!(
        out.get_pixel(40, 56)[1] + 5 < before_lower_lip[1],
        "下唇应被口红覆盖：{:?} -> {:?}",
        before_lower_lip,
        out.get_pixel(40, 56)
    );
    assert_eq!(
        *out.get_pixel(40, 48),
        before_upper_skin,
        "嘴唇上方的皮肤不应再被口红染到"
    );
}

#[test]
fn lipstick_falls_back_to_landmarks_without_lip_contrast() {
    // 纯肤色、没有唇色对比时回退嘴角几何椭圆 [40, 50, 8.68, 5.04]。
    let image = RgbaImage::from_pixel(96, 96, Rgba([210, 160, 140, 255]));
    let makeup = Makeup {
        lipstick: 1.0,
        ..Makeup::default()
    };
    let out = apply_makeup(&image, &makeup, &[sample_face()]);

    let center = out.get_pixel(40, 50);
    assert!(center[0] < 205 && center[1] < 120 && center[2] < 120, "中心应被染红：{center:?}");
    let below = out.get_pixel(40, 53);
    assert!(below[1] < 150, "几何椭圆内应被染红：{below:?}");
    assert_eq!(
        *out.get_pixel(40, 56),
        Rgba([210, 160, 140, 255]),
        "几何椭圆纵向半径之外保持不变"
    );
}

#[test]
fn lipstick_skips_neutral_pixels_even_with_lips() {
    // 中性灰落在拟合椭圆的正中心：椭圆权重为 1，但皮肤权重为 0（Cr−Cb 间隙约束），必须原样保留。
    let mut image = RgbaImage::from_pixel(96, 96, Rgba([128, 128, 128, 255]));
    with_lips(&mut image, (40.0, 54.0), 7.0, 3.0);
    image.put_pixel(40, 54, Rgba([128, 128, 128, 255]));
    let before_lower_lip = *image.get_pixel(40, 56);

    let makeup = Makeup {
        lipstick: 1.0,
        ..Makeup::default()
    };
    let out = apply_makeup(&image, &makeup, &[sample_face()]);

    assert_eq!(
        *out.get_pixel(40, 54),
        Rgba([128, 128, 128, 255]),
        "中性灰像素必须保持不变"
    );
    assert!(
        out.get_pixel(40, 56)[1] < before_lower_lip[1] - 5,
        "唇色像素仍应被口红覆盖：{:?} -> {:?}",
        before_lower_lip,
        out.get_pixel(40, 56)
    );
    assert_eq!(
        *out.get_pixel(40, 48),
        Rgba([128, 128, 128, 255]),
        "椭圆外的中性灰不变"
    );
}
