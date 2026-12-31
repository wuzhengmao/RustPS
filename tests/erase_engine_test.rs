use image::{Rgba, RgbaImage};
use rustps::engine::{EraseRegion, erase_region, validate_erase_region};

#[test]
fn erase_region_preserves_size_and_outside_pixels() {
    let mut input = RgbaImage::new(6, 5);
    for y in 0..5 {
        for x in 0..6 {
            input.put_pixel(
                x,
                y,
                Rgba([(x * 30) as u8, (y * 40) as u8, ((x + y) * 10) as u8, 255]),
            );
        }
    }
    let original = input.clone();
    let region = EraseRegion::new(2, 1, 2, 2);
    let output = erase_region(&input, region);
    assert_eq!(output.dimensions(), (6, 5));
    assert_eq!(input.as_raw(), original.as_raw(), "不修改入参");
    for y in 0..5 {
        for x in 0..6 {
            let inside = (2..4).contains(&x) && (1..3).contains(&y);
            let out_pixel = output.get_pixel(x, y);
            let in_pixel = original.get_pixel(x, y);
            if !inside {
                assert_eq!(out_pixel.0, in_pixel.0, "区域外像素 ({x}, {y}) 应保持不变");
            } else {
                assert_ne!(out_pixel.0, in_pixel.0, "区域内像素 ({x}, {y}) 应被填充");
            }
        }
    }
}

#[test]
fn erase_region_fills_uniform_background() {
    let mut input = RgbaImage::from_pixel(6, 6, Rgba([200, 100, 50, 255]));
    for y in 2..4 {
        for x in 2..4 {
            input.put_pixel(x, y, Rgba([0, 0, 0, 255]));
        }
    }
    let output = erase_region(&input, EraseRegion::new(2, 2, 2, 2));
    for (x, y, pixel) in output.enumerate_pixels() {
        assert_eq!(
            pixel.0,
            [200, 100, 50, 255],
            "像素 ({x}, {y}) 应恢复为背景色"
        );
    }
}

#[test]
fn erase_region_fills_layer_by_layer() {
    let mut input = RgbaImage::new(5, 1);
    input.put_pixel(0, 0, Rgba([100, 100, 100, 255]));
    for x in 1..4 {
        input.put_pixel(x, 0, Rgba([0, 0, 0, 255]));
    }
    input.put_pixel(4, 0, Rgba([200, 200, 200, 255]));
    let output = erase_region(&input, EraseRegion::new(1, 0, 3, 1));
    let expected = [100u8, 100, 150, 200, 200];
    for (x, _y, pixel) in output.enumerate_pixels() {
        assert_eq!(
            pixel.0,
            [expected[x as usize], expected[x as usize], expected[x as usize], 255],
            "像素 {x} 灰度不符"
        );
    }
}

#[test]
fn erase_region_uniform_image_is_unchanged() {
    let input = RgbaImage::from_pixel(4, 4, Rgba([77, 88, 99, 255]));
    let output = erase_region(&input, EraseRegion::new(1, 1, 2, 2));
    assert_eq!(output.as_raw(), input.as_raw());
}

#[test]
fn erase_region_whole_image_returns_clone() {
    let mut input = RgbaImage::new(3, 3);
    for y in 0..3 {
        for x in 0..3 {
            input.put_pixel(
                x,
                y,
                Rgba([(x * 50 + y * 20) as u8, (y * 60) as u8, ((x + y) * 30) as u8, 255]),
            );
        }
    }
    let output = erase_region(&input, EraseRegion::new(0, 0, 3, 3));
    assert_eq!(output.dimensions(), (3, 3));
    assert_eq!(output.as_raw(), input.as_raw());
}

#[test]
fn erase_region_touching_edge_fills_from_remaining_neighbors() {
    let mut input = RgbaImage::from_pixel(4, 2, Rgba([12, 34, 56, 255]));
    for y in 0..2 {
        for x in 0..2 {
            input.put_pixel(x, y, Rgba([0, 0, 0, 255]));
        }
    }
    let output = erase_region(&input, EraseRegion::new(0, 0, 2, 2));
    for (x, y, pixel) in output.enumerate_pixels() {
        assert_eq!(pixel.0, [12, 34, 56, 255], "像素 ({x}, {y}) 应为纯色");
    }
}

#[test]
fn erase_region_averages_alpha_with_neighbors() {
    let mut input = RgbaImage::new(5, 1);
    input.put_pixel(0, 0, Rgba([10, 10, 10, 255]));
    for x in 1..4 {
        input.put_pixel(x, 0, Rgba([0, 0, 0, 0]));
    }
    input.put_pixel(4, 0, Rgba([10, 10, 10, 0]));
    let output = erase_region(&input, EraseRegion::new(1, 0, 3, 1));
    let alphas: Vec<u8> = (0..5).map(|x| output.get_pixel(x, 0)[3]).collect();
    assert_eq!(alphas, vec![255, 255, 128, 0, 0]);
    for x in 0..5 {
        let pixel = output.get_pixel(x, 0);
        assert_eq!(&pixel.0[..3], &[10, 10, 10], "像素 {x} RGB 应保持 10");
    }
}

#[test]
fn validate_erase_region_rejects_zero_size_and_out_of_bounds() {
    for region in [
        EraseRegion::new(0, 0, 0, 4),
        EraseRegion::new(0, 0, 4, 0),
    ] {
        let error = validate_erase_region(region, 4, 4).expect_err("零宽高应报错");
        assert!(error.contains("宽高必须大于 0"), "{error}");
    }
    for region in [
        EraseRegion::new(2, 0, 3, 1),
        EraseRegion::new(0, 2, 1, 3),
    ] {
        let error = validate_erase_region(region, 4, 4).expect_err("越界应报错");
        assert!(error.contains("超出图像范围"), "{error}");
    }
    assert!(validate_erase_region(EraseRegion::new(0, 0, 4, 4), 4, 4).is_ok());
    assert!(validate_erase_region(EraseRegion::new(3, 3, 1, 1), 4, 4).is_ok());
    let error = validate_erase_region(EraseRegion::new(u32::MAX, 0, 5, 1), 4, 4)
        .expect_err("溢出不 panic 应报错");
    assert!(error.contains("超出图像范围"), "{error}");
}
