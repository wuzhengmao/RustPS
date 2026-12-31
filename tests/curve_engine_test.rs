use image::{Rgba, RgbaImage};
use rustps::engine::curve::{
    Curve, DEFAULT_HIGHLIGHTS, DEFAULT_MIDTONES, DEFAULT_SHADOWS, apply_curve, build_curve_lut,
    validate_curve,
};

#[test]
fn curve_default_is_identity_and_preserves_pixels() {
    let curve = Curve::default();
    assert_eq!(curve.shadows, DEFAULT_SHADOWS);
    assert_eq!(curve.midtones, DEFAULT_MIDTONES);
    assert_eq!(curve.highlights, DEFAULT_HIGHLIGHTS);
    assert_eq!(curve, Curve::new(64.0, 128.0, 192.0).unwrap());
    assert!(curve.is_identity());

    let lut = build_curve_lut(&curve);
    for x in 0..=255usize {
        assert_eq!(lut[x], x as u8, "默认曲线应为恒等映射，x={x}");
    }

    let mut image = RgbaImage::new(3, 2);
    image.put_pixel(0, 0, Rgba([0, 10, 255, 255]));
    image.put_pixel(1, 0, Rgba([64, 128, 192, 128]));
    image.put_pixel(2, 0, Rgba([33, 77, 199, 0]));
    image.put_pixel(0, 1, Rgba([255, 0, 17, 200]));
    image.put_pixel(1, 1, Rgba([90, 45, 12, 77]));
    image.put_pixel(2, 1, Rgba([250, 251, 252, 1]));
    let original = image.clone();
    let result = apply_curve(&image, &curve);
    assert_eq!(result.dimensions(), original.dimensions());
    assert_eq!(result.as_raw(), original.as_raw());
}

#[test]
fn curve_validation_rejects_out_of_range() {
    for (s, m, h) in [
        (f32::NAN, 128.0, 192.0),
        (64.0, f32::INFINITY, 192.0),
        (64.0, 128.0, f32::NEG_INFINITY),
    ] {
        let error = validate_curve(s, m, h).expect_err("非有限数应被拒绝");
        assert_eq!(error, "曲线参数必须是有限数值");
    }

    let error = validate_curve(-1.0, 128.0, 192.0).expect_err("暗部越界应被拒绝");
    assert!(error.contains("暗部点"), "{error}");
    let error = validate_curve(256.0, 128.0, 192.0).expect_err("暗部越界应被拒绝");
    assert!(error.contains("暗部点"), "{error}");

    let error = validate_curve(64.0, -0.1, 192.0).expect_err("中间调越界应被拒绝");
    assert!(error.contains("中间调点"), "{error}");

    let error = validate_curve(64.0, 128.0, 300.0).expect_err("高光越界应被拒绝");
    assert!(error.contains("高光点"), "{error}");

    assert!(Curve::new(0.0, 255.0, 0.0).is_ok());
    assert!(Curve::new(64.0, 128.0, 192.0).is_ok());
}

#[test]
fn curve_lut_interpolates_between_anchors() {
    let curve = Curve {
        shadows: 96.0,
        midtones: 128.0,
        highlights: 192.0,
    };
    let lut = build_curve_lut(&curve);
    assert_eq!(lut[0], 0);
    assert_eq!(lut[64], 96);
    assert_eq!(lut[128], 128);
    assert_eq!(lut[192], 192);
    assert_eq!(lut[255], 255);
    assert_eq!(lut[32], 48);
    assert_eq!(lut[96], 112);
}

