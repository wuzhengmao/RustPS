use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use image::{Rgba, RgbaImage};
use rustps::batch::{
    BatchSource, DEFAULT_SUFFIX, collect_batch_inputs, normalize_suffix, output_file_name, run_batch,
};
use rustps::engine::{Crop, EditParams, EditSession, ImageDocument, RecipeId, save_rgba};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-batch-{}-{tag}-{id}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn write_png(path: &Path, pixel: [u8; 4]) {
    let image = RgbaImage::from_pixel(4, 4, Rgba(pixel));
    save_rgba(&image, path).expect("write png");
}

#[test]
fn batch_normalize_suffix_handles_empty_and_invalid() {
    assert_eq!(normalize_suffix(""), DEFAULT_SUFFIX);
    assert_eq!(normalize_suffix("   "), DEFAULT_SUFFIX);
    assert_eq!(normalize_suffix(" . "), DEFAULT_SUFFIX);
    assert_eq!(normalize_suffix("_out"), "_out");
    assert_eq!(normalize_suffix("a/b:c"), "a_b_c");
    assert_eq!(normalize_suffix("tail..."), "tail");
    let long = "x".repeat(40);
    assert_eq!(normalize_suffix(&long).chars().count(), 32);
}

#[test]
fn batch_output_file_name_preserves_extension() {
    assert_eq!(
        output_file_name(Path::new("/tmp/IMG_0001.JPG"), "_edited"),
        "IMG_0001_edited.JPG"
    );
    assert_eq!(output_file_name(Path::new("photo"), "_edited"), "photo_edited.png");
    assert_eq!(output_file_name(Path::new("a.png"), "  "), "a_edited.png");
    // 规范化后的后缀原样拼接在主干后：`/` 变为 `_`，不自动补分隔符。
    assert_eq!(output_file_name(Path::new("a.png"), "x/y"), "ax_y.png");
}

#[test]
fn batch_collect_inputs_filters_and_sorts() {
    let dir = TempDir::new("collect");
    let input = dir.path().join("in");
    std::fs::create_dir_all(&input).expect("create input dir");
    write_png(&input.join("b.png"), [200, 100, 50, 255]);
    std::fs::write(input.join("a.jpg"), b"jpg").expect("write jpg placeholder");
    write_png(&input.join("C.PNG"), [200, 100, 50, 255]);
    std::fs::write(input.join("note.txt"), b"hello").expect("write txt");
    let sub = input.join("sub");
    std::fs::create_dir_all(&sub).expect("create sub dir");
    write_png(&sub.join("c.png"), [200, 100, 50, 255]);

    let collected = collect_batch_inputs(&input);
    let names: Vec<String> = collected
        .iter()
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, vec!["a.jpg", "b.png", "C.PNG"]);
}

#[test]
fn batch_collect_inputs_missing_dir_is_empty() {
    let dir = TempDir::new("missing");
    assert!(collect_batch_inputs(&dir.path().join("nope")).is_empty());
}

#[test]
fn batch_run_applies_params_to_all_images() {
    let dir = TempDir::new("apply");
    let input = dir.path().join("in");
    let output = dir.path().join("out");
    std::fs::create_dir_all(&input).expect("create input dir");
    write_png(&input.join("a.png"), [200, 100, 50, 255]);
    write_png(&input.join("b.png"), [60, 80, 100, 255]);
    let inputs = collect_batch_inputs(&input);
    assert_eq!(inputs.len(), 2);

    let mut params = EditParams::default();
    params.exposure_ev = 1.0;
    let progress = RefCell::new(Vec::new());
    let report = run_batch(
        &inputs,
        &output,
        "_edited",
        &params,
        |done, total| progress.borrow_mut().push((done, total)),
        || false,
    );

    assert_eq!(report.total, 2);
    assert_eq!(report.items.len(), 2);
    assert_eq!(report.succeeded(), 2);
    assert_eq!(report.failed(), 0);
    assert!(!report.canceled);
    assert!(report.error.is_none());
    assert_eq!(progress.into_inner(), vec![(1, 2), (2, 2)]);

    let out_a = output.join("a_edited.png");
    assert!(out_a.is_file(), "应生成 {out_a:?}");
    assert!(output.join("b_edited.png").is_file());
    let mut session = EditSession::new(ImageDocument::open(&inputs[0]).expect("open input"));
    session.restore_params(params).expect("apply params");
    let expected = session.render();
    let rendered = image::open(&out_a).expect("open output").to_rgba8();
    assert_eq!(rendered.as_raw(), expected.pixels.as_raw());
    assert_ne!(rendered.get_pixel(0, 0).0, [200, 100, 50, 255]);
}

