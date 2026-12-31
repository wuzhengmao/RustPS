use image::{Rgba, RgbaImage};
use rustps::engine::cutout::{
    Cutout, DEFAULT_TOLERANCE, MAX_FEATHER, MAX_TOLERANCE, apply_cutout, background_mask,
    border_reference_color, feather_alpha, validate_cutout,
};

fn solid_image(width: u32, height: u32, color: [u8; 4]) -> RgbaImage {
    RgbaImage::from_pixel(width, height, Rgba(color))
}

#[test]
fn cutout_default_is_identity() {
    let default = Cutout::default();
    assert!(!default.enabled);
    assert_eq!(default.tolerance, DEFAULT_TOLERANCE);
    assert_eq!(default.tolerance, 30.0);
    assert_eq!(default.feather, 0.0);
    assert!(default.is_identity());
    assert!(validate_cutout(default.tolerance, default.feather).is_ok());
    assert_eq!(MAX_TOLERANCE, 100.0);
    assert_eq!(MAX_FEATHER, 10.0);
    assert!(!Cutout::new(true, 0.0, 0.0).unwrap().is_identity());
}

#[test]
fn cutout_validate_rejects_non_finite() {
    assert_eq!(
        validate_cutout(f32::NAN, 0.0).unwrap_err(),
        "抠图参数必须是有限数值"
    );
    assert_eq!(
        validate_cutout(30.0, f32::INFINITY).unwrap_err(),
        "抠图参数必须是有限数值"
    );
    assert_eq!(
        validate_cutout(f32::NEG_INFINITY, 0.0).unwrap_err(),
        "抠图参数必须是有限数值"
    );
    assert_eq!(
        validate_cutout(30.0, f32::NAN).unwrap_err(),
        "抠图参数必须是有限数值"
    );
}

#[test]
fn cutout_validate_rejects_out_of_range() {
    assert_eq!(
        validate_cutout(-1.0, 0.0).unwrap_err(),
        "抠图容差 -1 超出允许范围 [0, 100]"
    );
    assert_eq!(
        validate_cutout(101.0, 0.0).unwrap_err(),
        "抠图容差 101 超出允许范围 [0, 100]"
    );
    assert_eq!(
        validate_cutout(30.0, -0.5).unwrap_err(),
        "抠图羽化 -0.5 超出允许范围 [0, 10]"
    );
    assert_eq!(
        validate_cutout(30.0, 11.0).unwrap_err(),
        "抠图羽化 11 超出允许范围 [0, 10]"
    );
    assert!(validate_cutout(0.0, 0.0).is_ok());
    assert!(validate_cutout(100.0, 10.0).is_ok());
    assert!(Cutout::new(true, 101.0, 0.0).is_err());
    assert!(Cutout::new(true, 30.0, 11.0).is_err());
}

#[test]
fn cutout_disabled_returns_identical_image() {
    let mut image = solid_image(5, 5, [20, 40, 60, 255]);
    for y in 1..4 {
        for x in 1..4 {
            image.put_pixel(x, y, Rgba([200, 100, 50, 255]));
        }
    }
    image.put_pixel(2, 2, Rgba([10, 20, 30, 128]));
    let cutout = Cutout {
        enabled: false,
        tolerance: 50.0,
        feather: 3.0,
    };
    let output = apply_cutout(&image, &cutout);
    assert_eq!(output.dimensions(), image.dimensions());
    assert_eq!(output.as_raw(), image.as_raw());
}

#[test]
fn cutout_removes_uniform_border_background() {
    let bg = [30, 80, 120, 255];
    let fg = [220, 180, 60, 255];
    let mut image = solid_image(5, 5, bg);
    for y in 1..4 {
        for x in 1..4 {
            image.put_pixel(x, y, Rgba(fg));
        }
    }
    assert_eq!(border_reference_color(&image), [30.0, 80.0, 120.0]);
    let mask = background_mask(&image, DEFAULT_TOLERANCE);
    assert_eq!(mask.len(), 25);
    assert_eq!(mask.iter().filter(|&&is_bg| is_bg).count(), 16);

    let cutout = Cutout::new(true, DEFAULT_TOLERANCE, 0.0).unwrap();
    let output = apply_cutout(&image, &cutout);
    assert_eq!(output.dimensions(), (5, 5));
    for (x, y, pixel) in output.enumerate_pixels() {
        let source = image.get_pixel(x, y);
        assert_eq!(
            &pixel.0[..3],
            &source.0[..3],
            "RGB must not change at ({x}, {y})"
        );
        let is_fg = (1..4).contains(&x) && (1..4).contains(&y);
        assert_eq!(pixel[3], if is_fg { 255 } else { 0 }, "alpha at ({x}, {y})");
    }
}

