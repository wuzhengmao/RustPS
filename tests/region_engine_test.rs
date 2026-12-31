use image::{Rgba, RgbaImage};
use rustps::engine::{
    MAX_REGION_LAYERS, RegionLayer, RegionShape, apply_region_layers, region_alpha,
    validate_region_layer,
};

fn solid(width: u32, height: u32, pixel: [u8; 4]) -> RgbaImage {
    RgbaImage::from_pixel(width, height, Rgba(pixel))
}

fn enabled_rect(x: u32, y: u32, width: u32, height: u32) -> RegionLayer {
    RegionLayer {
        enabled: true,
        shape: RegionShape::Rect,
        x,
        y,
        width,
        height,
        ..RegionLayer::default()
    }
}

fn empty_layers() -> [RegionLayer; MAX_REGION_LAYERS] {
    [RegionLayer::default(); MAX_REGION_LAYERS]
}

#[test]
fn region_default_is_identity() {
    let layer = RegionLayer::default();
    assert!(!layer.enabled);
    assert_eq!(layer.shape, RegionShape::Rect);
    assert_eq!((layer.x, layer.y, layer.width, layer.height), (0, 0, 0, 0));
    assert_eq!(layer.feather, 0.0);
    assert_eq!(layer.exposure_ev, 0.0);
    assert_eq!(layer.temperature_k, 6500.0);
    assert_eq!(layer.tint, 0.0);
    assert!(!layer.invert);
    assert!(layer.is_identity());
    assert!(validate_region_layer(layer, 10, 10).is_ok());

    assert_eq!(RegionShape::ALL, [RegionShape::Rect, RegionShape::Ellipse]);
    assert_eq!(RegionShape::Rect.id(), "rect");
    assert_eq!(RegionShape::Ellipse.id(), "ellipse");
    assert_eq!(RegionShape::Rect.display_name(), "矩形");
    assert_eq!(RegionShape::Ellipse.display_name(), "椭圆");
    assert_eq!(RegionShape::from_id("rect"), Some(RegionShape::Rect));
    assert_eq!(RegionShape::from_id("ellipse"), Some(RegionShape::Ellipse));
    assert_eq!(RegionShape::from_id("triangle"), None);
}

#[test]
fn validate_region_rejects_non_finite_and_ranges() {
    let base = enabled_rect(0, 0, 2, 2);

    let non_finite = RegionLayer {
        exposure_ev: f32::NAN,
        ..base
    };
    let error = validate_region_layer(non_finite, 10, 10).expect_err("NaN 应被拒绝");
    assert!(error.contains("有限数值"), "{error}");

    let feather_high = RegionLayer {
        feather: 51.0,
        ..base
    };
    let error = validate_region_layer(feather_high, 10, 10).expect_err("羽化 51 应被拒绝");
    assert!(error.contains("区域羽化"), "{error}");

    let feather_low = RegionLayer {
        feather: -1.0,
        ..base
    };
    let error = validate_region_layer(feather_low, 10, 10).expect_err("羽化 -1 应被拒绝");
    assert!(error.contains("区域羽化"), "{error}");

    let exposure = RegionLayer {
        exposure_ev: 6.0,
        ..base
    };
    let error = validate_region_layer(exposure, 10, 10).expect_err("曝光 6 应被拒绝");
    assert!(error.contains("区域曝光"), "{error}");

    let temperature = RegionLayer {
        temperature_k: 1000.0,
        ..base
    };
    let error = validate_region_layer(temperature, 10, 10).expect_err("色温 1000 应被拒绝");
    assert!(error.contains("区域色温"), "{error}");

    let tint = RegionLayer { tint: 2.0, ..base };
    let error = validate_region_layer(tint, 10, 10).expect_err("色调 2 应被拒绝");
    assert!(error.contains("区域色调"), "{error}");
}

#[test]
fn validate_region_rejects_zero_size_and_out_of_bounds() {
    let zero_width = enabled_rect(0, 0, 0, 2);
    let error = validate_region_layer(zero_width, 8, 8).expect_err("宽 0 应被拒绝");
    assert!(error.contains("区域宽高必须大于 0"), "{error}");

    let zero_height = enabled_rect(0, 0, 2, 0);
    let error = validate_region_layer(zero_height, 8, 8).expect_err("高 0 应被拒绝");
    assert!(error.contains("区域宽高必须大于 0"), "{error}");

    let out_x = enabled_rect(6, 0, 3, 2);
    let error = validate_region_layer(out_x, 8, 8).expect_err("x 越界应被拒绝");
    assert!(error.contains("区域超出图像范围"), "{error}");

    let out_y = enabled_rect(0, 7, 2, 2);
    let error = validate_region_layer(out_y, 8, 8).expect_err("y 越界应被拒绝");
    assert!(error.contains("区域超出图像范围"), "{error}");

    assert!(validate_region_layer(enabled_rect(2, 2, 4, 4), 8, 8).is_ok());
    assert!(validate_region_layer(enabled_rect(4, 4, 4, 4), 8, 8).is_ok());
}

