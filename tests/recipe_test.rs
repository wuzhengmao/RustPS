use image::{Rgba, RgbaImage};
use rustps::engine::{
    BackgroundBlur, BodyShape, EditParams, EditSession, FaceShape, ImageDocument, Makeup, Recipe,
    RecipeId, SkinBeauty,
};

fn solid_document(pixel: [u8; 4]) -> ImageDocument {
    ImageDocument::new(
        RgbaImage::from_pixel(4, 4, Rgba([pixel[0], pixel[1], pixel[2], pixel[3]])),
        "sample.png",
    )
}

fn default_session() -> EditSession {
    EditSession::new(solid_document([210, 160, 140, 255]))
}

fn refined_recipe() -> Recipe {
    RecipeId::Refined.recipe()
}

#[test]
fn recipe_ids_and_labels_match_design() {
    assert_eq!(RecipeId::ALL.len(), 8);
    let ids: Vec<&str> = RecipeId::ALL.iter().map(|recipe| recipe.id()).collect();
    assert_eq!(
        ids,
        vec![
            "natural", "refined", "sweet", "contour", "studio", "fresh", "retro", "cool"
        ]
    );
    let labels: Vec<&str> = RecipeId::ALL.iter().map(|recipe| recipe.label()).collect();
    assert_eq!(
        labels,
        vec!["自然", "精致", "甜美", "立体", "影棚", "清新", "复古", "冷艳"]
    );
    for recipe in RecipeId::ALL {
        assert_eq!(RecipeId::from_id(recipe.id()), Some(*recipe));
    }
    assert_eq!(RecipeId::from_id("unknown"), None);
    assert_eq!(RecipeId::from_id(""), None);
}

#[test]
fn recipe_builtin_values_within_range() {
    for id in RecipeId::ALL {
        let recipe = id.recipe();
        assert!(
            !recipe.is_identity(),
            "内置配方 {} 不应是恒等参数",
            id.id()
        );
        assert!(
            recipe.validate().is_ok(),
            "内置配方 {} 应通过校验：{:?}",
            id.id(),
            recipe.validate()
        );
        let values = [
            recipe.beauty.smooth,
            recipe.beauty.whiten,
            recipe.beauty.blemish,
            recipe.face_shape.slim_face,
            recipe.face_shape.big_eyes,
            recipe.face_shape.slim_nose,
            recipe.face_shape.chin,
            recipe.body.slim_body,
            recipe.body.slim_waist,
            recipe.body.slim_legs,
            recipe.body.long_legs,
            recipe.makeup.lipstick,
            recipe.makeup.blush,
            recipe.makeup.eyeshadow,
            recipe.makeup.contour,
            recipe.makeup.highlight,
            recipe.background_blur.strength,
        ];
        for value in values {
            assert!(
                (0.0..=1.0).contains(&value),
                "配方 {} 的参数 {value} 超出 [0, 1]",
                id.id()
            );
        }
        assert!(
            (-1.0..=1.0).contains(&recipe.beauty.tone),
            "配方 {} 的肤色 {} 超出 [-1, 1]",
            id.id(),
            recipe.beauty.tone
        );
    }
}

