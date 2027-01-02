use image::{Rgba, RgbaImage};
use rustps::engine::{
    BodyBounds, BodyShape, apply_body_shape, body_mask_bounds, body_warp_displacement,
    validate_body_shape,
};

/// 样例人物包围框：宽 40、高 80，中心 x = 40。
const BOUNDS: BodyBounds = BodyBounds {
    left: 20.0,
    right: 60.0,
    top: 10.0,
    bottom: 90.0,
};

/// 既有四项全开；颈肩四项保持 0，本文件只覆盖传统躯干/腿部四项。
fn all_on() -> BodyShape {
    BodyShape {
        slim_body: 1.0,
        slim_waist: 1.0,
        slim_legs: 1.0,
        long_legs: 1.0,
        neck: 0.0,
        shoulders: 0.0,
        trapezius: 0.0,
        arms: 0.0,
    }
}

fn disp(shape: &BodyShape, x: f32, y: f32) -> [f32; 2] {
    body_warp_displacement(x, y, shape, &BOUNDS, None)
}

fn assert_zero(shape: &BodyShape, x: f32, y: f32, label: &str) {
    let [dx, dy] = disp(shape, x, y);
    assert!(
        dx.abs() < 1e-6 && dy.abs() < 1e-6,
        "{label} 处不应有位移：({x}, {y}) -> ({dx}, {dy})"
    );
}

fn sample_image() -> RgbaImage {
    let mut image = RgbaImage::from_pixel(64, 64, Rgba([128, 128, 128, 255]));
    for y in 4..=59 {
        for x in 20..=43 {
            image.put_pixel(x, y, Rgba([210, 160, 140, 255]));
        }
    }
    image
}

fn sample_mask() -> Vec<f32> {
    let mut mask = vec![0.0_f32; 64 * 64];
    for y in 4..=59 {
        for x in 20..=43 {
            mask[y * 64 + x] = 1.0;
        }
    }
    mask
}

#[test]
fn body_default_is_identity() {
    let shape = BodyShape::default();
    assert!(shape.is_identity());
    assert_eq!(
        shape,
        BodyShape {
            slim_body: 0.0,
            slim_waist: 0.0,
            slim_legs: 0.0,
            long_legs: 0.0,
            neck: 0.0,
            shoulders: 0.0,
            trapezius: 0.0,
            arms: 0.0,
        }
    );
    assert!(validate_body_shape(&shape).is_ok());

    let image = sample_image();
    let mask = sample_mask();
    let output = apply_body_shape(&image, &shape, &mask, None);
    assert_eq!(output.dimensions(), image.dimensions());
    assert_eq!(output.as_raw(), image.as_raw());
}

#[test]
fn body_validate_rejects_non_finite() {
    for shape in [
        BodyShape {
            slim_body: f32::NAN,
            ..BodyShape::default()
        },
        BodyShape {
            slim_waist: f32::INFINITY,
            ..BodyShape::default()
        },
        BodyShape {
            slim_legs: f32::NEG_INFINITY,
            ..BodyShape::default()
        },
        BodyShape {
            long_legs: f32::NAN,
            ..BodyShape::default()
        },
    ] {
        assert_eq!(
            validate_body_shape(&shape),
            Err("美体参数必须是有限数值".to_string())
        );
    }
}

#[test]
fn body_validate_rejects_out_of_range() {
    let cases = [
        (
            BodyShape {
                slim_body: 1.1,
                ..BodyShape::default()
            },
            "瘦身强度",
        ),
        (
            BodyShape {
                slim_waist: -0.1,
                ..BodyShape::default()
            },
            "瘦腰强度",
        ),
        (
            BodyShape {
                slim_legs: 1.5,
                ..BodyShape::default()
            },
            "瘦腿强度",
        ),
        (
            BodyShape {
                long_legs: -1.0,
                ..BodyShape::default()
            },
            "长腿强度",
        ),
    ];
    for (shape, name) in cases {
        let error = validate_body_shape(&shape).expect_err("越界美体参数应被拒绝");
        assert!(error.contains(name), "unexpected error: {error}");
        assert!(error.contains("超出允许范围"), "unexpected error: {error}");
    }
}

#[test]
fn body_mask_bounds_finds_person_extent() {
    let (width, height) = (20_u32, 16_u32);
    let mut mask = vec![0.0_f32; (width * height) as usize];
    for y in 3..=12 {
        for x in 4..=11 {
            mask[(y * width + x) as usize] = 0.8;
        }
    }
    let bounds = body_mask_bounds(&mask, width, height).expect("应找到人物包围框");
    assert_eq!(bounds.left, 4.0);
    assert_eq!(bounds.right, 11.0);
    assert_eq!(bounds.top, 3.0);
    assert_eq!(bounds.bottom, 12.0);

    // 阈值 0.5 恰好计入。
    mask[(2 * width + 2) as usize] = 0.5;
    let widened = body_mask_bounds(&mask, width, height).expect("阈值像素应计入");
    assert_eq!(widened.left, 2.0);
    assert_eq!(widened.top, 2.0);
}

