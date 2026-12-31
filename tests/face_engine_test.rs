use image::{Rgba, RgbaImage};
use rustps::engine::{
    FACE_NMS_THRESHOLD, FACE_SCORE_THRESHOLD, Face, YUNET_INPUT_SIZE, decode_yunet_stride,
    detect_faces, nms_faces, preprocess_yunet, scale_faces,
};

#[test]
fn preprocess_yunet_converts_solid_color_to_bgr_nchw() {
    let image = RgbaImage::from_pixel(8, 8, Rgba([10, 20, 30, 255]));
    let out = preprocess_yunet(&image);
    let plane = (YUNET_INPUT_SIZE * YUNET_INPUT_SIZE) as usize;
    assert_eq!(out.len(), 3 * plane);
    assert!(out[..plane].iter().all(|&v| v == 30.0));
    assert!(out[plane..2 * plane].iter().all(|&v| v == 20.0));
    assert!(out[2 * plane..].iter().all(|&v| v == 10.0));
}

fn single_candidate_arrays(cls_value: f32, obj_value: f32) -> (Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>) {
    let mut cls = vec![0.0f32; 4];
    let mut obj = vec![0.0f32; 4];
    let mut bbox = vec![0.0f32; 16];
    let mut kps = vec![0.0f32; 40];
    cls[3] = cls_value;
    obj[3] = obj_value;
    bbox[12..16].copy_from_slice(&[0.0, 0.0, 2.0f32.ln(), 2.0f32.ln()]);
    for (offset, value) in kps[30..40].iter_mut().enumerate() {
        *value = (offset + 2) as f32;
    }
    (cls, obj, bbox, kps)
}

#[test]
fn decode_yunet_stride_extracts_bbox_and_landmarks() {
    let (cls, obj, bbox, kps) = single_candidate_arrays(0.9, 0.9);
    let faces = decode_yunet_stride(&cls, &obj, &bbox, &kps, 2, 2, 8, 0.5);
    assert_eq!(faces.len(), 1);
    let face = faces[0];
    assert!((face.x - 0.0).abs() < 1e-3, "x={}", face.x);
    assert!((face.y - 0.0).abs() < 1e-3, "y={}", face.y);
    assert!((face.width - 16.0).abs() < 1e-3, "width={}", face.width);
    assert!((face.height - 16.0).abs() < 1e-3, "height={}", face.height);
    assert!((face.confidence - 0.9).abs() < 1e-3, "conf={}", face.confidence);
    let expected = [
        [24.0, 32.0],
        [40.0, 48.0],
        [56.0, 64.0],
        [72.0, 80.0],
        [88.0, 96.0],
    ];
    for (actual, wanted) in face.landmarks.iter().zip(expected.iter()) {
        assert!((actual[0] - wanted[0]).abs() < 1e-3, "lx={}", actual[0]);
        assert!((actual[1] - wanted[1]).abs() < 1e-3, "ly={}", actual[1]);
    }
}

#[test]
fn decode_yunet_filters_low_confidence() {
    let (cls, obj, bbox, kps) = single_candidate_arrays(0.01, 1.0);
    let filtered = decode_yunet_stride(&cls, &obj, &bbox, &kps, 2, 2, 8, 0.5);
    assert!(filtered.is_empty(), "score=0.1 应被过滤");

    let (cls, obj, bbox, kps) = single_candidate_arrays(0.6, 0.9);
    let kept = decode_yunet_stride(&cls, &obj, &bbox, &kps, 2, 2, 8, 0.5);
    assert_eq!(kept.len(), 1, "score≈0.735 应保留");
}

#[test]
fn nms_faces_suppresses_overlapping_boxes() {
    let face = |x: f32, y: f32, confidence: f32| Face {
        x,
        y,
        width: 10.0,
        height: 10.0,
        confidence,
        landmarks: [[0.0; 2]; 5],
    };
    let a = face(0.0, 0.0, 0.9);
    let b = face(1.0, 1.0, 0.8);
    let c = face(50.0, 50.0, 0.7);
    let kept = nms_faces(&[b, c, a], 0.3);
    assert_eq!(kept.len(), 2);
    assert_eq!(kept[0], a);
    assert_eq!(kept[1], c);
}

#[test]
fn scale_faces_scales_bbox_and_landmarks() {
    let face = Face {
        x: 10.0,
        y: 20.0,
        width: 30.0,
        height: 40.0,
        confidence: 0.9,
        landmarks: [
            [1.0, 2.0],
            [3.0, 4.0],
            [5.0, 6.0],
            [7.0, 8.0],
            [9.0, 10.0],
        ],
    };
    let scaled = scale_faces(&[face], 2.0, 1.5, 1000, 1000);
    assert_eq!(scaled.len(), 1);
    let out = scaled[0];
    assert!((out.x - 20.0).abs() < 1e-4);
    assert!((out.y - 30.0).abs() < 1e-4);
    assert!((out.width - 60.0).abs() < 1e-4);
    assert!((out.height - 60.0).abs() < 1e-4);
    let expected = [
        [2.0, 3.0],
        [6.0, 6.0],
        [10.0, 9.0],
        [14.0, 12.0],
        [18.0, 15.0],
    ];
    for (actual, wanted) in out.landmarks.iter().zip(expected.iter()) {
        assert!((actual[0] - wanted[0]).abs() < 1e-4, "lx={}", actual[0]);
        assert!((actual[1] - wanted[1]).abs() < 1e-4, "ly={}", actual[1]);
    }
}

#[test]
fn scale_faces_clamps_to_image_bounds() {
    let face = Face {
        x: -5.0,
        y: -5.0,
        width: 20.0,
        height: 20.0,
        confidence: 0.8,
        landmarks: [
            [-10.0, 700.0],
            [700.0, -10.0],
            [0.0, 0.0],
            [999.0, 999.0],
            [5.0, 5.0],
        ],
    };
    let scaled = scale_faces(&[face], 1.0, 1.0, 640, 480);
    assert_eq!(scaled.len(), 1);
    let out = scaled[0];
    assert!((out.x - 0.0).abs() < 1e-3, "x={}", out.x);
    assert!((out.y - 0.0).abs() < 1e-3, "y={}", out.y);
    assert!((out.width - 15.0).abs() < 1e-3, "width={}", out.width);
    assert!((out.height - 15.0).abs() < 1e-3, "height={}", out.height);
    let expected = [
        [0.0, 480.0],
        [640.0, 0.0],
        [0.0, 0.0],
        [640.0, 480.0],
        [5.0, 5.0],
    ];
    for (actual, wanted) in out.landmarks.iter().zip(expected.iter()) {
        assert!((actual[0] - wanted[0]).abs() < 1e-3, "lx={}", actual[0]);
        assert!((actual[1] - wanted[1]).abs() < 1e-3, "ly={}", actual[1]);
    }
}

#[test]
fn detect_faces_on_blank_image_returns_no_faces() {
    let image = RgbaImage::from_pixel(64, 64, Rgba([0, 0, 0, 255]));
    let faces = detect_faces(&image).expect("空白图应成功返回");
    assert!(faces.is_empty(), "空白图不应检测到人脸: {faces:?}");
    assert_eq!(FACE_SCORE_THRESHOLD, 0.9);
    assert_eq!(FACE_NMS_THRESHOLD, 0.3);
}

#[test]
fn detect_faces_on_tiny_image_does_not_panic() {
    let image = RgbaImage::from_pixel(1, 1, Rgba([120, 80, 60, 255]));
    let result = detect_faces(&image);
    assert!(result.is_ok(), "1×1 图像不应 panic 或报错: {result:?}");
}
