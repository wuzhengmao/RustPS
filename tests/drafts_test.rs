use std::path::PathBuf;

use image::{Rgba, RgbaImage};
use rustps::chat_sessions::{SessionMessage, SessionRole};
use rustps::drafts::{
    Draft, DraftStore, draft_title, load_from, save_to,
};
use rustps::engine::{
    BackgroundBlur, BodyShape, Crop, Curve, Cutout, Detail, EditParams, EditSession, EraseRegion,
    FaceShape, FilterPreset, ImageDocument, Levels, Makeup, MeshWarp, RegionLayer, RegionShape,
    SkinBeauty, ToneMapping,
};

fn sample_draft(id: &str, updated_at: u64) -> Draft {
    Draft {
        id: id.to_string(),
        title: "sample".to_string(),
        image_path: "/tmp/sample.png".to_string(),
        updated_at,
        ..Draft::default()
    }
}

fn temp_file(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "rustps-drafts-test-{}-{tag}-{}.json",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0)
    ))
}

#[test]
fn draft_store_upsert_and_get() {
    let mut store = DraftStore::default();
    store.upsert(sample_draft("draft-1", 10));
    assert_eq!(store.get("draft-1").map(|draft| draft.updated_at), Some(10));
    assert_eq!(store.drafts.len(), 1);

    let mut updated = sample_draft("draft-1", 20);
    updated.title = "更新后的标题".to_string();
    store.upsert(updated);
    assert_eq!(store.drafts.len(), 1);
    assert_eq!(
        store.get("draft-1").map(|draft| draft.title.as_str()),
        Some("更新后的标题")
    );

    store.upsert(sample_draft("draft-2", 30));
    assert_eq!(store.drafts.len(), 2);
    assert!(store.get("draft-2").is_some());
    assert!(store.get("missing").is_none());
}

#[test]
fn draft_store_remove() {
    let mut store = DraftStore::default();
    store.upsert(sample_draft("draft-1", 10));
    store.upsert(sample_draft("draft-2", 20));
    assert!(store.remove("draft-1"));
    assert!(store.get("draft-1").is_none());
    assert_eq!(store.drafts.len(), 1);
    assert!(!store.remove("draft-1"));
    assert!(!store.remove("missing"));
}

#[test]
fn draft_store_sorted_by_updated_desc() {
    let mut store = DraftStore::default();
    store.upsert(sample_draft("a", 10));
    store.upsert(sample_draft("b", 30));
    store.upsert(sample_draft("c", 20));
    store.upsert(sample_draft("d", 30));
    let ids: Vec<&str> = store.sorted().into_iter().map(|draft| draft.id.as_str()).collect();
    assert_eq!(ids, vec!["b", "d", "c", "a"]);
}

#[test]
fn draft_next_id_increments() {
    let mut store = DraftStore::default();
    assert_eq!(store.next_id(), "draft-1");

    store.upsert(sample_draft("draft-1", 1));
    assert_eq!(store.next_id(), "draft-2");

    store.upsert(sample_draft("draft-3", 2));
    store.upsert(sample_draft("other", 3));
    assert_eq!(store.next_id(), "draft-4");
}

