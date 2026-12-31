//! 构建脚本：仅在 Windows 目标上把应用图标资源编译并链接进可执行文件。

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/app.rc");

    let manifest_dir = match env::var("CARGO_MANIFEST_DIR") {
        Ok(dir) => PathBuf::from(dir),
        Err(_) => return,
    };
    let out_dir = match env::var("OUT_DIR") {
        Ok(dir) => PathBuf::from(dir),
        Err(_) => return,
    };
    let assets_dir = manifest_dir.join("assets");
    let rc_path = assets_dir.join("app.rc");
    let obj_path = out_dir.join("app_icon.o");

    let mut candidates: Vec<String> = Vec::new();
    if let Ok(windres) = env::var("WINDRES") {
        if !windres.trim().is_empty() {
            candidates.push(windres);
        }
    }
    candidates.push("x86_64-w64-mingw32-windres".to_string());
    candidates.push("windres".to_string());

    let mut last_error: Option<String> = None;
    for windres in &candidates {
        let output = Command::new(windres)
            .arg("--include-dir")
            .arg(&assets_dir)
            .arg("-i")
            .arg(&rc_path)
            .arg("-o")
            .arg(&obj_path)
            .arg("--target=pe-x86-64")
            .output();
        match output {
            Ok(output) if output.status.success() => {
                println!("cargo:rustc-link-arg-bins={}", obj_path.display());
                return;
            }
            Ok(output) => {
                let stderr = String::from_utf8_lossy(&output.stderr);
                println!(
                    "cargo:warning=windres `{windres}` 编译应用图标资源失败（{}），跳过图标嵌入：{}",
                    output.status, stderr.trim()
                );
                return;
            }
            Err(error) => {
                last_error = Some(format!("{windres}: {error}"));
            }
        }
    }
    let detail = last_error.unwrap_or_else(|| "未找到 windres".to_string());
    println!(
        "cargo:warning=未找到可用的 windres（{detail}），跳过 Windows 可执行文件图标嵌入"
    );
}
