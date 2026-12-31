use image::{Rgba, RgbaImage};
use rustps::engine::{EditParams, EditSession, ImageDocument, SkinBeauty, describe_change};

fn solid_document(pixel: [u8; 4]) -> ImageDocument {
    ImageDocument::new(
        RgbaImage::from_pixel(4, 4, Rgba([pixel[0], pixel[1], pixel[2], pixel[3]])),
        "sample.png",
    )
}

#[test]
fn session_set_beauty_validates_params() {
    let mut session = EditSession::new(solid_document([210, 160, 140, 255]));
    let out_of_range = SkinBeauty {
        smooth: 1.5,
        ..SkinBeauty::default()
    };
    assert!(session.set_beauty(out_of_range).is_err());
    assert_eq!(session.params().beauty, SkinBeauty::default());

    let bad_tone = SkinBeauty {
        tone: -2.0,
        ..SkinBeauty::default()
    };
    assert!(session.set_beauty(bad_tone).is_err());
    assert_eq!(session.params().beauty, SkinBeauty::default());

    let non_finite = SkinBeauty {
        whiten: f32::NAN,
        ..SkinBeauty::default()
    };
    assert!(session.set_beauty(non_finite).is_err());
    assert_eq!(session.params().beauty, SkinBeauty::default());
    assert_eq!(session.history().undo_len(), 0);
    assert!(!session.can_undo());
}

#[test]
fn session_set_beauty_records_history() {
    let mut session = EditSession::new(solid_document([210, 160, 140, 255]));
    let before_len = session.history().undo_len();
    let beauty = SkinBeauty::preset();
    session.set_beauty(beauty).expect("合法美颜参数");
    assert_eq!(session.history().undo_len(), before_len + 1);
    assert!(session.can_undo());
    assert_eq!(session.params().beauty, beauty);
}

#[test]
fn session_set_beauty_same_value_skips_history() {
    let mut session = EditSession::new(solid_document([210, 160, 140, 255]));
    session
        .set_beauty(SkinBeauty::default())
        .expect("默认美颜合法");
    assert_eq!(session.history().undo_len(), 0);

    let beauty = SkinBeauty::preset();
    session.set_beauty(beauty).expect("设置美颜");
    assert_eq!(session.history().undo_len(), 1);
    session.set_beauty(beauty).expect("相同美颜");
    assert_eq!(session.history().undo_len(), 1);
    assert!(!session.can_redo());
}

#[test]
fn session_beauty_undo_redo_restores_params() {
    let mut session = EditSession::new(solid_document([210, 160, 140, 255]));
    let beauty = SkinBeauty::preset();
    session.set_beauty(beauty).expect("设置美颜");
    assert_eq!(session.params().beauty, beauty);

    assert!(session.undo());
    assert_eq!(session.params().beauty, SkinBeauty::default());
    assert!(session.can_redo());

    assert!(session.redo());
    assert_eq!(session.params().beauty, beauty);
    assert!(!session.can_redo());
}

#[test]
fn session_render_applies_beauty() {
    let document = solid_document([210, 160, 140, 255]);
    let mut session = EditSession::new(document);
    let original = session.render();
    assert_eq!(original.pixels.get_pixel(0, 0).0, [210, 160, 140, 255]);

    let beauty = SkinBeauty {
        tone: 1.0,
        ..SkinBeauty::default()
    };
    session.set_beauty(beauty).expect("设置肤色");
    let rendered = session.render();
    assert_eq!(rendered.dimensions(), (4, 4));
    let base_warmth = 210 - 140;
    for pixel in rendered.pixels.pixels() {
        assert_eq!(pixel.0[3], 255, "alpha 应保持不变");
        assert!(
            pixel.0[0] as i32 - pixel.0[2] as i32 > base_warmth + 4,
            "肤色 +1 应更暖：{:?}",
            pixel.0
        );
    }
}

#[test]
fn describe_change_labels_beauty() {
    let default = EditParams::default();
    let with_beauty = EditParams {
        beauty: SkinBeauty::preset(),
        ..EditParams::default()
    };
    let label = describe_change(&default, &with_beauty);
    assert!(label.contains("美颜"), "unexpected label: {label}");
    assert_eq!(label, "美颜");
    assert_eq!(describe_change(&with_beauty, &default), "美颜");
    assert_eq!(describe_change(&with_beauty, &with_beauty), "");
}
