use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use image::{ColorType, RgbaImage};
use rustps::engine::save_rgba;
use rustps::ui::save::{save_dialog_defaults, suggested_save_name};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-save-helpers-{}-{tag}-{id}",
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

#[test]
fn suggested_save_name_replaces_extension_with_png() {
    assert_eq!(suggested_save_name("photo.jpg"), "photo-edited.png");
    assert_eq!(suggested_save_name("photo"), "photo-edited.png");
    assert_eq!(suggested_save_name("a.b.png"), "a.b-edited.png");
    assert_eq!(suggested_save_name(".hidden"), ".hidden-edited.png");
}

#[test]
fn save_dialog_defaults_use_original_parent_and_suggested_name() {
    assert_eq!(
        save_dialog_defaults(
            Some(Path::new("/tmp/photos/photo.jpg")),
            Path::new("/fallback")
        ),
        (PathBuf::from("/tmp/photos"), "photo-edited.png".to_string())
    );
    assert_eq!(
        save_dialog_defaults(None, Path::new("/fallback")),
        (PathBuf::from("/fallback"), "image-edited.png".to_string())
    );
}

#[test]
fn save_rgba_writes_png_and_jpeg() {
    let dir = TempDir::new("rgba");
    let mut pixels = RgbaImage::new(2, 2);
    for (x, y, pixel) in pixels.enumerate_pixels_mut() {
        *pixel = image::Rgba([(x * 80) as u8, (y * 120) as u8, 200, 128]);
    }

    let png_path = dir.path().join("out.png");
    save_rgba(&pixels, &png_path).expect("save_rgba should write png");
    let png = image::open(&png_path).expect("decode png");
    assert_eq!((png.width(), png.height()), (2, 2));

    let jpg_path = dir.path().join("out.jpg");
    save_rgba(&pixels, &jpg_path).expect("save_rgba should write jpeg");
    let jpg = image::open(&jpg_path).expect("decode jpeg");
    assert_eq!((jpg.width(), jpg.height()), (2, 2));
    assert_eq!(jpg.color(), ColorType::Rgb8);
}