#[test]
fn body_mask_bounds_returns_none_for_blank_mask() {
    assert_eq!(body_mask_bounds(&[], 4, 4), None);
    assert_eq!(body_mask_bounds(&vec![0.0_f32; 16], 4, 4), None);
    // 低于阈值（0.49）不算人物。
    assert_eq!(body_mask_bounds(&vec![0.49_f32; 16], 4, 4), None);
    // 掩码长度与尺寸不符。
    assert_eq!(body_mask_bounds(&vec![1.0_f32; 3], 4, 4), None);
    // 零尺寸。
    assert_eq!(body_mask_bounds(&[], 0, 0), None);
}

#[test]
fn body_warp_displacement_is_zero_outside_support() {
    let shape = all_on();
    for (x, y, label) in [
        (0.0, 0.0, "左上角"),
        (79.0, 40.0, "人物右侧远处"),
        (40.0, 4.0, "头顶上方"),
        (40.0, 99.0, "下摆以下"),
        (2.0, 40.0, "躯干高度左侧远处"),
    ] {
        assert_zero(&shape, x, y, label);
    }
}

#[test]
fn body_warp_slim_body_narrows_torso() {
    let shape = BodyShape {
        slim_body: 1.0,
        ..BodyShape::default()
    };
    let [left_dx, left_dy] = disp(&shape, 25.0, 38.0);
    assert!(
        left_dx > 0.5 && left_dy.abs() < 1e-6,
        "躯干左侧应向中心内收：({left_dx}, {left_dy})"
    );
    let [right_dx, right_dy] = disp(&shape, 55.0, 38.0);
    assert!(
        right_dx < -0.5 && right_dy.abs() < 1e-6,
        "躯干右侧应向中心内收：({right_dx}, {right_dy})"
    );
    // 头部与腿部不受瘦身影响。
    assert_zero(&shape, 25.0, 12.0, "头部");
    assert_zero(&shape, 25.0, 74.0, "腿部");
}

#[test]
fn body_warp_slim_waist_is_local_to_waist() {
    let shape = BodyShape {
        slim_waist: 1.0,
        ..BodyShape::default()
    };
    let [left_dx, left_dy] = disp(&shape, 25.0, 42.8);
    assert!(
        left_dx > 0.5 && left_dy.abs() < 1e-6,
        "腰部左侧应向中心内收：({left_dx}, {left_dy})"
    );
    let [right_dx, _] = disp(&shape, 55.0, 42.8);
    assert!(right_dx < -0.5, "腰部右侧应向中心内收：{right_dx}");
    // 肩部与头部不在瘦腰支撑内。
    assert_zero(&shape, 25.0, 26.0, "肩部");
    assert_zero(&shape, 25.0, 12.0, "头部");
}

#[test]
fn body_warp_slim_legs_narrows_legs() {
    let shape = BodyShape {
        slim_legs: 1.0,
        ..BodyShape::default()
    };
    let [left_dx, left_dy] = disp(&shape, 25.0, 66.0);
    assert!(
        left_dx > 0.3 && left_dy.abs() < 1e-6,
        "腿部左侧应向中心内收：({left_dx}, {left_dy})"
    );
    let [right_dx, _] = disp(&shape, 55.0, 66.0);
    assert!(right_dx < -0.3, "腿部右侧应向中心内收：{right_dx}");
    // 躯干与头部不受瘦腿影响。
    assert_zero(&shape, 25.0, 38.0, "躯干");
    assert_zero(&shape, 25.0, 12.0, "头部");
}

#[test]
fn body_warp_long_legs_stretches_lower_body() {
    let shape = BodyShape {
        long_legs: 1.0,
        ..BodyShape::default()
    };
    let [dx, dy] = disp(&shape, 40.0, 80.0);
    assert!(
        dx.abs() < 1e-6 && dy < -0.5,
        "下段应沿纵向拉伸（位移为负）：({dx}, {dy})"
    );
    // 下摆锚定、髋部不动、髋以上不动。
    assert_zero(&shape, 40.0, 90.0, "下摆");
    assert_zero(&shape, 40.0, 54.0, "髋部");
    assert_zero(&shape, 40.0, 40.0, "躯干上部");
    // 映射后的源坐标间距被放大（拉伸）：输出 70..80 对应源 74..82。
    let src70 = 70.0 - disp(&shape, 40.0, 70.0)[1];
    let src80 = 80.0 - disp(&shape, 40.0, 80.0)[1];
    assert!(
        src80 - src70 < 9.0,
        "长腿应压缩源坐标区间（拉伸画面）：{src70} -> {src80}"
    );
}

