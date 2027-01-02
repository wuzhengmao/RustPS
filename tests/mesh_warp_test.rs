use image::{Rgba, RgbaImage};
use rustps::engine::mesh::{
    MESH_CROP_CENTER_Y, MESH_CROP_SCALE, MESH_DEFAULT_STRENGTH, MESH_EYE_LEFT, MESH_EYE_RIGHT,
    MESH_FRAME_MARGIN, MESH_INPUT_SIZE, MESH_MIN_EYE_DISTANCE, MESH_POINT_COUNT,
    MESH_PRESENCE_THRESHOLD, MESH_STRENGTH_MAX, MESH_STRENGTH_MIN, MESH_VERTEX_COUNT, MeshPoints,
    MeshWarp, align_reference, blend_mesh_points, mesh_topology, normalize_reference,
    validate_mesh_warp, warp_mesh,
};
use rustps::engine::{EditParams, EditSession, ImageDocument};

fn assert_xy(point: [f32; 2], x: f32, y: f32) {
    assert!(
        (point[0] - x).abs() < 1e-4 && (point[1] - y).abs() < 1e-4,
        "期望 ({x}, {y})，实际 ({}, {})",
        point[0],
        point[1]
    );
}

fn canonical_source_points(offset: f32, scale: f32) -> MeshPoints {
    let topology = mesh_topology();
    std::array::from_fn(|index| {
        let vertex = topology.vertices[index];
        [offset + vertex[0] * scale, offset + vertex[1] * scale]
    })
}

#[test]
fn mesh_constants_and_defaults_match_design() {
    assert_eq!(MESH_INPUT_SIZE, 256);
    assert_eq!(MESH_POINT_COUNT, 478);
    assert_eq!(MESH_VERTEX_COUNT, 468);
    assert_eq!(MESH_EYE_RIGHT, 33);
    assert_eq!(MESH_EYE_LEFT, 263);
    assert_eq!(MESH_PRESENCE_THRESHOLD, 0.5);
    assert_eq!(MESH_STRENGTH_MIN, 0.0);
    assert_eq!(MESH_STRENGTH_MAX, 1.0);
    assert_eq!(MESH_DEFAULT_STRENGTH, 0.8);
    assert_eq!(MESH_CROP_SCALE, 1.5);
    assert_eq!(MESH_CROP_CENTER_Y, 0.45);
    assert_eq!(MESH_FRAME_MARGIN, 0.25);
    assert_eq!(MESH_MIN_EYE_DISTANCE, 1e-3);

    let default = MeshWarp::default();
    assert_eq!(default.strength, 0.0);
    assert!(!default.has_reference());
    assert!(default.is_identity());

    let mut with_reference = MeshWarp::default();
    with_reference.reference[0] = [1.0, 0.0];
    assert!(with_reference.has_reference());
    assert!(with_reference.is_identity(), "强度为 0 时仍为恒等");

    with_reference.strength = 0.8;
    assert!(!with_reference.is_identity());
}

#[test]
fn validate_mesh_warp_rejects_invalid_values() {
    let mut warp = MeshWarp::default();
    warp.reference[0] = [1.0, 2.0];
    warp.strength = 0.8;
    assert!(validate_mesh_warp(&warp).is_ok());

    warp.strength = -0.1;
    let error = validate_mesh_warp(&warp).unwrap_err();
    assert!(error.contains("参考变形强度"), "{error}");
    assert!(error.contains("超出允许范围 [0, 1]"), "{error}");

    warp.strength = 1.5;
    assert!(validate_mesh_warp(&warp).unwrap_err().contains("超出允许范围 [0, 1]"));

    warp.strength = f32::NAN;
    assert_eq!(validate_mesh_warp(&warp).unwrap_err(), "参考变形强度必须是有限数值");
    warp.strength = f32::INFINITY;
    assert_eq!(validate_mesh_warp(&warp).unwrap_err(), "参考变形强度必须是有限数值");

    warp.strength = 0.5;
    warp.reference[7] = [f32::NAN, 0.0];
    assert_eq!(validate_mesh_warp(&warp).unwrap_err(), "参考关键点必须是有限数值");
}

