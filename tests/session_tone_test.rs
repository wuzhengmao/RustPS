use image::{Rgba, RgbaImage};
use rustps::engine::{EditParams, EditSession, ImageDocument, ToneMapping, describe_change};

fn solid_document(pixel: [u8; 4]) -> ImageDocument {
    ImageDocument::new(
        RgbaImage::from_pixel(4, 4, Rgba([pixel[0], pixel[1], pixel[2], pixel[3]])),
        "sample.png",
    )
}

#[test]
fn session_set_tone_mapping_validates_params() {
    let mut session = EditSession::new(solid_document([30, 30, 30, 255]));
    let out_of_range = ToneMapping {
        shadows: 1.5,
        highlights: 0.0,
    };
    assert!(session.set_tone_mapping(out_of_range).is_err());
    assert_eq!(session.params().tone, ToneMapping::default());

    let bad_highlights = ToneMapping {
        shadows: 0.0,
        highlights: -2.0,
    };
    assert!(session.set_tone_mapping(bad_highlights).is_err());
    assert_eq!(session.params().tone, ToneMapping::default());

    let non_finite = ToneMapping {
        shadows: f32::NAN,
        highlights: 0.0,
    };
    assert!(session.set_tone_mapping(non_finite).is_err());
    assert_eq!(session.params().tone, ToneMapping::default());
    assert_eq!(session.history().undo_len(), 0);
    assert!(!session.can_undo());
}

#[test]
fn session_set_tone_mapping_records_history() {
    let mut session = EditSession::new(solid_document([30, 30, 30, 255]));
    let before_len = session.history().undo_len();
    let tone = ToneMapping::new(0.5, -0.5).expect("合法影调");
    session.set_tone_mapping(tone).expect("设置影调");
    assert_eq!(session.history().undo_len(), before_len + 1);
    assert!(session.can_undo());
    assert_eq!(session.params().tone, tone);
}

#[test]
fn session_set_tone_mapping_same_value_skips_history() {
    let mut session = EditSession::new(solid_document([30, 30, 30, 255]));
    session
        .set_tone_mapping(ToneMapping::default())
        .expect("默认影调合法");
    assert_eq!(session.history().undo_len(), 0);

    let tone = ToneMapping::new(0.5, -0.5).expect("合法影调");
    session.set_tone_mapping(tone).expect("设置影调");
    assert_eq!(session.history().undo_len(), 1);
    session.set_tone_mapping(tone).expect("相同影调");
    assert_eq!(session.history().undo_len(), 1);
    assert!(!session.can_redo());
}

#[test]
fn session_tone_undo_redo() {
    let mut session = EditSession::new(solid_document([30, 30, 30, 255]));
    let tone = ToneMapping::new(0.5, -0.5).expect("合法影调");
    session.set_tone_mapping(tone).expect("设置影调");

    assert!(session.undo());
    assert_eq!(session.params().tone, ToneMapping::default());

    assert!(session.redo());
    assert_eq!(session.params().tone, tone);
    assert_eq!(session.params().tone.shadows, 0.5);
    assert_eq!(session.params().tone.highlights, -0.5);
}

#[test]
fn session_render_applies_tone_mapping() {
    let mut session = EditSession::new(solid_document([30, 30, 30, 255]));
    let original = session.render();
    assert_eq!(original.pixels.get_pixel(0, 0)[0], 30);

    let tone = ToneMapping {
        shadows: 1.0,
        highlights: 0.0,
    };
    session.set_tone_mapping(tone).expect("设置影调");
    let rendered = session.render();
    assert_eq!(rendered.dimensions(), (4, 4));
    assert!(
        rendered.pixels.get_pixel(0, 0)[0] > 30,
        "阴影提亮后暗像素应更亮"
    );
}

#[test]
fn describe_change_labels_tone() {
    let default = EditParams::default();
    let with_tone = EditParams {
        tone: ToneMapping::new(0.5, -0.5).expect("合法影调"),
        ..EditParams::default()
    };
    let label = describe_change(&default, &with_tone);
    assert!(label.contains("影调"), "unexpected label: {label}");
    assert_eq!(label, "影调");
    assert_eq!(describe_change(&with_tone, &default), "影调");
    assert_eq!(describe_change(&default, &default), "");
}
