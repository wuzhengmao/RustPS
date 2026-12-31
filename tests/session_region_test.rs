use image::{Rgba, RgbaImage};
use rustps::engine::{
    Crop, EditParams, EditSession, FilterPreset, ImageDocument, MAX_REGION_LAYERS, RegionLayer,
    RegionShape, describe_change,
};

fn solid_document(width: u32, height: u32, pixel: [u8; 4]) -> ImageDocument {
    ImageDocument::new(
        RgbaImage::from_pixel(
            width,
            height,
            Rgba([pixel[0], pixel[1], pixel[2], pixel[3]]),
        ),
        "sample.png",
    )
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

#[test]
fn session_set_region_layer_records_history_and_undo() {
    let mut session = EditSession::new(solid_document(8, 8, [128, 128, 128, 255]));
    let layer = RegionLayer {
        exposure_ev: 1.0,
        ..enabled_rect(1, 1, 4, 4)
    };
    session.set_region_layer(0, layer).expect("设置区域层");
    assert_eq!(session.params().regions[0], layer);
    assert!(session.can_undo());

    assert!(session.undo());
    assert_eq!(
        session.params().regions,
        [RegionLayer::default(); MAX_REGION_LAYERS]
    );
    assert!(session.redo());
    assert_eq!(session.params().regions[0], layer);
}

#[test]
fn session_set_region_layer_same_value_skips_history() {
    let mut session = EditSession::new(solid_document(8, 8, [128, 128, 128, 255]));
    let layer = RegionLayer {
        exposure_ev: 1.0,
        ..enabled_rect(1, 1, 4, 4)
    };
    session.set_region_layer(0, layer).expect("设置区域层");
    assert_eq!(session.history().undo_len(), 1);
    session.set_region_layer(0, layer).expect("相同区域层");
    assert_eq!(session.history().undo_len(), 1);
}

#[test]
fn session_set_region_layer_validates_index_and_bounds() {
    let mut session = EditSession::new(solid_document(8, 8, [128, 128, 128, 255]));
    let layer = enabled_rect(1, 1, 4, 4);
    let error = session
        .set_region_layer(4, layer)
        .expect_err("索引 4 应报错");
    assert!(error.contains("区域层索引超出范围"), "{error}");

    let out_of_bounds = enabled_rect(6, 2, 3, 3);
    let error = session
        .set_region_layer(0, out_of_bounds)
        .expect_err("越界区域应报错");
    assert!(error.contains("区域超出图像范围"), "{error}");
    assert_eq!(
        session.params().regions,
        [RegionLayer::default(); MAX_REGION_LAYERS]
    );
    assert_eq!(session.history().undo_len(), 0);
}

#[test]
fn session_clear_regions_records_history() {
    let mut session = EditSession::new(solid_document(8, 8, [128, 128, 128, 255]));
    let layer0 = RegionLayer {
        exposure_ev: 1.0,
        ..enabled_rect(0, 0, 4, 4)
    };
    let layer1 = RegionLayer {
        shape: RegionShape::Ellipse,
        tint: 0.5,
        ..enabled_rect(1, 1, 3, 3)
    };
    session.set_region_layer(0, layer0).expect("设置层 0");
    session.set_region_layer(1, layer1).expect("设置层 1");
    let before_clear = session.params();
    session.clear_regions();
    let cleared = session.params();
    assert_eq!(cleared.regions, [RegionLayer::default(); MAX_REGION_LAYERS]);
    assert_eq!(describe_change(&before_clear, &cleared), "清除区域");
    assert_eq!(session.history().undo_len(), 3);
    assert!(session.undo());
    let restored = session.params();
    assert_eq!(restored.regions[0], layer0);
    assert_eq!(restored.regions[1], layer1);
}

#[test]
fn session_set_rotation_clears_regions() {
    let mut session = EditSession::new(solid_document(8, 8, [128, 128, 128, 255]));
    let layer = RegionLayer {
        exposure_ev: 1.0,
        ..enabled_rect(1, 1, 4, 4)
    };
    session.set_region_layer(0, layer).expect("设置区域层");
    session.set_rotation(90.0).expect("旋转");
    assert_eq!(
        session.params().regions,
        [RegionLayer::default(); MAX_REGION_LAYERS]
    );
}

#[test]
fn session_set_crop_clears_regions_and_render() {
    let mut session = EditSession::new(solid_document(8, 8, [128, 128, 128, 255]));
    let layer = RegionLayer {
        exposure_ev: 1.0,
        ..enabled_rect(1, 1, 4, 4)
    };
    session.set_region_layer(0, layer).expect("设置区域层");
    session
        .set_crop(Some(Crop::new(0, 0, 6, 6)))
        .expect("设置裁剪");
    assert_eq!(
        session.params().regions,
        [RegionLayer::default(); MAX_REGION_LAYERS]
    );

    let region = RegionLayer {
        exposure_ev: 1.0,
        ..enabled_rect(0, 0, 3, 3)
    };
    session.set_region_layer(0, region).expect("裁剪后设置区域层");
    let rendered = session.render();
    assert_eq!(rendered.dimensions(), (6, 6));
    assert_ne!(*rendered.pixels.get_pixel(0, 0), Rgba([128, 128, 128, 255]));
    assert_eq!(
        *rendered.pixels.get_pixel(5, 5),
        Rgba([128, 128, 128, 255])
    );
}

#[test]
fn describe_change_labels_region() {
    let default = EditParams::default();
    let layer = RegionLayer {
        exposure_ev: 1.0,
        ..enabled_rect(0, 0, 4, 4)
    };
    let with_region = EditParams {
        regions: [
            layer,
            RegionLayer::default(),
            RegionLayer::default(),
            RegionLayer::default(),
        ],
        ..EditParams::default()
    };
    assert_eq!(describe_change(&default, &with_region), "区域调整");
    assert_eq!(describe_change(&with_region, &default), "清除区域");

    let after = EditParams {
        filter: FilterPreset::BlackWhite,
        ..with_region
    };
    assert_eq!(
        describe_change(&default, &after),
        "滤镜 黑白、区域调整"
    );
}