#[test]
fn curve_shadows_lifts_or_lowers_dark_tones() {
    let mut image = RgbaImage::new(5, 1);
    for (x, value) in [0u8, 32, 64, 96, 128].into_iter().enumerate() {
        image.put_pixel(x as u32, 0, Rgba([value, value, value, 255]));
    }

    let lifted_curve = Curve {
        shadows: 96.0,
        midtones: 128.0,
        highlights: 192.0,
    };
    let lifted_lut = build_curve_lut(&lifted_curve);
    assert_eq!(lifted_lut[64], 96);
    assert_eq!(lifted_lut[32], 48);
    let lifted = apply_curve(&image, &lifted_curve);
    assert_eq!(lifted.get_pixel(2, 0)[0], 96);
    assert_eq!(lifted.get_pixel(1, 0)[0], 48);

    let lowered_curve = Curve {
        shadows: 32.0,
        midtones: 128.0,
        highlights: 192.0,
    };
    let lowered_lut = build_curve_lut(&lowered_curve);
    assert_eq!(lowered_lut[64], 32);
    assert_eq!(lowered_lut[32], 16);
    let lowered = apply_curve(&image, &lowered_curve);
    assert_eq!(lowered.get_pixel(2, 0)[0], 32);
    assert_eq!(lowered.get_pixel(1, 0)[0], 16);
}

#[test]
fn curve_midtones_adjust_midtones() {
    let curve = Curve {
        shadows: 64.0,
        midtones: 180.0,
        highlights: 192.0,
    };
    let lut = build_curve_lut(&curve);
    assert_eq!(lut[128], 180);
    assert_eq!(lut[96], 122);
    assert_eq!(lut[160], 186);
}

#[test]
fn curve_highlights_adjust_bright_end() {
    let curve = Curve {
        shadows: 64.0,
        midtones: 128.0,
        highlights: 240.0,
    };
    let lut = build_curve_lut(&curve);
    assert_eq!(lut[192], 240);
    assert_eq!(lut[224], 248);
    assert_eq!(lut[255], 255);
}

#[test]
fn curve_preserves_size_and_alpha() {
    let mut image = RgbaImage::new(3, 2);
    let alphas = [0u8, 64, 128, 200, 255, 17];
    for (i, alpha) in alphas.into_iter().enumerate() {
        let x = (i as u32) % 3;
        let y = (i as u32) / 3;
        image.put_pixel(
            x,
            y,
            Rgba([(i as u8) * 30, 128, 200 - (i as u8) * 20, alpha]),
        );
    }
    let original_raw = image.as_raw().clone();

    let curve = Curve {
        shadows: 96.0,
        midtones: 160.0,
        highlights: 220.0,
    };
    let result = apply_curve(&image, &curve);
    assert_eq!(result.dimensions(), image.dimensions());
    for (x, y, pixel) in result.enumerate_pixels() {
        assert_eq!(
            pixel[3],
            image.get_pixel(x, y)[3],
            "alpha 应保持不变 ({x}, {y})"
        );
    }
    assert_ne!(result.as_raw(), &original_raw, "RGB 应有变化");
}

#[test]
fn curve_lut_is_clamped_and_monotonic_for_default() {
    let cases = [
        Curve::default(),
        Curve {
            shadows: 0.0,
            midtones: 255.0,
            highlights: 0.0,
        },
        Curve {
            shadows: 255.0,
            midtones: 255.0,
            highlights: 255.0,
        },
        Curve {
            shadows: 200.0,
            midtones: 40.0,
            highlights: 200.0,
        },
    ];
    for curve in cases {
        let lut = build_curve_lut(&curve);
        assert_eq!(lut.len(), 256);
        // u8 天然在 0..=255，这里额外确认每项都可作为索引且结果确定。
        for value in lut {
            let _ = value as usize;
        }
    }

    let default_lut = build_curve_lut(&Curve::default());
    for x in 0..=255usize {
        assert_eq!(default_lut[x], x as u8);
    }

    let non_monotonic = Curve {
        shadows: 200.0,
        midtones: 40.0,
        highlights: 200.0,
    };
    let lut = build_curve_lut(&non_monotonic);
    assert_eq!(lut[64], 200);
    assert_eq!(lut[128], 40);
    assert_eq!(lut[192], 200);
}
