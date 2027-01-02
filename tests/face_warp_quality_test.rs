use rustps::engine::{Face, FaceShape, face_warp_displacement};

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

fn disp(shape: &FaceShape, x: f32, y: f32) -> [f32; 2] {
    face_warp_displacement(x, y, shape, &[FACE])
}

fn assert_zero(shape: &FaceShape, x: f32, y: f32, label: &str) {
    let [dx, dy] = disp(shape, x, y);
    assert!(
        dx.abs() < 1e-6 && dy.abs() < 1e-6,
        "{label} 处不应有位移：({x}, {y}) -> ({dx}, {dy})"
    );
}

#[test]
fn face_warp_displacement_is_zero_outside_support() {
    let shape = FaceShape {
        slim_face: 1.0,
        big_eyes: 1.0,
        slim_nose: 1.0,
        chin: 1.0,
        cheekbones: 1.0,
        philtrum: 1.0,
        jawline: 1.0,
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
    for (x, y) in [(0.0, 0.0), (63.0, 63.0), (0.0, 63.0), (63.0, 5.0)] {
        let [dx, dy] = disp(&shape, x, y);
        assert!(
            dx.abs() < 1e-6 && dy.abs() < 1e-6,
            "脸框支撑之外不应有位移：({x}, {y}) -> ({dx}, {dy})"
        );
    }
}

#[test]
fn face_warp_identity_shape_returns_zero_displacement() {
    let shape = FaceShape::default();
    for (x, y) in [(24.0, 20.0), (32.0, 26.0), (16.0, 32.0), (32.0, 46.0)] {
        assert_zero(&shape, x, y, "恒等参数");
    }
}

#[test]
fn face_warp_slim_face_leaves_eyes_and_mouth_untouched() {
    let shape = FaceShape {
        slim_face: 1.0,
        ..FaceShape::default()
    };
    assert_zero(&shape, 24.0, 20.0, "右眼");
    assert_zero(&shape, 40.0, 20.0, "左眼");
    assert_zero(&shape, 26.0, 38.0, "右嘴角");
    assert_zero(&shape, 38.0, 38.0, "左嘴角");
}

#[test]
fn face_warp_slim_nose_has_no_seam_across_axis() {
    let shape = FaceShape {
        slim_nose: 1.0,
        ..FaceShape::default()
    };
    for y in [26.0_f32, 28.0, 30.0] {
        assert_zero(&shape, 32.0, y, "鼻梁中线");
        let left = disp(&shape, 31.95, y)[0];
        let right = disp(&shape, 32.05, y)[0];
        assert!(left > 0.0, "鼻轴左侧应向右收缩：{y} -> {left}");
        assert!(right < 0.0, "鼻轴右侧应向左收缩：{y} -> {right}");
        assert!(
            (left - right).abs() < 0.05,
            "鼻梁中线两侧位移应连续：{left} vs {right} @ y={y}"
        );
    }
}

#[test]
fn face_warp_chin_leaves_mouth_line_untouched() {
    let shape = FaceShape {
        chin: 1.0,
        ..FaceShape::default()
    };
    for x in [28.0_f32, 32.0, 36.0] {
        assert_zero(&shape, x, 38.0, "嘴线");
    }
    let [_, dy] = disp(&shape, 32.0, 46.0);
    assert!(dy > 1.0, "下巴线应被向下拉伸：{dy}");
}

#[test]
fn face_warp_displacement_is_bounded() {
    let bound = 0.08 * FACE.width.max(FACE.height);
    for chin in [1.0_f32, -1.0] {
        let shape = FaceShape {
            slim_face: 1.0,
            big_eyes: 1.0,
            slim_nose: 1.0,
            chin,
            cheekbones: 1.0,
            philtrum: 1.0,
            jawline: 1.0,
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
        for iy in 0..=64 {
            for ix in 0..=64 {
                let [dx, dy] = disp(&shape, ix as f32, iy as f32);
                assert!(
                    dx.abs() <= bound && dy.abs() <= bound,
                    "位移超出上限 {bound}：({ix}, {iy}) -> ({dx}, {dy})"
                );
            }
        }
    }
}

#[test]
fn face_warp_mapping_is_monotone_horizontally() {
    let shape = FaceShape {
        slim_face: 1.0,
        big_eyes: 1.0,
        slim_nose: 1.0,
        chin: 1.0,
        cheekbones: 1.0,
        philtrum: 1.0,
        jawline: 1.0,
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
    for y in [12.0_f32, 20.0, 26.0, 32.0, 38.0, 46.0] {
        let mut previous = f32::NEG_INFINITY;
        for step in 0..=126 {
            let x = step as f32 * 0.5;
            let source = x - disp(&shape, x, y)[0];
            assert!(
                source - previous > 0.05,
                "行 y={y} 在 x={x} 附近发生折叠：{previous} -> {source}"
            );
            previous = source;
        }
    }
}

#[test]
fn face_warp_mapping_is_monotone_vertically() {
    for chin in [1.0_f32, -1.0] {
        let shape = FaceShape {
            big_eyes: 1.0,
            chin,
            ..FaceShape::default()
        };
        for x in [20.0_f32, 24.0, 32.0, 40.0] {
            let mut previous = f32::NEG_INFINITY;
            for step in 0..=126 {
                let y = step as f32 * 0.5;
                let source = y - disp(&shape, x, y)[1];
                assert!(
                    source - previous > 0.05,
                    "列 x={x}（chin={chin}）在 y={y} 附近发生折叠：{previous} -> {source}"
                );
                previous = source;
            }
        }
    }
}

#[test]
fn face_warp_big_eyes_protects_brow_and_nose_bridge() {
    let shape = FaceShape {
        big_eyes: 1.0,
        ..FaceShape::default()
    };
    assert_zero(&shape, 24.0, 14.0, "眉毛");
    assert_zero(&shape, 32.0, 26.0, "鼻梁");
    let [dx, dy] = disp(&shape, 26.0, 20.0);
    assert!(
        dx > 0.1 && dy.abs() < 1e-6,
        "眼裂外侧应向外放大：({dx}, {dy})"
    );
}