#[test]
fn region_alpha_rect_and_feather() {
    let layer = enabled_rect(2, 2, 4, 4);
    let alpha = region_alpha(&layer, 8, 8);
    let at = |alpha: &[f32], x: usize, y: usize| alpha[y * 8 + x];
    assert_eq!(at(&alpha, 2, 2), 1.0);
    assert_eq!(at(&alpha, 5, 5), 1.0);
    assert_eq!(at(&alpha, 1, 1), 0.0);
    assert_eq!(alpha.iter().filter(|&&value| value > 0.0).count(), 16);

    let feathered = RegionLayer {
        feather: 2.0,
        ..layer
    };
    let alpha = region_alpha(&feathered, 8, 8);
    assert_eq!(at(&alpha, 3, 3), 1.0);
    assert!((at(&alpha, 2, 2) - 0.75).abs() < 1e-5);
    assert!((at(&alpha, 1, 1) - 0.25).abs() < 1e-5);
    assert_eq!(at(&alpha, 0, 0), 0.0);
}

#[test]
fn region_alpha_ellipse_and_invert() {
    let ellipse = RegionLayer {
        shape: RegionShape::Ellipse,
        ..enabled_rect(4, 4, 8, 8)
    };
    let alpha = region_alpha(&ellipse, 16, 16);
    let at = |alpha: &[f32], x: usize, y: usize| alpha[y * 16 + x];
    assert_eq!(at(&alpha, 8, 8), 1.0);
    assert_eq!(at(&alpha, 4, 4), 0.0);
    assert_eq!(at(&alpha, 8, 4), 1.0);

    let inverted = RegionLayer {
        invert: true,
        ..ellipse
    };
    let alpha = region_alpha(&inverted, 16, 16);
    assert_eq!(at(&alpha, 8, 8), 0.0);
    assert_eq!(at(&alpha, 4, 4), 1.0);
    assert_eq!(at(&alpha, 0, 0), 1.0);

    let rect = enabled_rect(2, 2, 4, 4);
    let inverted_rect = RegionLayer {
        invert: true,
        ..rect
    };
    let alpha = region_alpha(&inverted_rect, 8, 8);
    assert_eq!(alpha[2 * 8 + 2], 0.0);
    assert_eq!(alpha[0], 1.0);
}

#[test]
fn apply_region_layers_local_exposure() {
    let image = solid(6, 6, [128, 128, 128, 255]);
    let mut layers = empty_layers();
    layers[0] = RegionLayer {
        exposure_ev: 1.0,
        ..enabled_rect(0, 0, 3, 3)
    };
    let output = apply_region_layers(&image, &layers);
    assert_eq!(*output.get_pixel(5, 5), Rgba([128, 128, 128, 255]));
    assert_eq!(*output.get_pixel(3, 3), Rgba([128, 128, 128, 255]));
    let inside = *output.get_pixel(1, 1);
    assert!(inside[0] > 128 && inside[1] > 128 && inside[2] > 128);
    assert_eq!(inside[3], 255);
    assert_eq!(inside, *output.get_pixel(2, 2));
}

#[test]
fn apply_region_layers_local_white_balance() {
    let image = solid(6, 6, [128, 128, 128, 255]);
    let mut layers = empty_layers();
    layers[0] = RegionLayer {
        temperature_k: 4000.0,
        ..enabled_rect(0, 0, 3, 6)
    };
    let output = apply_region_layers(&image, &layers);
    assert_eq!(*output.get_pixel(5, 5), Rgba([128, 128, 128, 255]));
    let inside = *output.get_pixel(1, 1);
    assert_ne!(inside, Rgba([128, 128, 128, 255]));
    assert_eq!(inside[3], 255);
    assert_eq!(inside, *output.get_pixel(1, 4));
}

#[test]
fn apply_region_layers_partial_blend_and_skip() {
    let image = solid(8, 8, [128, 128, 128, 255]);
    let mut layers = empty_layers();
    layers[0] = RegionLayer {
        enabled: false,
        exposure_ev: 5.0,
        ..enabled_rect(0, 0, 8, 8)
    };
    layers[1] = RegionLayer {
        exposure_ev: 1.0,
        ..enabled_rect(0, 0, 0, 8)
    };
    let skipped = apply_region_layers(&image, &layers);
    assert_eq!(skipped.as_raw(), image.as_raw());

    layers[2] = RegionLayer {
        feather: 2.0,
        exposure_ev: 1.0,
        ..enabled_rect(2, 2, 4, 4)
    };
    let output = apply_region_layers(&image, &layers);
    let full = output.get_pixel(3, 3)[0];
    assert!(full > 128);
    let partial = output.get_pixel(2, 2)[0];
    let expected = (128.0_f32 + (f32::from(full) - 128.0) * 0.75).round() as u8;
    assert_eq!(partial, expected);
    assert_eq!(*output.get_pixel(0, 0), Rgba([128, 128, 128, 255]));
    for pixel in output.pixels() {
        assert_eq!(pixel[3], 255);
    }
}
