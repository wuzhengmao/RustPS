use rustps::engine::Crop;
use rustps::ui::crop_tool::{CropRatio, image_rect, screen_to_image, selection_from_drag};

fn assert_close(actual: f32, expected: f32, message: &str) {
    assert!(
        (actual - expected).abs() < 1e-4,
        "{message}: actual {actual}, expected {expected}"
    );
}

#[test]
fn crop_ratio_labels_and_aspects() {
    assert_eq!(
        CropRatio::ALL,
        [
            CropRatio::Free,
            CropRatio::Square,
            CropRatio::FourThree,
            CropRatio::SixteenNine,
            CropRatio::ThreeTwo,
        ]
    );
    let labels = ["自由", "1:1", "4:3", "16:9", "3:2"];
    let aspects = [None, Some(1.0_f32), Some(4.0 / 3.0), Some(16.0 / 9.0), Some(1.5)];
    for (index, ratio) in CropRatio::ALL.into_iter().enumerate() {
        assert_eq!(ratio.label(), labels[index]);
        match (ratio.aspect(), aspects[index]) {
            (None, None) => {}
            (Some(actual), Some(expected)) => assert!(
                (actual - expected).abs() < 1e-6,
                "ratio {:?}: actual {actual}, expected {expected}",
                ratio
            ),
            (actual, expected) => panic!("ratio {:?}: {actual:?} != {expected:?}", ratio),
        }
    }
}

#[test]
fn image_rect_centers_and_pans() {
    let first = image_rect((0.0, 0.0, 800.0, 600.0), (10.0, 20.0), 0.5, (800, 400));
    let expected = (210.0, 220.0, 400.0, 200.0);
    assert_close(first.0, expected.0, "left");
    assert_close(first.1, expected.1, "top");
    assert_close(first.2, expected.2, "width");
    assert_close(first.3, expected.3, "height");

    let second = image_rect((100.0, 50.0, 400.0, 300.0), (0.0, 0.0), 1.0, (400, 300));
    assert_close(second.0, 100.0, "left");
    assert_close(second.1, 50.0, "top");
    assert_close(second.2, 400.0, "width");
    assert_close(second.3, 300.0, "height");
}

#[test]
fn screen_to_image_maps_and_clamps() {
    let rect = (100.0, 50.0, 400.0, 200.0);
    let size = (800, 400);
    let cases = [
        ((100.0, 50.0), (0.0, 0.0)),
        ((300.0, 150.0), (400.0, 200.0)),
        ((500.0, 250.0), (800.0, 400.0)),
        ((0.0, 0.0), (0.0, 0.0)),
        ((1000.0, 1000.0), (800.0, 400.0)),
    ];
    for (screen, expected) in cases {
        let mapped = screen_to_image(screen, rect, size);
        assert_close(mapped.0, expected.0, "x");
        assert_close(mapped.1, expected.1, "y");
    }
}

#[test]
fn selection_from_drag_free_mode_clamps_and_rounds() {
    let size = (100, 80);
    assert_eq!(
        selection_from_drag((30.0, 20.0), (70.0, 60.0), size, None),
        Some(Crop::new(30, 20, 40, 40))
    );
    assert_eq!(
        selection_from_drag((70.0, 60.0), (30.0, 20.0), size, None),
        Some(Crop::new(30, 20, 40, 40))
    );
    assert_eq!(
        selection_from_drag((0.0, 0.0), (20.6, 10.4), size, None),
        Some(Crop::new(0, 0, 21, 10))
    );
    assert_eq!(
        selection_from_drag((150.0, 120.0), (90.0, 70.0), size, None),
        Some(Crop::new(90, 70, 10, 10))
    );
}

#[test]
fn selection_from_drag_keeps_aspect_and_clamps() {
    let square = (100, 100);
    assert_eq!(
        selection_from_drag((10.0, 10.0), (50.0, 30.0), square, Some(1.0)),
        Some(Crop::new(10, 10, 40, 40))
    );
    assert_eq!(
        selection_from_drag((80.0, 10.0), (100.0, 40.0), square, Some(4.0 / 3.0)),
        Some(Crop::new(80, 10, 20, 15))
    );
    assert_eq!(
        selection_from_drag((10.0, 10.0), (10.0, 30.0), square, Some(1.0)),
        Some(Crop::new(10, 10, 20, 20))
    );
}

#[test]
fn selection_from_drag_returns_none_when_area_zero() {
    let size = (100, 100);
    assert_eq!(
        selection_from_drag((10.0, 10.0), (10.4, 10.4), size, None),
        None
    );
    assert_eq!(
        selection_from_drag((10.0, 10.0), (10.1, 10.1), size, Some(1.0)),
        None
    );
}
