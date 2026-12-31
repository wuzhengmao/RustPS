use image::{Rgba, RgbaImage};
use rustps::engine::filter::{ALL, FilterPreset, apply_filter};

fn rgba_image(width: u32, height: u32, pixels: &[[u8; 4]]) -> RgbaImage {
    assert_eq!(pixels.len(), (width * height) as usize);
    let mut image = RgbaImage::new(width, height);
    for (index, pixel) in pixels.iter().enumerate() {
        let x = index as u32 % width;
        let y = index as u32 / width;
        image.put_pixel(x, y, Rgba(*pixel));
    }
    image
}

fn solid_image(pixel: [u8; 4]) -> RgbaImage {
    RgbaImage::from_pixel(2, 2, Rgba(pixel))
}

#[test]
fn filter_preset_ids_and_names_roundtrip() {
    assert_eq!(ALL.len(), 6);
    let expected_ids = ["none", "black_white", "sepia", "warm", "cool", "vivid"];
    let expected_names = ["原图", "黑白", "怀旧", "暖调", "冷调", "鲜艳"];
    for (preset, (id, name)) in ALL.iter().zip(expected_ids.iter().zip(expected_names.iter())) {
        assert_eq!(preset.id(), *id);
        assert_eq!(preset.display_name(), *name);
        assert_eq!(FilterPreset::from_id(preset.id()), Some(*preset));
    }
    assert_eq!(FilterPreset::from_id("unknown"), None);
    assert_eq!(FilterPreset::from_id("BLACK_WHITE"), None);
    assert_eq!(FilterPreset::default(), FilterPreset::None);
}

#[test]
fn filter_black_white_sets_equal_channels() {
    let image = rgba_image(
        2,
        2,
        &[
            [200, 100, 50, 255],
            [200, 100, 50, 128],
            [200, 100, 50, 0],
            [200, 100, 50, 64],
        ],
    );
    let output = apply_filter(&image, FilterPreset::BlackWhite);
    let expected = (0.299_f64 * 200.0 + 0.587 * 100.0 + 0.114 * 50.0).round() as i32;
    for pixel in output.pixels() {
        assert_eq!(pixel[0], pixel[1]);
        assert_eq!(pixel[1], pixel[2]);
        assert!(
            (i32::from(pixel[0]) - expected).abs() <= 1,
            "got {} expected {expected}",
            pixel[0]
        );
    }
}

#[test]
fn filter_sepia_tints_warm() {
    let image = solid_image([128, 128, 128, 255]);
    let output = apply_filter(&image, FilterPreset::Sepia);
    let pixel = output.get_pixel(0, 0);
    assert!(pixel[0] > pixel[1], "r {} > g {}", pixel[0], pixel[1]);
    assert!(pixel[1] > pixel[2], "g {} > b {}", pixel[1], pixel[2]);
    let r = 0.393 * 128.0 + 0.769 * 128.0 + 0.189 * 128.0;
    let g = 0.349 * 128.0 + 0.686 * 128.0 + 0.168 * 128.0;
    let b = 0.272 * 128.0 + 0.534 * 128.0 + 0.131 * 128.0;
    assert!((f64::from(pixel[0]) - r).abs() <= 1.5, "r {} vs {r}", pixel[0]);
    assert!((f64::from(pixel[1]) - g).abs() <= 1.5, "g {} vs {g}", pixel[1]);
    assert!((f64::from(pixel[2]) - b).abs() <= 1.5, "b {} vs {b}", pixel[2]);
}

#[test]
fn filter_warm_and_cool_shift_red_and_blue() {
    let image = solid_image([120, 120, 120, 255]);

    let warm = apply_filter(&image, FilterPreset::Warm);
    let wp = warm.get_pixel(0, 0);
    assert!(wp[0] > 120, "warm red {} should increase", wp[0]);
    assert!(wp[2] < 120, "warm blue {} should decrease", wp[2]);
    assert_eq!(wp[1], 120);

    let cool = apply_filter(&image, FilterPreset::Cool);
    let cp = cool.get_pixel(0, 0);
    assert!(cp[2] > 120, "cool blue {} should increase", cp[2]);
    assert!(cp[0] < 120, "cool red {} should decrease", cp[0]);
    assert_eq!(cp[1], 120);
}

#[test]
fn filter_vivid_increases_saturation() {
    let image = rgba_image(
        2,
        1,
        &[[200, 100, 50, 255], [128, 128, 128, 255]],
    );
    let output = apply_filter(&image, FilterPreset::Vivid);
    let first = output.get_pixel(0, 0);
    let original_span = i32::from(200u8) - i32::from(50u8);
    let filtered_span = i32::from(first[0]) - i32::from(first[2]);
    assert!(
        filtered_span > original_span,
        "r' - b' = {filtered_span} should exceed {original_span}"
    );

    let luma = 0.299 * 128.0 + 0.587 * 128.0 + 0.114 * 128.0;
    let middle = output.get_pixel(1, 0);
    assert!(
        (f64::from(middle[1]) - luma).abs() <= 2.0,
        "middle channel {} should stay near luma {luma}",
        middle[1]
    );
}

#[test]
fn filter_none_returns_identical_pixels() {
    let pixels = [
        [12, 34, 56, 255],
        [200, 100, 50, 128],
        [0, 0, 0, 0],
        [255, 255, 255, 255],
    ];
    let image = rgba_image(2, 2, &pixels);
    let output = apply_filter(&image, FilterPreset::None);
    assert_eq!(output.as_raw(), image.as_raw());

    for pixel in [[0, 0, 0, 255], [255, 255, 255, 255]] {
        let solid = solid_image(pixel);
        for preset in ALL {
            let result = apply_filter(&solid, preset);
            assert_eq!(result.dimensions(), solid.dimensions());
        }
    }

    let white_warm = apply_filter(&solid_image([255, 255, 255, 255]), FilterPreset::Warm);
    assert_eq!(white_warm.get_pixel(0, 0)[0], 255);
    assert_eq!(white_warm.get_pixel(0, 0)[1], 255);
    assert_eq!(white_warm.get_pixel(0, 0)[2], 235);
}

#[test]
fn filter_preserves_size_and_alpha() {
    let alphas = [0u8, 64, 128, 200, 255, 17];
    let colors = [
        [200, 100, 50],
        [10, 20, 30],
        [255, 255, 255],
        [0, 0, 0],
        [128, 128, 128],
        [77, 133, 211],
    ];
    let pixels: Vec<[u8; 4]> = colors
        .iter()
        .zip(alphas)
        .map(|(color, alpha)| [color[0], color[1], color[2], alpha])
        .collect();
    let image = rgba_image(3, 2, &pixels);

    for preset in ALL {
        let output = apply_filter(&image, preset);
        assert_eq!(output.dimensions(), (3, 2));
        for (index, pixel) in output.pixels().enumerate() {
            assert_eq!(pixel[3], alphas[index], "preset {:?} alpha", preset);
        }
    }
}
