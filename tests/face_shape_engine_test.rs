use std::ops::RangeInclusive;

use image::{Rgba, RgbaImage};
use rustps::engine::{Face, FaceShape, apply_face_shape, validate_face_shape};

const FACE: Face = Face {
    x: 16.0,
    y: 8.0,
    width: 32.0,
    height: 40.0,
    confidence: 0.99,
    landmarks: [
        [24.0, 20.0],
        [40.0, 20.0],
        [32.0, 26.0],
        [26.0, 38.0],
        [38.0, 38.0],
    ],
};

fn black_image(width: u32, height: u32) -> RgbaImage {
    RgbaImage::from_pixel(width, height, Rgba([0, 0, 0, 255]))
}

fn fill_white(
    image: &mut RgbaImage,
    x_range: RangeInclusive<u32>,
    y_range: RangeInclusive<u32>,
) {
    for y in y_range {
        for x in x_range.clone() {
            image.put_pixel(x, y, Rgba([255, 255, 255, 255]));
        }
    }
}

fn centroid_x(
    image: &RgbaImage,
    row_range: RangeInclusive<u32>,
    x_range: RangeInclusive<u32>,
) -> f32 {
    let mut weighted = 0.0_f32;
    let mut total = 0.0_f32;
    for y in row_range {
        for x in x_range.clone() {
            let [r, g, b, _] = image.get_pixel(x, y).0;
            let luma = 0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b);
            weighted += luma * x as f32;
            total += luma;
        }
    }
    weighted / total
}

fn centroid_y(
    image: &RgbaImage,
    row_range: RangeInclusive<u32>,
    x_range: RangeInclusive<u32>,
) -> f32 {
    let mut weighted = 0.0_f32;
    let mut total = 0.0_f32;
    for y in row_range {
        for x in x_range.clone() {
            let [r, g, b, _] = image.get_pixel(x, y).0;
            let luma = 0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b);
            weighted += luma * y as f32;
            total += luma;
        }
    }
    weighted / total
}

#[test]
fn face_shape_default_is_identity() {
    let shape = FaceShape::default();
    assert!(shape.is_identity());
    assert_eq!(
        shape,
        FaceShape {
            slim_face: 0.0,
            big_eyes: 0.0,
            slim_nose: 0.0,
            chin: 0.0,
            cheekbones: 0.0,
            philtrum: 0.0,
            jawline: 0.0,
            brows: 0.0,
            eye_spacing: 0.0,
            inner_corner: 0.0,
            outer_corner: 0.0,
            lower_lid: 0.0,
            aegyo_sal: 0.0,
            eye_bags: 0.0,
            nose_width: 0.0,
            nose_length: 0.0,
            mouth_corner: 0.0,
            lips: 0.0,
            forehead_height: 0.0,
            hairline: 0.0,
            temples: 0.0,
            crown: 0.0,
        }
    );

    let image = black_image(64, 64);
    let output = apply_face_shape(&image, &shape, &[FACE]);
    assert_eq!(output.dimensions(), image.dimensions());
    assert_eq!(output.as_raw(), image.as_raw());
}

#[test]
fn face_shape_validate_rejects_non_finite() {
    let nan = FaceShape {
        slim_face: f32::NAN,
        ..FaceShape::default()
    };
    let error = validate_face_shape(&nan).expect_err("NaN 应被拒绝");
    assert!(error.contains("脸型参数必须是有限数值"), "{error}");

    let infinite = FaceShape {
        big_eyes: f32::INFINITY,
        ..FaceShape::default()
    };
    let error = validate_face_shape(&infinite).expect_err("无穷应被拒绝");
    assert!(error.contains("脸型参数必须是有限数值"), "{error}");
}

#[test]
fn face_shape_validate_rejects_out_of_range() {
    let cases = [
        (
            FaceShape {
                slim_face: 1.5,
                ..FaceShape::default()
            },
            "瘦脸强度",
        ),
        (
            FaceShape {
                big_eyes: -0.1,
                ..FaceShape::default()
            },
            "大眼强度",
        ),
        (
            FaceShape {
                slim_nose: 1.5,
                ..FaceShape::default()
            },
            "瘦鼻强度",
        ),
        (
            FaceShape {
                chin: 1.5,
                ..FaceShape::default()
            },
            "下巴",
        ),
    ];
    for (shape, expected) in cases {
        let error = validate_face_shape(&shape).expect_err("越界应被拒绝");
        assert!(error.contains(expected), "期望包含 {expected}，实际 {error}");
    }
}

#[test]
fn face_shape_no_faces_returns_clone() {
    let image = black_image(64, 64);
    let shape = FaceShape {
        slim_face: 1.0,
        big_eyes: 1.0,
        slim_nose: 1.0,
        chin: 1.0,
        cheekbones: 1.0,
        philtrum: 1.0,
        jawline: -1.0,
        brows: 1.0,
        eye_spacing: 0.0,
        inner_corner: 0.0,
        outer_corner: 0.0,
        lower_lid: 0.0,
        aegyo_sal: 0.0,
        eye_bags: 0.0,
        nose_width: 0.0,
        nose_length: 0.0,
        mouth_corner: 0.0,
        lips: 0.0,
        forehead_height: 0.0,
        hairline: 0.0,
        temples: 0.0,
        crown: 0.0,
    };
    let output = apply_face_shape(&image, &shape, &[]);
    assert_eq!(output.dimensions(), image.dimensions());
    assert_eq!(output.as_raw(), image.as_raw());
}

