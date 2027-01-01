use std::path::{Path, PathBuf};

use rustps::app::{first_image_path, is_image_path};

#[test]
fn is_image_path_accepts_supported_extensions() {
    for ext in [
        "png", "jpg", "jpeg", "bmp", "gif", "hdr", "ico", "pnm", "qoi", "tif", "tiff", "webp",
    ] {
        let path = PathBuf::from(format!("photo.{ext}"));
        assert!(is_image_path(&path), "应接受扩展名 .{ext}");
    }
    assert!(!is_image_path(Path::new("notes.txt")));
    assert!(!is_image_path(Path::new("main.rs")));
    assert!(!is_image_path(Path::new("no_extension")));
    assert!(!is_image_path(Path::new("archive.png.zip")));
    assert!(!is_image_path(Path::new("")));
}

#[test]
fn first_image_path_picks_first_supported() {
    let paths = vec![
        PathBuf::from("/tmp/notes.txt"),
        PathBuf::from("/tmp/first.png"),
        PathBuf::from("/tmp/second.jpg"),
    ];
    assert_eq!(first_image_path(&paths), Some(Path::new("/tmp/first.png")));

    let text_only = vec![PathBuf::from("a.txt"), PathBuf::from("b.md")];
    assert_eq!(first_image_path(&text_only), None);
    assert_eq!(first_image_path(&[]), None);
}

#[test]
fn first_image_path_handles_uppercase_and_paths() {
    let paths = vec![
        PathBuf::from("/tmp/readme.MD"),
        PathBuf::from("/tmp/IMG.JPG"),
        PathBuf::from("/tmp/scan.PNG"),
    ];
    assert_eq!(first_image_path(&paths), Some(Path::new("/tmp/IMG.JPG")));
    assert!(is_image_path(Path::new("/tmp/dir/Photo.PNG")));
    assert!(!is_image_path(Path::new("/tmp/dir/")));
    assert_eq!(
        first_image_path(&[PathBuf::from("照片.webp")]),
        Some(Path::new("照片.webp"))
    );
}