#[test]
fn cutout_keeps_enclosed_hole_opaque() {
    let bg = [40, 40, 40, 255];
    let fg = [200, 200, 200, 255];
    let mut image = solid_image(5, 5, bg);
    // 3x3 前景环，中心 (2,2) 保留与边框相同的背景色，被前景完全包围。
    for y in 1..4 {
        for x in 1..4 {
            if !(x == 2 && y == 2) {
                image.put_pixel(x, y, Rgba(fg));
            }
        }
    }
    let mask = background_mask(&image, DEFAULT_TOLERANCE);
    let hole_index = (2 * 5 + 2) as usize;
    assert!(!mask[hole_index], "被包围的同色孔洞不应算作背景");
    assert_eq!(mask.iter().filter(|&&is_bg| is_bg).count(), 16);

    let cutout = Cutout::new(true, DEFAULT_TOLERANCE, 0.0).unwrap();
    let output = apply_cutout(&image, &cutout);
    assert_eq!(output.get_pixel(2, 2)[3], 255);
    assert_eq!(&output.get_pixel(2, 2).0[..3], &[40, 40, 40]);
    assert_eq!(output.get_pixel(0, 0)[3], 0);
}

#[test]
fn cutout_tolerance_controls_similarity() {
    let bg = [100, 100, 100, 255];
    let near = [120, 120, 120, 255];
    let far = [200, 200, 200, 255];
    let mut image = solid_image(6, 6, bg);
    // 近似色块位于内部但与背景连通；远离色块单独位于内部。
    for &(x, y) in &[(1, 1), (2, 1), (1, 2)] {
        image.put_pixel(x, y, Rgba(near));
    }
    image.put_pixel(4, 4, Rgba(far));
    assert_eq!(border_reference_color(&image), [100.0, 100.0, 100.0]);

    let exact = Cutout::new(true, 0.0, 0.0).unwrap();
    let exact_output = apply_cutout(&image, &exact);
    assert_eq!(exact_output.get_pixel(1, 1)[3], 255, "容差 0 时近似色应保留");
    assert_eq!(exact_output.get_pixel(4, 4)[3], 255);

    let loose = Cutout::new(true, 20.0, 0.0).unwrap();
    let loose_output = apply_cutout(&image, &loose);
    assert_eq!(loose_output.get_pixel(1, 1)[3], 0, "容差足够大时近似色应被移除");
    assert_eq!(loose_output.get_pixel(2, 1)[3], 0);
    assert_eq!(loose_output.get_pixel(4, 4)[3], 255, "远离色块仍应保留");
}

#[test]
fn cutout_feather_smooths_alpha_edges() {
    let bg = [10, 10, 10, 255];
    let fg = [240, 240, 240, 255];
    let mut image = solid_image(7, 7, bg);
    for y in 2..=4 {
        for x in 2..=4 {
            image.put_pixel(x, y, Rgba(fg));
        }
    }

    let no_feather = Cutout::new(true, DEFAULT_TOLERANCE, 0.0).unwrap();
    let hard = apply_cutout(&image, &no_feather);
    for (source, target) in image.pixels().zip(hard.pixels()) {
        assert!(
            target[3] == 0 || target[3] == source[3],
            "feather 0 时 alpha 只能为 0 或原值"
        );
    }

    let feathered = Cutout::new(true, DEFAULT_TOLERANCE, 1.0).unwrap();
    let soft = apply_cutout(&image, &feathered);
    assert_eq!(soft.dimensions(), image.dimensions());
    let mut has_edge = false;
    for (x, y, pixel) in soft.enumerate_pixels() {
        assert_eq!(&pixel.0[..3], &image.get_pixel(x, y).0[..3]);
        if pixel[3] > 0 && pixel[3] < 255 {
            has_edge = true;
        }
    }
    assert!(has_edge, "羽化后边界应出现 0 < alpha < 255 的像素");
    assert_eq!(soft.get_pixel(3, 3)[3], 255, "非边界前景应保持不透明");
    assert_eq!(soft.get_pixel(0, 0)[3], 0, "远处背景应保持透明");
    assert_eq!(soft.get_pixel(6, 6)[3], 0);

    let mask = background_mask(&image, DEFAULT_TOLERANCE);
    let binary: Vec<u8> = mask.iter().map(|&is_bg| if is_bg { 0 } else { 255 }).collect();
    let blurred = feather_alpha(&binary, 7, 7, 1);
    assert_eq!(soft.get_pixel(2, 2)[3], blurred[2 * 7 + 2]);
    let edge_alpha = soft.get_pixel(2, 2)[3];
    assert!(
        edge_alpha > 0 && edge_alpha < 255,
        "边界像素 alpha 应为中间值：{edge_alpha}"
    );
    assert_eq!(feather_alpha(&binary, 7, 7, 0), binary);
}