#[test]
fn batch_run_collects_item_errors() {
    let dir = TempDir::new("errors");
    let input = dir.path().join("in");
    let output = dir.path().join("out");
    std::fs::create_dir_all(&input).expect("create input dir");
    write_png(&input.join("good.png"), [200, 100, 50, 255]);
    std::fs::write(input.join("bad.png"), b"not an image").expect("write corrupt");

    let inputs = collect_batch_inputs(&input);
    let report = run_batch(&inputs, &output, "_edited", &EditParams::default(), |_, _| {}, || {
        false
    });
    assert_eq!(report.total, 2);
    assert_eq!(report.succeeded(), 1);
    assert_eq!(report.failed(), 1);
    let failed = report.items.iter().find(|item| !item.ok).expect("failed item");
    assert!(failed.error.as_deref().unwrap_or("").contains("打开失败"));
    assert!(failed.output.is_none());
    assert!(output.join("good_edited.png").is_file());
    assert!(!output.join("bad_edited.png").exists());
}

#[test]
fn batch_run_reports_invalid_params_per_item() {
    let dir = TempDir::new("invalid-params");
    let input = dir.path().join("in");
    let output = dir.path().join("out");
    std::fs::create_dir_all(&input).expect("create input dir");
    write_png(&input.join("a.png"), [200, 100, 50, 255]);
    let inputs = collect_batch_inputs(&input);
    let mut params = EditParams::default();
    params.crop = Some(Crop {
        x: 0,
        y: 0,
        width: 50,
        height: 50,
    });
    let report = run_batch(&inputs, &output, "_edited", &params, |_, _| {}, || false);
    assert_eq!(report.failed(), 1);
    let failed = &report.items[0];
    assert!(failed.error.as_deref().unwrap_or("").contains("参数不适用"));
    assert!(!output.join("a_edited.png").exists());
}

#[test]
fn batch_run_stops_when_canceled() {
    let dir = TempDir::new("cancel");
    let input = dir.path().join("in");
    let output = dir.path().join("out");
    std::fs::create_dir_all(&input).expect("create input dir");
    write_png(&input.join("a.png"), [200, 100, 50, 255]);
    write_png(&input.join("b.png"), [60, 80, 100, 255]);
    let inputs = collect_batch_inputs(&input);

    let calls = Cell::new(0);
    let report = run_batch(
        &inputs,
        &output,
        "_edited",
        &EditParams::default(),
        |_, _| {},
        || {
            let seen = calls.get();
            calls.set(seen + 1);
            seen >= 1
        },
    );
    assert!(report.canceled);
    assert_eq!(report.total, 2);
    assert_eq!(report.items.len(), 1);
    assert!(output.join("a_edited.png").is_file());
    assert!(!output.join("b_edited.png").exists());
}

#[test]
fn batch_run_output_dir_creation_failure_reports_error() {
    let dir = TempDir::new("blocked");
    let input = dir.path().join("in");
    std::fs::create_dir_all(&input).expect("create input dir");
    write_png(&input.join("a.png"), [200, 100, 50, 255]);
    let blocked = dir.path().join("blocked");
    std::fs::write(&blocked, b"file").expect("write blocking file");
    let inputs = collect_batch_inputs(&input);
    let report = run_batch(&inputs, &blocked, "_edited", &EditParams::default(), |_, _| {}, || {
        false
    });
    assert!(report.items.is_empty());
    assert!(
        report
            .error
            .as_deref()
            .unwrap_or("")
            .contains("无法创建输出目录")
    );
    assert_eq!(report.succeeded(), 0);
    assert_eq!(report.failed(), 0);
}

#[test]
fn batch_source_resolves_current_and_recipe_params() {
    let mut current = EditParams::default();
    current.exposure_ev = 0.7;
    current.beauty.smooth = 0.3;
    assert_eq!(BatchSource::Current.params(current), current);

    let recipe = RecipeId::Natural.recipe();
    let params = BatchSource::Recipe(RecipeId::Natural).params(current);
    assert_eq!(params.beauty, recipe.beauty);
    assert_eq!(params.face_shape, recipe.face_shape);
    assert_eq!(params.body, recipe.body);
    assert_eq!(params.makeup, recipe.makeup);
    assert_eq!(params.background_blur, recipe.background_blur);
    assert_eq!(params.exposure_ev, 0.0);

    assert_eq!(BatchSource::Current.id(), "current");
    assert_eq!(BatchSource::Recipe(RecipeId::Natural).id(), "recipe-natural");
    assert_eq!(BatchSource::Current.label(), "当前编辑参数");
    assert_eq!(BatchSource::Recipe(RecipeId::Sweet).label(), "配方：甜美");
}