#[test]
fn recipe_apply_sets_all_portrait_params() {
    let mut session = default_session();
    session
        .apply_recipe(&refined_recipe())
        .expect("合法配方应可套用");
    let params = session.params();
    assert_eq!(
        params.beauty,
        SkinBeauty {
            smooth: 0.50,
            whiten: 0.30,
            tone: 0.10,
            blemish: 0.40,
            dark_circles: 0.0,
            nasolabial: 0.0,
            neck_lines: 0.0,
            even_tone: 0.0,
            oil_control: 0.0,
        }
    );
    assert_eq!(
        params.face_shape,
        FaceShape {
            slim_face: 0.35,
            big_eyes: 0.30,
            slim_nose: 0.20,
            chin: 0.10,
            cheekbones: 0.0,
            philtrum: 0.0,
            jawline: 0.0,
            brows: 0.0,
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
        }
    );
    assert_eq!(
        params.body,
        BodyShape {
            slim_body: 0.25,
            slim_waist: 0.30,
            slim_legs: 0.20,
            long_legs: 0.15,
            neck: 0.0,
            shoulders: 0.0,
            trapezius: 0.0,
            arms: 0.0,
        }
    );
    assert_eq!(
        params.makeup,
        Makeup {
            lipstick: 0.40,
            blush: 0.30,
            eyeshadow: 0.25,
            contour: 0.25,
            highlight: 0.25,
            double_eyelid: 0.0,
            brows: 0.0,
            nose_shadow: 0.0,
            hairline_shadow: 0.0,
            contacts: 0.0,
        }
    );
    assert_eq!(params.background_blur, BackgroundBlur { strength: 0.35 });

    // 其余参数不受影响，仍为默认值。
    let defaults = EditParams::default();
    assert_eq!(params.exposure_ev, defaults.exposure_ev);
    assert_eq!(params.rotation_degrees, defaults.rotation_degrees);
    assert_eq!(params.crop, defaults.crop);
    assert_eq!(params.temperature_k, defaults.temperature_k);
    assert_eq!(params.tint, defaults.tint);
    assert_eq!(params.filter, defaults.filter);
    assert_eq!(params.levels, defaults.levels);
    assert_eq!(params.curve, defaults.curve);
    assert_eq!(params.detail, defaults.detail);
    assert_eq!(params.cutout, defaults.cutout);
    assert_eq!(params.erase, defaults.erase);
    assert_eq!(params.tone, defaults.tone);
    assert_eq!(params.regions, defaults.regions);
}

#[test]
fn recipe_apply_records_single_history_entry() {
    let mut session = default_session();
    session.apply_recipe(&refined_recipe()).expect("套用配方");
    assert_eq!(session.history().undo_len(), 1);
    let entries = session.history_entries();
    let latest = entries.last().expect("应有历史条目");
    assert_eq!(latest.label, "美颜、脸型、美体、妆容、背景虚化");
}

#[test]
fn recipe_apply_same_recipe_skips_history() {
    let mut session = default_session();
    session.apply_recipe(&refined_recipe()).expect("首次套用");
    assert_eq!(session.history().undo_len(), 1);
    session
        .apply_recipe(&refined_recipe())
        .expect("重复套用相同配方");
    assert_eq!(session.history().undo_len(), 1);
    assert_eq!(session.params().beauty.smooth, 0.50);
}

#[test]
fn recipe_undo_redo_restores_params() {
    let mut session = default_session();
    let before = session.params();
    session.apply_recipe(&refined_recipe()).expect("套用配方");
    assert!(session.undo(), "应可撤销");
    assert_eq!(session.params(), before);
    assert!(session.redo(), "应可重做");
    assert_eq!(session.params().beauty.smooth, 0.50);
    assert_eq!(session.params().makeup.lipstick, 0.40);
    assert_eq!(session.params().background_blur.strength, 0.35);
}

#[test]
fn recipe_apply_rejects_invalid_recipe_params() {
    let mut session = default_session();
    let before = session.params();

    let invalid_beauty = Recipe {
        beauty: SkinBeauty {
            smooth: 1.5,
            ..SkinBeauty::default()
        },
        ..Recipe::default()
    };
    let error = session
        .apply_recipe(&invalid_beauty)
        .expect_err("非法磨皮应被拒绝");
    assert!(error.contains("磨皮强度"), "unexpected error: {error}");
    assert_eq!(session.params(), before);
    assert_eq!(session.history().undo_len(), 0);

    let invalid_makeup = Recipe {
        makeup: Makeup {
            highlight: 1.2,
            ..Makeup::default()
        },
        ..Recipe::default()
    };
    let error = session
        .apply_recipe(&invalid_makeup)
        .expect_err("非法高光应被拒绝");
    assert!(error.contains("高光强度"), "unexpected error: {error}");
    assert_eq!(session.params(), before);
    assert_eq!(session.history().undo_len(), 0);
}

#[test]
fn recipe_default_is_identity() {
    let recipe = Recipe::default();
    assert!(recipe.is_identity());
    assert!(recipe.validate().is_ok());

    let mut session = default_session();
    session
        .apply_recipe(&recipe)
        .expect("默认配方应可套用且无变化");
    assert_eq!(session.history().undo_len(), 0);
    assert_eq!(session.params().beauty, SkinBeauty::default());
    assert_eq!(session.params().face_shape, FaceShape::default());
    assert_eq!(session.params().body, BodyShape::default());
    assert_eq!(session.params().makeup, Makeup::default());
    assert_eq!(session.params().background_blur, BackgroundBlur::default());
}