#[test]
fn mesh_warp_serde_roundtrip_and_defaults() {
    let mut warp = MeshWarp::default();
    warp.strength = 0.8;
    for (index, point) in warp.reference.iter_mut().enumerate() {
        *point = [index as f32 * 0.01 - 1.0, -(index as f32) * 0.02 + 0.5];
    }
    let json = serde_json::to_string(&warp).expect("序列化应成功");
    let parsed: MeshWarp = serde_json::from_str(&json).expect("反序列化应成功");
    assert_eq!(parsed, warp);

    let value: serde_json::Value = serde_json::from_str(&json).expect("JSON 应合法");
    assert_eq!(value["reference"].as_array().map(Vec::len), Some(468));
    let strength = value["strength"].as_f64().expect("strength 应为数字");
    assert!((strength - 0.8).abs() < 1e-6, "strength = {strength}");

    let empty: MeshWarp = serde_json::from_str("{}").expect("空对象应按默认值恢复");
    assert_eq!(empty, MeshWarp::default());

    let only_strength: MeshWarp =
        serde_json::from_str(r#"{"strength":0.5}"#).expect("缺 reference 应取全 0");
    assert_eq!(only_strength.strength, 0.5);
    assert!(!only_strength.has_reference());
}

#[test]
fn normalize_reference_maps_eye_frame() {
    let mut points = [[0.0f32; 2]; MESH_POINT_COUNT];
    points[MESH_EYE_RIGHT] = [100.0, 100.0];
    points[MESH_EYE_LEFT] = [200.0, 100.0];
    points[0] = [150.0, 120.0];
    points[1] = [150.0, 80.0];

    let reference = normalize_reference(&points).expect("非退化双眼应成功归一化");
    assert_xy(reference[MESH_EYE_RIGHT], -0.5, 0.0);
    assert_xy(reference[MESH_EYE_LEFT], 0.5, 0.0);
    assert_xy(reference[0], 0.0, 0.2);
    assert_xy(reference[1], 0.0, -0.2);
}

#[test]
fn normalize_reference_handles_rotated_eyes() {
    let mut points = [[0.0f32; 2]; MESH_POINT_COUNT];
    points[MESH_EYE_RIGHT] = [100.0, 100.0];
    points[MESH_EYE_LEFT] = [100.0, 200.0];
    points[0] = [150.0, 150.0];

    let reference = normalize_reference(&points).expect("旋转双眼应成功归一化");
    assert_xy(reference[MESH_EYE_RIGHT], -0.5, 0.0);
    assert_xy(reference[MESH_EYE_LEFT], 0.5, 0.0);
    assert_xy(reference[0], 0.0, -0.5);
}

#[test]
fn normalize_reference_rejects_degenerate_eyes() {
    let mut points = [[0.0f32; 2]; MESH_POINT_COUNT];
    points[MESH_EYE_RIGHT] = [100.0, 100.0];
    points[MESH_EYE_LEFT] = [100.0, 100.0];
    assert!(normalize_reference(&points).is_none());

    points[MESH_EYE_LEFT] = [100.0 + 1e-6, 100.0];
    assert!(normalize_reference(&points).is_none());

    points[MESH_EYE_LEFT] = [f32::NAN, 100.0];
    assert!(normalize_reference(&points).is_none());

    let zeros = [[0.0f32; 2]; MESH_POINT_COUNT];
    assert!(normalize_reference(&zeros).is_none());
}

#[test]
fn align_reference_roundtrips_source() {
    let mut points = [[0.0f32; 2]; MESH_POINT_COUNT];
    points[MESH_EYE_RIGHT] = [50.0, 60.0];
    points[MESH_EYE_LEFT] = [110.0, 72.0];
    for (index, point) in points.iter_mut().enumerate() {
        if index == MESH_EYE_RIGHT || index == MESH_EYE_LEFT {
            continue;
        }
        *point = [30.0 + (index % 60) as f32, 40.0 + (index / 60) as f32 * 3.0];
    }

    let reference = normalize_reference(&points).expect("应成功归一化");
    let aligned = align_reference(&reference, &points).expect("应成功对齐回原坐标系");
    for index in 0..MESH_VERTEX_COUNT {
        assert!(
            (aligned[index][0] - points[index][0]).abs() < 1e-3
                && (aligned[index][1] - points[index][1]).abs() < 1e-3,
            "顶点 {index} 往返误差过大：{:?} vs {:?}",
            aligned[index],
            points[index]
        );
    }
    assert_xy(aligned[MESH_EYE_RIGHT], points[MESH_EYE_RIGHT][0], points[MESH_EYE_RIGHT][1]);
    assert_xy(aligned[MESH_EYE_LEFT], points[MESH_EYE_LEFT][0], points[MESH_EYE_LEFT][1]);
}

#[test]
fn align_reference_rejects_degenerate_source() {
    let reference = [[0.0f32; 2]; MESH_VERTEX_COUNT];
    let mut source = [[0.0f32; 2]; MESH_POINT_COUNT];
    assert!(align_reference(&reference, &source).is_none());

    source[MESH_EYE_RIGHT] = [20.0, 20.0];
    source[MESH_EYE_LEFT] = [20.0, 20.0];
    assert!(align_reference(&reference, &source).is_none());
}

#[test]
fn blend_mesh_points_interpolates() {
    let source = [[0.0f32; 2]; MESH_VERTEX_COUNT];
    let mut target = [[0.0f32; 2]; MESH_VERTEX_COUNT];
    target[5] = [10.0, 20.0];

    assert_xy(blend_mesh_points(&source, &target, 0.0)[5], 0.0, 0.0);
    assert_xy(blend_mesh_points(&source, &target, 0.5)[5], 5.0, 10.0);
    assert_xy(blend_mesh_points(&source, &target, 1.0)[5], 10.0, 20.0);
    assert_xy(blend_mesh_points(&source, &target, 2.0)[5], 10.0, 20.0);
    assert_xy(blend_mesh_points(&source, &target, -1.0)[5], 0.0, 0.0);
    assert_xy(blend_mesh_points(&source, &target, 0.5)[6], 0.0, 0.0);
}

#[test]
fn mesh_topology_matches_canonical_mesh() {
    let topology = mesh_topology();
    assert_eq!(topology.vertices.len(), MESH_VERTEX_COUNT);
    assert_eq!(topology.triangles.len(), 898);
    assert_eq!(topology.boundary.len(), 36);
    for triangle in &topology.triangles {
        for &index in triangle {
            assert!((index as usize) < MESH_VERTEX_COUNT, "三角形索引越界：{index}");
        }
    }
    let mut unique = std::collections::BTreeSet::new();
    for &index in &topology.boundary {
        assert!((index as usize) < MESH_VERTEX_COUNT, "边界索引越界：{index}");
        assert!(unique.insert(index), "边界顶点重复：{index}");
    }
}

#[test]
fn warp_mesh_identity_keeps_pixels() {
    let image = RgbaImage::from_fn(96, 96, |x, y| {
        Rgba([
            ((x * 3) % 256) as u8,
            ((y * 5) % 256) as u8,
            (((x + y) * 7) % 256) as u8,
            255,
        ])
    });
    let source = canonical_source_points(48.0, 5.0);
    let output = warp_mesh(&image, &source, &source);
    assert_eq!(output.dimensions(), image.dimensions());
    for y in 0..96 {
        for x in 0..96 {
            let before = image.get_pixel(x, y).0;
            let after = output.get_pixel(x, y).0;
            for channel in 0..3 {
                let diff = (i32::from(before[channel]) - i32::from(after[channel])).abs();
                assert!(diff <= 1, "像素 ({x},{y}) 通道 {channel} 变化 {diff}");
            }
            assert_eq!(before[3], after[3], "alpha 应保持");
        }
    }
}

#[test]
fn warp_mesh_shifts_interior_and_leaves_outside() {
    let image = RgbaImage::from_fn(200, 200, |x, y| {
        Rgba([
            ((x * 2 + y) % 256) as u8,
            ((y * 3 + x) % 256) as u8,
            (((x ^ y) * 5) % 256) as u8,
            255,
        ])
    });
    let source = canonical_source_points(100.0, 5.0);
    let target: MeshPoints = std::array::from_fn(|index| {
        [source[index][0] + 4.0, source[index][1]]
    });
    let output = warp_mesh(&image, &source, &target);

    for channel in 0..3 {
        let moved = output.get_pixel(100, 100).0[channel];
        let expected = image.get_pixel(96, 100).0[channel];
        let diff = (i32::from(moved) - i32::from(expected)).abs();
        assert!(diff <= 1, "内部像素通道 {channel}: {moved} vs {expected}");
    }
    for (x, y) in [(5, 5), (195, 195), (5, 195), (195, 5)] {
        assert_eq!(output.get_pixel(x, y), image.get_pixel(x, y), "外部像素 ({x},{y}) 应保持");
    }
    assert_eq!(output.dimensions(), image.dimensions());
}

#[test]
fn session_set_mesh_warp_validates_and_records_history() {
    let mut session = EditSession::new(ImageDocument::new(
        RgbaImage::from_pixel(8, 8, Rgba([90, 110, 130, 255])),
        "mesh.png",
    ));
    let mut warp = MeshWarp::default();
    warp.reference[0] = [1.0, 0.5];

    warp.strength = 1.5;
    let error = session.set_mesh_warp(warp).unwrap_err();
    assert!(error.contains("参考变形强度 1.5 超出允许范围 [0, 1]"), "{error}");
    assert_eq!(session.params().mesh_warp, MeshWarp::default());
    assert_eq!(session.history().undo_len(), 0);

    warp.strength = 0.8;
    session.set_mesh_warp(warp).expect("合法参数应成功");
    assert_eq!(session.params().mesh_warp, warp);
    assert_eq!(session.history().undo_len(), 1);
    let entries = session.history_entries();
    assert!(
        entries.iter().any(|entry| entry.label == "参考变形"),
        "历史应包含「参考变形」标签：{:?}",
        entries.iter().map(|entry| &entry.label).collect::<Vec<_>>()
    );

    session.set_mesh_warp(warp).expect("同值应成功");
    assert_eq!(session.history().undo_len(), 1, "同值不记历史");

    warp.strength = 0.5;
    session.set_mesh_warp(warp).expect("改强度应成功");
    assert_eq!(session.history().undo_len(), 2);
    assert_eq!(session.params().mesh_warp.reference[0], [1.0, 0.5]);

    assert!(session.undo());
    assert_eq!(session.params().mesh_warp.strength, 0.8);
    assert_eq!(session.params().mesh_warp.reference[0], [1.0, 0.5]);
}

#[test]
fn edit_params_serde_keeps_mesh_warp() {
    let mut params = EditParams::default();
    params.mesh_warp.strength = 0.8;
    params.mesh_warp.reference[10] = [-0.25, 0.75];

    let json = serde_json::to_string(&params).expect("序列化应成功");
    let value: serde_json::Value = serde_json::from_str(&json).expect("JSON 应合法");
    assert_eq!(value["mesh_warp"]["reference"].as_array().map(Vec::len), Some(468));
    let strength = value["mesh_warp"]["strength"].as_f64().expect("strength 应为数字");
    assert!((strength - 0.8).abs() < 1e-6);

    let parsed: EditParams = serde_json::from_str(&json).expect("反序列化应成功");
    assert_eq!(parsed.mesh_warp, params.mesh_warp);

    let legacy: EditParams =
        serde_json::from_str(r#"{"exposure_ev":0.5}"#).expect("旧 JSON 应兼容");
    assert_eq!(legacy.exposure_ev, 0.5);
    assert_eq!(legacy.mesh_warp, MeshWarp::default());
    assert!(legacy.mesh_warp.is_identity());
}