#[test]
fn body_warp_leaves_head_untouched() {
    let shape = all_on();
    // 头部带：top + 0.10 * h = 18，含边界恒为 0。
    for y in [10.0_f32, 12.0, 14.0, 16.0, 18.0] {
        for x in [10.0_f32, 20.0, 32.0, 45.0, 55.0, 65.0, 70.0] {
            assert_zero(&shape, x, y, "头部带");
        }
    }
}

#[test]
fn body_warp_displacement_is_bounded() {
    let shape = all_on();
    let bound = 0.10 * (BOUNDS.right - BOUNDS.left).max(BOUNDS.bottom - BOUNDS.top);
    let mut max_seen = 0.0_f32;
    let mut y = 0.0_f32;
    while y <= 110.0 {
        let mut x = -10.0_f32;
        while x <= 90.0 {
            let [dx, dy] = disp(&shape, x, y);
            let magnitude = (dx * dx + dy * dy).sqrt();
            assert!(
                magnitude <= bound + 1e-4,
                "位移超过上限 {bound}：({x}, {y}) -> ({dx}, {dy})"
            );
            if magnitude > max_seen {
                max_seen = magnitude;
            }
            x += 1.0;
        }
        y += 1.0;
    }
    assert!(max_seen > 2.0, "极端参数应产生可见位移：{max_seen}");
}

#[test]
fn body_warp_mapping_is_monotone() {
    let shape = all_on();
    // 行扫描：固定 y，x − D.x 必须严格递增。
    for y in [
        12.0_f32, 20.0, 26.0, 34.0, 38.0, 42.8, 46.0, 50.0, 54.0, 58.0, 66.0, 74.0, 86.0,
    ] {
        let mut previous: Option<f32> = None;
        let mut x = -20.0_f32;
        while x <= 100.0 {
            let source = x - disp(&shape, x, y)[0];
            if let Some(prev) = previous {
                assert!(
                    source - prev > 0.05,
                    "行 y={y} 在 x={x} 处折叠：{prev} -> {source}"
                );
            }
            previous = Some(source);
            x += 0.5;
        }
    }
    // 列扫描：固定 x，y − D.y 必须严格递增。
    for x in [22.0_f32, 26.0, 32.0, 40.0, 48.0, 54.0, 58.0] {
        let mut previous: Option<f32> = None;
        let mut y = -10.0_f32;
        while y <= 120.0 {
            let source = y - disp(&shape, x, y)[1];
            if let Some(prev) = previous {
                assert!(
                    source - prev > 0.05,
                    "列 x={x} 在 y={y} 处折叠：{prev} -> {source}"
                );
            }
            previous = Some(source);
            y += 0.5;
        }
    }
}

#[test]
fn apply_body_shape_preserves_size_alpha_and_background() {
    let image = sample_image();
    let mask = sample_mask();
    let shape = BodyShape {
        slim_body: 1.0,
        slim_waist: 1.0,
        ..BodyShape::default()
    };

    let output = apply_body_shape(&image, &shape, &mask, None);
    assert_eq!(output.dimensions(), image.dimensions());

    // 远离人物的背景逐字节不变。
    assert_eq!(output.get_pixel(2, 2).0, [128, 128, 128, 255]);
    // 躯干中轴位移为零，像素不变。
    assert_eq!(output.get_pixel(32, 30).0, [210, 160, 140, 255]);
    // 躯干左缘向中心收缩：原位置采到背景混合，颜色变暗。
    let edge = output.get_pixel(20, 30).0;
    assert!(
        edge[0] < 210 && edge[0] > 128,
        "人物左缘应发生向内的边缘收缩：{edge:?}"
    );
    // 训练/腿部区域（瘦身与瘦腰支撑之外）不因水平收缩而改变。
    assert_eq!(output.get_pixel(22, 50).0, [210, 160, 140, 255]);
    // alpha 全部保持不变。
    for pixel in output.pixels() {
        assert_eq!(pixel.0[3], 255, "alpha 应保持不变：{:?}", pixel.0);
    }

    // 恒等形状、空掩码、长度不符掩码都原样返回。
    let identity = apply_body_shape(&image, &BodyShape::default(), &mask, None);
    assert_eq!(identity.as_raw(), image.as_raw());
    let empty = apply_body_shape(&image, &shape, &[], None);
    assert_eq!(empty.as_raw(), image.as_raw());
    let short = apply_body_shape(&image, &shape, &[1.0_f32; 4], None);
    assert_eq!(short.as_raw(), image.as_raw());
    let blank = apply_body_shape(&image, &shape, &vec![0.0_f32; 64 * 64], None);
    assert_eq!(blank.as_raw(), image.as_raw());
}
