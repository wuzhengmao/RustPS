use image::{Rgba, RgbaImage};
use rustps::engine::curve::{Curve, apply_curve};
use rustps::engine::levels::{Levels, apply_levels};
use rustps::engine::{
    EditSession, Exposure, FilterPreset, ImageDocument, ImageOperation, WhiteBalance, apply_filter,
};

fn solid_document(width: u32, height: u32, pixel: [u8; 4]) -> ImageDocument {
    ImageDocument::new(
        RgbaImage::from_pixel(width, height, Rgba(pixel)),
        "sample.png",
    )
}

fn color_document() -> ImageDocument {
    let mut image = RgbaImage::new(4, 2);
    image.put_pixel(0, 0, Rgba([40, 80, 120, 255]));
    image.put_pixel(1, 0, Rgba([140, 180, 220, 250]));
    image.put_pixel(2, 0, Rgba([0, 64, 255, 128]));
    image.put_pixel(3, 0, Rgba([200, 30, 90, 0]));
    image.put_pixel(0, 1, Rgba([10, 20, 30, 200]));
    image.put_pixel(1, 1, Rgba([128, 128, 128, 255]));
    image.put_pixel(2, 1, Rgba([250, 240, 230, 64]));
    image.put_pixel(3, 1, Rgba([64, 192, 32, 255]));
    ImageDocument::new(image, "color.png")
}

#[test]
fn session_curve_default_and_no_history() {
    let mut session = EditSession::new(solid_document(2, 2, [128, 128, 128, 255]));
    assert_eq!(session.params().curve, Curve::default());
    assert!(!session.can_undo());
    assert_eq!(session.history().undo_len(), 0);

    session
        .set_curve(Curve::default())
        .expect("默认曲线应合法");
    assert!(!session.can_undo());
    assert_eq!(session.history().undo_len(), 0);
    assert_eq!(session.params().curve, Curve::default());
}

#[test]
fn session_set_curve_changes_render_and_can_undo() {
    let original = color_document();
    let original_raw = original.pixels.as_raw().clone();
    let mut session = EditSession::new(original);

    let curve = Curve {
        shadows: 96.0,
        midtones: 160.0,
        highlights: 200.0,
    };
    session.set_curve(curve).expect("合法曲线");
    assert_eq!(session.params().curve, curve);
    assert!(session.can_undo());
    assert_ne!(session.render().pixels.as_raw(), &original_raw);

    assert!(session.undo());
    assert_eq!(session.params().curve, Curve::default());
    assert_eq!(session.render().pixels.as_raw(), &original_raw);

    assert!(session.redo());
    assert_eq!(session.params().curve, curve);
    assert_ne!(session.render().pixels.as_raw(), &original_raw);

    let undo_len = session.history().undo_len();
    let redo_len = session.history().redo_len();
    let invalid = Curve {
        shadows: 300.0,
        midtones: 128.0,
        highlights: 192.0,
    };
    assert!(session.set_curve(invalid).is_err());
    assert_eq!(session.params().curve, curve);
    assert_eq!(session.history().undo_len(), undo_len);
    assert_eq!(session.history().redo_len(), redo_len);
}

#[test]
fn session_curve_can_be_undone_and_redone() {
    let mut session = EditSession::new(solid_document(1, 1, [100, 150, 200, 255]));
    assert!(!session.undo());
    assert!(!session.redo());

    let a = Curve {
        shadows: 80.0,
        midtones: 150.0,
        highlights: 210.0,
    };
    let b = Curve {
        shadows: 30.0,
        midtones: 200.0,
        highlights: 240.0,
    };
    session.set_curve(a).expect("A 合法");
    session.set_curve(b).expect("B 合法");
    assert_eq!(session.params().curve, b);

    assert!(session.undo());
    assert_eq!(session.params().curve, a);
    assert!(session.undo());
    assert_eq!(session.params().curve, Curve::default());
    assert!(!session.can_undo());

    assert!(session.redo());
    assert_eq!(session.params().curve, a);
    assert!(session.redo());
    assert_eq!(session.params().curve, b);
    assert!(!session.can_redo());
}

#[test]
fn session_curve_applies_after_levels_and_before_filter() {
    let original = color_document();
    let mut session = EditSession::new(original.clone());

    let levels = Levels {
        black_point: 20.0,
        white_point: 230.0,
        gamma: 1.3,
    };
    let curve = Curve {
        shadows: 96.0,
        midtones: 160.0,
        highlights: 200.0,
    };
    let filter = FilterPreset::Sepia;
    session.set_levels(levels).expect("合法色阶");
    session.set_curve(curve).expect("合法曲线");
    session.set_filter(filter).expect("合法滤镜");

    let mut expected = original.clone();
    Exposure::new(0.0)
        .apply(&mut expected)
        .expect("曝光应用");
    WhiteBalance::new(6500.0, 0.0)
        .apply(&mut expected)
        .expect("白平衡应用");
    expected.pixels = apply_levels(&expected.pixels, &levels);
    expected.pixels = apply_curve(&expected.pixels, &curve);
    expected.pixels = apply_filter(&expected.pixels, filter);

    let rendered = session.render();
    assert_eq!(rendered.pixels.as_raw(), expected.pixels.as_raw());

    // 反向验证：若曲线放在色阶之前，结果不同，说明顺序敏感。
    let mut wrong_order = original;
    WhiteBalance::new(6500.0, 0.0)
        .apply(&mut wrong_order)
        .expect("白平衡应用");
    wrong_order.pixels = apply_curve(&wrong_order.pixels, &curve);
    wrong_order.pixels = apply_levels(&wrong_order.pixels, &levels);
    wrong_order.pixels = apply_filter(&wrong_order.pixels, filter);
    assert_ne!(rendered.pixels.as_raw(), wrong_order.pixels.as_raw());
}

#[test]
fn session_curve_persist_through_rotation() {
    let mut session = EditSession::new(color_document());
    let curve = Curve {
        shadows: 96.0,
        midtones: 160.0,
        highlights: 200.0,
    };
    session.set_curve(curve).expect("合法曲线");
    session.set_rotation(90.0).expect("合法旋转");
    assert_eq!(session.params().curve, curve);
    let rendered = session.render();
    assert_eq!(rendered.dimensions(), (2, 4));

    assert!(session.undo());
    assert_eq!(session.params().curve, curve);
    assert_eq!(session.params().rotation_degrees, 0.0);
    let restored = session.render();
    assert_eq!(restored.dimensions(), (4, 2));
}