#[test]
fn face_shape_big_eyes_moves_features_outward() {
    let shape = FaceShape {
        big_eyes: 1.0,
        ..FaceShape::default()
    };

    // 左眼 (24, 20) 右侧 2px 处：中心 (26, 20) 的 3×3 白色方块。
    let mut left = black_image(64, 64);
    fill_white(&mut left, 25..=27, 19..=21);
    let left_before = centroid_x(&left, 0..=63, 0..=63);
    let left_after_image = apply_face_shape(&left, &shape, &[FACE]);
    let left_after = centroid_x(&left_after_image, 0..=63, 0..=63);
    assert!(
        left_after - left_before > 0.02,
        "左眼前方特征应向右外移：{left_before} -> {left_after}"
    );

    // 右眼 (40, 20) 左侧 2px 处：中心 (38, 20) 的 3×3 白色方块。
    let mut right = black_image(64, 64);
    fill_white(&mut right, 37..=39, 19..=21);
    let right_before = centroid_x(&right, 0..=63, 0..=63);
    let right_after_image = apply_face_shape(&right, &shape, &[FACE]);
    let right_after = centroid_x(&right_after_image, 0..=63, 0..=63);
    assert!(
        right_before - right_after > 0.02,
        "右眼前方特征应向左外移：{right_before} -> {right_after}"
    );
}

#[test]
fn face_shape_slim_face_moves_cheek_inward() {
    let shape = FaceShape {
        slim_face: 1.0,
        ..FaceShape::default()
    };

    // 左脸颊控制点 (17.6, 32) 附近：x=16..=18、y=28..=35 的白色竖条。
    let mut left = black_image(64, 64);
    fill_white(&mut left, 16..=18, 28..=35);
    let left_before = centroid_x(&left, 0..=63, 0..=63);
    let left_after_image = apply_face_shape(&left, &shape, &[FACE]);
    let left_after = centroid_x(&left_after_image, 0..=63, 0..=63);
    assert!(
        left_after - left_before > 0.4,
        "左脸颊应向人脸中心内移：{left_before} -> {left_after}"
    );
    assert!(left_after < 32.0, "左脸颊移动后质心应仍小于人脸中心：{left_after}");

    // 右脸颊控制点 (46.4, 32) 附近：x=45..=47、y=28..=35 的白色竖条。
    let mut right = black_image(64, 64);
    fill_white(&mut right, 45..=47, 28..=35);
    let right_before = centroid_x(&right, 0..=63, 0..=63);
    let right_after_image = apply_face_shape(&right, &shape, &[FACE]);
    let right_after = centroid_x(&right_after_image, 0..=63, 0..=63);
    assert!(
        right_before - right_after > 0.4,
        "右脸颊应向人脸中心内移：{right_before} -> {right_after}"
    );
}

#[test]
fn face_shape_slim_nose_squeezes_horizontally() {
    let shape = FaceShape {
        slim_nose: 1.0,
        ..FaceShape::default()
    };

    // 鼻尖 (32, 26) 左侧 x=30..=31、y=25..=27。
    let mut left = black_image(64, 64);
    fill_white(&mut left, 30..=31, 25..=27);
    let left_before = centroid_x(&left, 0..=63, 0..=63);
    let left_after_image = apply_face_shape(&left, &shape, &[FACE]);
    let left_after = centroid_x(&left_after_image, 0..=63, 0..=63);
    assert!(
        left_after - left_before > 0.08,
        "鼻尖左侧应向中心右移：{left_before} -> {left_after}"
    );

    // 鼻尖 (32, 26) 右侧 x=33..=34、y=25..=27。
    let mut right = black_image(64, 64);
    fill_white(&mut right, 33..=34, 25..=27);
    let right_before = centroid_x(&right, 0..=63, 0..=63);
    let right_after_image = apply_face_shape(&right, &shape, &[FACE]);
    let right_after = centroid_x(&right_after_image, 0..=63, 0..=63);
    assert!(
        right_before - right_after > 0.08,
        "鼻尖右侧应向中心左移：{right_before} -> {right_after}"
    );
}

#[test]
fn face_shape_chin_moves_bottom_center_vertically() {
    // 下巴控制点 (32, 46) 处 3×3 白色方块。
    let mut source = black_image(64, 64);
    fill_white(&mut source, 31..=33, 45..=47);
    let before = centroid_y(&source, 0..=63, 0..=63);

    let stretch = FaceShape {
        chin: 1.0,
        ..FaceShape::default()
    };
    let stretched = apply_face_shape(&source, &stretch, &[FACE]);
    let after_stretch = centroid_y(&stretched, 0..=63, 0..=63);
    assert!(
        after_stretch - before > 1.0,
        "下巴正值应向下拉伸：{before} -> {after_stretch}"
    );

    let shorten = FaceShape {
        chin: -1.0,
        ..FaceShape::default()
    };
    let shortened = apply_face_shape(&source, &shorten, &[FACE]);
    let after_shorten = centroid_y(&shortened, 0..=63, 0..=63);
    // v0.2.15 起下巴纵向门更平缓（0.85h–1.50h、幅度 0.04h），负向逆映射在该 3×3 方块处呈压缩，
    // 渲染质心实测上移约 0.82，阈值按新设计放宽到 0.5；正向仍要求 > 1.0。
    assert!(
        before - after_shorten > 0.5,
        "下巴负值应向上缩短：{before} -> {after_shorten}"
    );

    // 全图 alpha=200 的输入：变形后所有像素 alpha 仍为 200 且尺寸不变。
    let translucent = RgbaImage::from_pixel(64, 64, Rgba([0, 0, 0, 200]));
    let output = apply_face_shape(&translucent, &stretch, &[FACE]);
    assert_eq!(output.dimensions(), (64, 64));
    for pixel in output.pixels() {
        assert_eq!(pixel.0[3], 200, "alpha 应保持不变：{:?}", pixel.0);
    }
}
