use rustps::engine::Face;
use rustps::mcp::executor::face_payload;
use rustps::mcp::{TOOL_NAMES, find_tool};

const FACE: Face = Face {
    x: 20.0,
    y: 10.0,
    width: 40.0,
    height: 48.0,
    confidence: 0.99,
    landmarks: [[30.0, 30.0], [50.0, 30.0], [40.0, 38.0], [33.0, 50.0], [47.0, 50.0]],
};

const FACE_SHAPE_KEYS: [&str; 22] = [
    "slim_face",
    "big_eyes",
    "slim_nose",
    "chin",
    "cheekbones",
    "philtrum",
    "jawline",
    "brows",
    "eye_spacing",
    "inner_corner",
    "outer_corner",
    "lower_lid",
    "aegyo_sal",
    "eye_bags",
    "nose_width",
    "nose_length",
    "mouth_corner",
    "lips",
    "forehead_height",
    "hairline",
    "temples",
    "crown",
];

fn assert_close(value: &serde_json::Value, expected: f64) {
    let actual = value.as_f64().expect("数值应为 JSON number");
    assert!(
        (actual - expected).abs() < 1e-4,
        "expected {expected}, got {actual}"
    );
}

#[test]
fn detect_faces_tool_describes_recommendation() {
    assert_eq!(TOOL_NAMES.len(), 23);
    let definition = find_tool("detect_faces").expect("find_tool 应找到 detect_faces");
    assert!(
        definition.description.contains("recommendation"),
        "description 应提到 recommendation: {}",
        definition.description
    );
    assert!(
        definition.description.contains("推荐"),
        "description 应说明推荐脸型参数: {}",
        definition.description
    );
}

#[test]
fn face_payload_includes_recommendation() {
    let payload = face_payload(&FACE);
    assert_eq!(payload["x"], 20);
    assert_eq!(payload["y"], 10);
    assert_eq!(payload["width"], 40);
    assert_eq!(payload["height"], 48);
    assert_close(&payload["confidence"], 0.99);
    assert_eq!(
        payload["landmarks"],
        serde_json::json!([[30, 30], [50, 30], [40, 38], [33, 50], [47, 50]])
    );

    let recommendation = payload["recommendation"]
        .as_object()
        .unwrap_or_else(|| panic!("recommendation 应为对象: {payload}"));
    assert_eq!(recommendation.len(), 22);
    for key in FACE_SHAPE_KEYS {
        assert!(
            recommendation.contains_key(key),
            "recommendation 缺少字段 {key}"
        );
    }
    assert_close(&recommendation["slim_face"], 0.65);
    assert_close(&recommendation["eye_spacing"], -0.5);
    assert_close(&recommendation["forehead_height"], -0.45);
    assert_close(&recommendation["chin"], 0.8);
    assert_close(&recommendation["nose_length"], 0.6);
    assert_close(&recommendation["philtrum"], 0.65);
    assert_close(&recommendation["lips"], 0.15);
    for key in [
        "big_eyes",
        "slim_nose",
        "cheekbones",
        "jawline",
        "brows",
        "inner_corner",
        "outer_corner",
        "lower_lid",
        "aegyo_sal",
        "eye_bags",
        "nose_width",
        "mouth_corner",
        "hairline",
        "temples",
        "crown",
    ] {
        assert_close(&recommendation[key], 0.0);
    }
}

#[test]
fn face_payload_degenerate_face_and_rounding() {
    let degenerate = Face {
        width: 0.0,
        ..FACE
    };
    let payload = face_payload(&degenerate);
    let recommendation = payload["recommendation"]
        .as_object()
        .expect("recommendation 应为对象");
    assert_eq!(recommendation.len(), 22);
    for (key, value) in recommendation {
        assert_close(value, 0.0);
        assert!(
            FACE_SHAPE_KEYS.contains(&key.as_str()),
            "未知的推荐字段 {key}"
        );
    }

    let rounded = Face {
        x: 20.6,
        y: 9.4,
        width: 40.5,
        height: 48.2,
        confidence: 0.93726,
        landmarks: [[30.4, 30.6], [50.2, 29.5], [40.0, 38.5], [33.3, 49.6], [47.0, 50.0]],
    };
    let payload = face_payload(&rounded);
    assert_eq!(payload["x"], 21);
    assert_eq!(payload["y"], 9);
    assert_eq!(payload["width"], 41);
    assert_eq!(payload["height"], 48);
    assert_close(&payload["confidence"], 0.9373);
    assert_eq!(
        payload["landmarks"],
        serde_json::json!([[30, 31], [50, 30], [40, 39], [33, 50], [47, 50]])
    );
    assert_eq!(
        payload["recommendation"]
            .as_object()
            .expect("recommendation 应为对象")
            .len(),
        22
    );
}