#[test]
fn draft_store_save_and_load_roundtrip() {
    let path = temp_file("roundtrip");
    let mut store = DraftStore::default();
    let mut draft = sample_draft("draft-1", 1234);
    draft.title = "人像".to_string();
    draft.messages.push(SessionMessage {
        role: SessionRole::User,
        content: "把照片调亮一点".to_string(),
        steps: Vec::new(),
    });
    draft.params = EditParams {
        exposure_ev: 0.5,
        beauty: SkinBeauty::preset(),
        ..EditParams::default()
    };
    store.upsert(draft);

    save_to(&path, &store).expect("保存草稿应成功");
    let loaded = load_from(&path);
    assert_eq!(loaded, store);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn draft_store_load_corrupt_returns_default() {
    let missing = temp_file("missing");
    assert_eq!(load_from(&missing), DraftStore::default());

    let corrupt = temp_file("corrupt");
    std::fs::write(&corrupt, "{not valid json").expect("写坏文件");
    assert_eq!(load_from(&corrupt), DraftStore::default());

    let wrong_shape = temp_file("wrong-shape");
    std::fs::write(&wrong_shape, "{\"drafts\": 5}").expect("写错误结构");
    assert_eq!(load_from(&wrong_shape), DraftStore::default());

    let _ = std::fs::remove_file(&corrupt);
    let _ = std::fs::remove_file(&wrong_shape);
}

#[test]
fn draft_title_uses_file_stem() {
    assert_eq!(draft_title("/tmp/photos/portrait.jpg"), "portrait");
    assert_eq!(draft_title("C:\\Users\\demo\\photo.final.png"), "photo.final");
    assert_eq!(draft_title("plain"), "plain");
    assert_eq!(draft_title(""), "草稿");
    assert_eq!(draft_title("/tmp/"), "草稿");
}

#[test]
fn draft_params_serde_roundtrip() {
    let mut regions = [RegionLayer::default(); 4];
    regions[0] = RegionLayer {
        enabled: true,
        shape: RegionShape::Ellipse,
        x: 1,
        y: 2,
        width: 3,
        height: 4,
        feather: 5.0,
        exposure_ev: 0.5,
        temperature_k: 6600.0,
        tint: 0.1,
        invert: true,
    };
    let params = EditParams {
        exposure_ev: 1.5,
        rotation_degrees: 90.0,
        crop: Some(Crop::new(1, 2, 3, 4)),
        temperature_k: 7200.0,
        tint: 0.25,
        filter: FilterPreset::Warm,
        levels: Levels {
            black_point: 10.0,
            white_point: 240.0,
            gamma: 1.2,
        },
        curve: Curve {
            shadows: 70.0,
            midtones: 130.0,
            highlights: 200.0,
        },
        detail: Detail {
            sharpen_amount: 0.5,
            denoise_strength: 0.2,
        },
        cutout: Cutout {
            enabled: true,
            tolerance: 25.0,
            feather: 2.0,
        },
        erase: Some(EraseRegion::new(2, 3, 4, 5)),
        tone: ToneMapping {
            shadows: 0.1,
            highlights: -0.1,
        },
        regions,
        beauty: SkinBeauty {
            smooth: 0.4,
            whiten: 0.3,
            tone: 0.1,
            blemish: 0.2,
            dark_circles: 0.15,
            nasolabial: 0.1,
            neck_lines: 0.05,
            even_tone: 0.1,
            oil_control: 0.05,
        },
        face_shape: FaceShape {
            slim_face: 0.3,
            big_eyes: 0.2,
            slim_nose: 0.1,
            chin: -0.2,
            cheekbones: 0.15,
            philtrum: -0.1,
            jawline: 0.25,
            brows: -0.05,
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
        },
        body: BodyShape {
            slim_body: 0.25,
            slim_waist: 0.15,
            slim_legs: 0.1,
            long_legs: 0.2,
            neck: 0.0,
            shoulders: 0.0,
            trapezius: 0.0,
            arms: 0.0,
        },
        makeup: Makeup {
            lipstick: 0.4,
            blush: 0.3,
            eyeshadow: 0.25,
            contour: 0.2,
            highlight: 0.15,
            double_eyelid: 0.12,
            brows: 0.18,
            nose_shadow: 0.1,
            hairline_shadow: 0.08,
            contacts: 0.22,
        },
        background_blur: BackgroundBlur { strength: 0.5 },
        mesh_warp: MeshWarp::default(),
    };
    let json = serde_json::to_string(&params).expect("EditParams 应可序列化");
    let restored: EditParams = serde_json::from_str(&json).expect("EditParams 应可反序列化");
    assert_eq!(restored, params);

    let draft = Draft {
        id: "draft-9".to_string(),
        title: "参数往返".to_string(),
        image_path: "/tmp/a.png".to_string(),
        params,
        messages: Vec::new(),
        updated_at: 99,
    };
    let draft_json = serde_json::to_string(&draft).expect("Draft 应可序列化");
    let draft_restored: Draft = serde_json::from_str(&draft_json).expect("Draft 应可反序列化");
    assert_eq!(draft_restored, draft);
}

#[test]
fn session_restore_params_applies_and_clears_history() {
    let document = ImageDocument::new(
        RgbaImage::from_pixel(8, 8, Rgba([210, 160, 140, 255])),
        "sample.png",
    );
    let mut session = EditSession::new(document);
    session.set_exposure(1.0).expect("设置曝光");
    assert!(session.can_undo());

    session.begin_interaction();
    let params = EditParams {
        exposure_ev: 2.0,
        crop: Some(Crop::new(1, 1, 4, 4)),
        beauty: SkinBeauty::preset(),
        ..EditParams::default()
    };
    session
        .restore_params(params)
        .expect("合法参数应恢复成功");
    assert_eq!(session.params(), params);
    assert!(!session.can_undo());
    assert!(!session.can_redo());
    assert_eq!(session.history().undo_len(), 0);
    assert_eq!(session.history().redo_len(), 0);

    session.end_interaction();
    assert_eq!(session.history().undo_len(), 0, "交互状态应已清空");
}

#[test]
fn session_restore_params_rejects_invalid() {
    let document = ImageDocument::new(
        RgbaImage::from_pixel(4, 4, Rgba([210, 160, 140, 255])),
        "sample.png",
    );
    let mut session = EditSession::new(document);
    session.set_exposure(1.0).expect("设置曝光");
    let before_params = session.params();
    let before_undo = session.history().undo_len();

    let mut bad_regions = [RegionLayer::default(); 4];
    bad_regions[0] = RegionLayer {
        enabled: true,
        width: 9,
        height: 9,
        ..RegionLayer::default()
    };
    let invalid_cases = [
        EditParams {
            exposure_ev: 9.0,
            ..EditParams::default()
        },
        EditParams {
            temperature_k: 100.0,
            ..EditParams::default()
        },
        EditParams {
            levels: Levels {
                black_point: 255.0,
                white_point: 255.0,
                gamma: 1.0,
            },
            ..EditParams::default()
        },
        EditParams {
            curve: Curve {
                shadows: -1.0,
                ..Curve::default()
            },
            ..EditParams::default()
        },
        EditParams {
            detail: Detail {
                sharpen_amount: 9.0,
                denoise_strength: 0.0,
            },
            ..EditParams::default()
        },
        EditParams {
            cutout: Cutout {
                enabled: true,
                tolerance: 999.0,
                feather: 0.0,
            },
            ..EditParams::default()
        },
        EditParams {
            tone: ToneMapping {
                shadows: 2.0,
                highlights: 0.0,
            },
            ..EditParams::default()
        },
        EditParams {
            regions: bad_regions,
            ..EditParams::default()
        },
        EditParams {
            beauty: SkinBeauty {
                smooth: 1.5,
                ..SkinBeauty::default()
            },
            ..EditParams::default()
        },
        EditParams {
            face_shape: FaceShape {
                slim_face: 2.0,
                ..FaceShape::default()
            },
            ..EditParams::default()
        },
        EditParams {
            erase: Some(EraseRegion::new(3, 3, 4, 4)),
            ..EditParams::default()
        },
        EditParams {
            crop: Some(Crop::new(3, 3, 4, 4)),
            ..EditParams::default()
        },
    ];
    for params in invalid_cases {
        assert!(
            session.restore_params(params).is_err(),
            "非法参数应被拒绝：{params:?}"
        );
        assert_eq!(session.params(), before_params, "失败时不得修改参数");
        assert_eq!(
            session.history().undo_len(),
            before_undo,
            "失败时不得修改历史"
        );
    }
}
