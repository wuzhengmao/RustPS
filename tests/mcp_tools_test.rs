use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use rmcp::ServerHandler;
use rustps::mcp::{RustPsServer, SharedSession, TOOL_NAMES, execute_tool, llm_tools, tool_definitions};
use serde_json::{Value, json};

const EXPECTED_TOOLS: [&str; 24] = [
    "open_image",
    "save_image",
    "get_image_state",
    "adjust_exposure",
    "rotate",
    "crop",
    "adjust_white_balance",
    "apply_filter",
    "adjust_levels",
    "adjust_detail",
    "adjust_curve",
    "adjust_cutout",
    "erase_region",
    "adjust_tone_mapping",
    "adjust_region",
    "get_image_preview",
    "detect_faces",
    "adjust_beauty",
    "adjust_face_shape",
    "adjust_body",
    "adjust_makeup",
    "adjust_background_blur",
    "apply_recipe",
    "apply_mesh_warp",
];

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-mcp-tools-{}-{tag}-{id}",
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

fn write_png(path: &Path, width: u32, height: u32, pixel: [u8; 4]) {
    let image = image::RgbaImage::from_pixel(width, height, image::Rgba(pixel));
    image.save(path).expect("write png");
}

fn empty_session() -> SharedSession {
    Arc::new(Mutex::new(None))
}

fn open_image(session: &SharedSession, path: &Path) -> Value {
    execute_tool(
        session,
        "open_image",
        &json!({ "path": path.to_string_lossy() }),
    )
}

fn assert_ok(value: &Value) {
    assert_eq!(value["ok"], true, "expected ok result: {value}");
}

fn assert_close(value: &Value, expected: f64) {
    let actual = value.as_f64().unwrap_or_else(|| panic!("not a number: {value}"));
    assert!(
        (actual - expected).abs() < 1e-4,
        "expected {expected}, got {actual}"
    );
}

fn state_params(session: &SharedSession) -> Value {
    let state = execute_tool(session, "get_image_state", &json!({}));
    assert_ok(&state);
    state["params"].clone()
}

fn error_text(value: &Value) -> String {
    assert_eq!(value["ok"], false, "expected error result: {value}");
    value["error"]
        .as_str()
        .unwrap_or_else(|| panic!("missing error string: {value}"))
        .to_string()
}

#[test]
fn mcp_tools_list_contains_expected_tools() {
    let server = RustPsServer::new(empty_session());
    assert_eq!(TOOL_NAMES.len(), EXPECTED_TOOLS.len());
    assert_eq!(tool_definitions().len(), EXPECTED_TOOLS.len());

    for name in EXPECTED_TOOLS {
        let tool = server
            .get_tool(name)
            .unwrap_or_else(|| panic!("missing MCP tool `{name}`"));
        assert_eq!(tool.name.as_ref(), name);
        assert!(
            tool.description
                .as_deref()
                .is_some_and(|description| !description.is_empty()),
            "tool `{name}` has empty description"
        );
        let schema = Value::Object((*tool.input_schema).clone());
        assert_eq!(schema["type"], "object", "tool `{name}` schema: {schema}");
    }
    assert!(server.get_tool("does_not_exist").is_none());

    let listed: BTreeSet<String> = tool_definitions()
        .iter()
        .map(|definition| definition.name.to_string())
        .collect();
    let expected: BTreeSet<String> = EXPECTED_TOOLS.iter().map(|name| name.to_string()).collect();
    assert_eq!(listed, expected);
}

#[test]
fn llm_tools_match_mcp_tool_definitions() {
    let server = RustPsServer::new(empty_session());
    let llm = llm_tools();
    assert_eq!(llm.len(), EXPECTED_TOOLS.len());

    let definitions = tool_definitions();
    let mut llm_names = BTreeSet::new();
    for entry in &llm {
        assert_eq!(entry["type"], "function");
        let function = &entry["function"];
        let name = function["name"].as_str().expect("tool name");
        llm_names.insert(name.to_string());
        let definition = definitions
            .iter()
            .find(|definition| definition.name == name)
            .unwrap_or_else(|| panic!("LLM tool `{name}` missing from registry"));
        assert_eq!(function["description"].as_str(), Some(definition.description));
        assert_eq!(function["parameters"], definition.parameters);
        assert_eq!(function["parameters"]["type"], "object");

        let server_tool = server
            .get_tool(name)
            .unwrap_or_else(|| panic!("MCP server missing `{name}`"));
        assert_eq!(
            server_tool.description.as_deref(),
            Some(definition.description)
        );
        assert_eq!(
            Value::Object((*server_tool.input_schema).clone()),
            definition.parameters
        );
    }

    let registry_names: BTreeSet<String> = definitions
        .iter()
        .map(|definition| definition.name.to_string())
        .collect();
    assert_eq!(llm_names, registry_names);
    assert_eq!(registry_names.len(), EXPECTED_TOOLS.len());
}

#[test]
fn open_image_reports_size_and_format() {
    let dir = TempDir::new("open");
    let png = dir.path().join("photo.PNG");
    write_png(&png, 5, 3, [10, 20, 30, 255]);

    let session = empty_session();
    let result = open_image(&session, &png);
    assert_ok(&result);
    assert_eq!(result["path"], png.to_string_lossy().as_ref());
    assert_eq!(result["width"], 5);
    assert_eq!(result["height"], 3);
    assert_eq!(result["format"], "png");

    let state = execute_tool(&session, "get_image_state", &json!({}));
    assert_ok(&state);
    assert_eq!(state["open"], true);
    assert_eq!(state["image"]["width"], 5);
    assert_eq!(state["image"]["height"], 3);
    assert_eq!(state["image"]["format"], "png");

    // 打开新图片后编辑参数重置为默认
    assert_ok(&execute_tool(
        &session,
        "adjust_exposure",
        &json!({ "ev": 2.0 }),
    ));
    let jpg = dir.path().join("other.jpg");
    image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
        4,
        2,
        image::Rgba([200, 100, 50, 255]),
    ))
    .to_rgb8()
    .save(&jpg)
    .unwrap();
    let reopened = open_image(&session, &jpg);
    assert_ok(&reopened);
    assert_eq!(reopened["width"], 4);
    assert_eq!(reopened["height"], 2);
    assert_eq!(reopened["format"], "jpg");

    let params = state_params(&session);
    assert_close(&params["exposure_ev"], 0.0);
    assert_close(&params["rotation_degrees"], 0.0);
    assert_eq!(params["crop"], Value::Null);
    assert_close(&params["temperature_k"], 6500.0);
    assert_close(&params["tint"], 0.0);
}

#[test]
fn adjust_exposure_returns_before_after() {
    let dir = TempDir::new("exposure");
    let png = dir.path().join("photo.png");
    write_png(&png, 4, 3, [120, 120, 120, 255]);
    let session = empty_session();
    assert_ok(&open_image(&session, &png));

    let first = execute_tool(&session, "adjust_exposure", &json!({ "ev": 1.25 }));
    assert_ok(&first);
    assert_close(&first["before"]["exposure_ev"], 0.0);
    assert_close(&first["after"]["exposure_ev"], 1.25);
    assert_close(&first["after"]["rotation_degrees"], 0.0);
    assert_eq!(first["after"]["crop"], Value::Null);
    assert_close(&first["after"]["temperature_k"], 6500.0);
    assert_close(&first["after"]["tint"], 0.0);

    // 绝对参数：第二次设置不会累加
    let second = execute_tool(&session, "adjust_exposure", &json!({ "ev": -0.5 }));
    assert_ok(&second);
    assert_close(&second["before"]["exposure_ev"], 1.25);
    assert_close(&second["after"]["exposure_ev"], -0.5);
    assert_close(&state_params(&session)["exposure_ev"], -0.5);
}

#[test]
fn adjust_white_balance_returns_before_after() {
    let dir = TempDir::new("wb");
    let png = dir.path().join("photo.png");
    write_png(&png, 4, 3, [120, 120, 120, 255]);
    let session = empty_session();
    assert_ok(&open_image(&session, &png));

    // tint 缺省为 0
    let first = execute_tool(
        &session,
        "adjust_white_balance",
        &json!({ "temperature_k": 7200.0 }),
    );
    assert_ok(&first);
    assert_close(&first["before"]["temperature_k"], 6500.0);
    assert_close(&first["before"]["tint"], 0.0);
    assert_close(&first["after"]["temperature_k"], 7200.0);
    assert_close(&first["after"]["tint"], 0.0);

    let second = execute_tool(
        &session,
        "adjust_white_balance",
        &json!({ "temperature_k": 5000.0, "tint": -0.3 }),
    );
    assert_ok(&second);
    assert_close(&second["before"]["temperature_k"], 7200.0);
    assert_close(&second["before"]["tint"], 0.0);
    assert_close(&second["after"]["temperature_k"], 5000.0);
    assert_close(&second["after"]["tint"], -0.3);
    assert_close(&state_params(&session)["temperature_k"], 5000.0);
    assert_close(&state_params(&session)["tint"], -0.3);
}

#[test]
fn adjust_tools_reject_out_of_range_values() {
    let dir = TempDir::new("range");
    let png = dir.path().join("photo.png");
    write_png(&png, 8, 6, [120, 120, 120, 255]);
    let session = empty_session();
    assert_ok(&open_image(&session, &png));
    assert_ok(&execute_tool(&session, "adjust_exposure", &json!({ "ev": 1.0 })));
    assert_ok(&execute_tool(
        &session,
        "adjust_white_balance",
        &json!({ "temperature_k": 7000.0, "tint": 0.2 }),
    ));
    assert_ok(&execute_tool(
        &session,
        "crop",
        &json!({ "x": 1, "y": 1, "width": 4, "height": 4 }),
    ));
    let before = state_params(&session);

    for arguments in [json!({ "ev": 5.01 }), json!({ "ev": -5.01 })] {
        let error = error_text(&execute_tool(&session, "adjust_exposure", &arguments));
        assert!(error.contains("超出"), "{error}");
    }
    for arguments in [
        json!({ "temperature_k": 1999.0, "tint": 0.0 }),
        json!({ "temperature_k": 50001.0, "tint": 0.0 }),
        json!({ "temperature_k": 6500.0, "tint": 1.5 }),
        json!({ "temperature_k": 6500.0, "tint": -1.01 }),
    ] {
        let error = error_text(&execute_tool(&session, "adjust_white_balance", &arguments));
        assert!(error.contains("超出"), "{error}");
    }
    for arguments in [
        json!({ "x": 7, "y": 0, "width": 2, "height": 2 }),
        json!({ "x": 0, "y": 0, "width": 0, "height": 2 }),
        json!({ "x": 0, "y": 0, "width": 2, "height": 0 }),
    ] {
        let error = error_text(&execute_tool(&session, "crop", &arguments));
        assert!(error.contains("裁剪失败"), "{error}");
    }

    // 非法参数不得修改任何当前参数
    let after = state_params(&session);
    assert_eq!(after, before);

    // 合法边界值应被接受
    assert_ok(&execute_tool(&session, "adjust_exposure", &json!({ "ev": 5.0 })));
    assert_ok(&execute_tool(&session, "adjust_exposure", &json!({ "ev": -5.0 })));
    assert_ok(&execute_tool(
        &session,
        "adjust_white_balance",
        &json!({ "temperature_k": 2000.0, "tint": -1.0 }),
    ));
    assert_ok(&execute_tool(
        &session,
        "adjust_white_balance",
        &json!({ "temperature_k": 50000.0, "tint": 1.0 }),
    ));
}

#[test]
fn rotate_change_clears_crop() {
    let dir = TempDir::new("rotate");
    let png = dir.path().join("photo.png");
    write_png(&png, 10, 6, [120, 120, 120, 255]);
    let session = empty_session();
    assert_ok(&open_image(&session, &png));
    assert_ok(&execute_tool(
        &session,
        "crop",
        &json!({ "x": 1, "y": 1, "width": 4, "height": 4 }),
    ));
    let params = state_params(&session);
    assert_eq!(params["crop"]["x"], 1);
    assert_eq!(params["crop"]["y"], 1);
    assert_eq!(params["crop"]["width"], 4);
    assert_eq!(params["crop"]["height"], 4);

    let rotated = execute_tool(&session, "rotate", &json!({ "degrees": 90.0 }));
    assert_ok(&rotated);
    assert_close(&rotated["before"]["rotation_degrees"], 0.0);
    assert_close(&rotated["after"]["rotation_degrees"], 90.0);
    assert_eq!(rotated["after"]["crop"], Value::Null);
    assert_eq!(state_params(&session)["crop"], Value::Null);

    // 旋转后重新裁剪；同角度旋转不应清空裁剪
    assert_ok(&execute_tool(
        &session,
        "crop",
        &json!({ "x": 0, "y": 0, "width": 3, "height": 2 }),
    ));
    let same = execute_tool(&session, "rotate", &json!({ "degrees": 90.0 }));
    assert_ok(&same);
    assert_close(&same["after"]["rotation_degrees"], 90.0);
    assert_eq!(state_params(&session)["crop"]["width"], 3);

    // 角度变化（-90 规范化为 270）清空裁剪
    let changed = execute_tool(&session, "rotate", &json!({ "degrees": -90.0 }));
    assert_ok(&changed);
    assert_close(&changed["before"]["rotation_degrees"], 90.0);
    assert_close(&changed["after"]["rotation_degrees"], 270.0);
    assert_eq!(changed["after"]["crop"], Value::Null);
    let state = execute_tool(&session, "get_image_state", &json!({}));
    assert_eq!(state["image"]["width"], 6);
    assert_eq!(state["image"]["height"], 10);
}

#[test]
fn crop_stacks_like_ui() {
    let dir = TempDir::new("crop");
    let png = dir.path().join("photo.png");
    write_png(&png, 10, 8, [120, 120, 120, 255]);

    // 无旋转：第二次裁剪以已有裁剪 (x, y) 为原点叠加
    let session = empty_session();
    assert_ok(&open_image(&session, &png));
    assert_ok(&execute_tool(
        &session,
        "crop",
        &json!({ "x": 1, "y": 2, "width": 4, "height": 3 }),
    ));
    let first = state_params(&session);
    assert_eq!(first["crop"]["x"], 1);
    assert_eq!(first["crop"]["y"], 2);
    let second = execute_tool(
        &session,
        "crop",
        &json!({ "x": 1, "y": 1, "width": 2, "height": 2 }),
    );
    assert_ok(&second);
    assert_eq!(second["before"]["crop"]["x"], 1);
    assert_eq!(second["before"]["crop"]["y"], 2);
    assert_eq!(second["after"]["crop"]["x"], 2);
    assert_eq!(second["after"]["crop"]["y"], 3);
    assert_eq!(second["after"]["crop"]["width"], 2);
    assert_eq!(second["after"]["crop"]["height"], 2);
    let state = execute_tool(&session, "get_image_state", &json!({}));
    assert_eq!(state["image"]["width"], 2);
    assert_eq!(state["image"]["height"], 2);

    // 有旋转：base 缺省为整幅旋转后图像，旋转后尺寸 8x10
    let rotated_session = empty_session();
    assert_ok(&open_image(&rotated_session, &png));
    assert_ok(&execute_tool(
        &rotated_session,
        "rotate",
        &json!({ "degrees": 90.0 }),
    ));
    let rotated_state = execute_tool(&rotated_session, "get_image_state", &json!({}));
    assert_eq!(rotated_state["image"]["width"], 8);
    assert_eq!(rotated_state["image"]["height"], 10);
    assert_ok(&execute_tool(
        &rotated_session,
        "crop",
        &json!({ "x": 2, "y": 1, "width": 5, "height": 4 }),
    ));
    let stacked = execute_tool(
        &rotated_session,
        "crop",
        &json!({ "x": 1, "y": 2, "width": 2, "height": 2 }),
    );
    assert_ok(&stacked);
    assert_eq!(stacked["after"]["crop"]["x"], 3);
    assert_eq!(stacked["after"]["crop"]["y"], 3);
    assert_eq!(stacked["after"]["crop"]["width"], 2);
    assert_eq!(stacked["after"]["crop"]["height"], 2);
    let rotated_state = execute_tool(&rotated_session, "get_image_state", &json!({}));
    assert_eq!(rotated_state["image"]["width"], 2);
    assert_eq!(rotated_state["image"]["height"], 2);

    // 越界的二次裁剪失败且保留已有裁剪
    let rejected = execute_tool(
        &rotated_session,
        "crop",
        &json!({ "x": 5, "y": 5, "width": 2, "height": 2 }),
    );
    assert_eq!(rejected["ok"], false);
    let rotated_state = execute_tool(&rotated_session, "get_image_state", &json!({}));
    assert_eq!(rotated_state["params"]["crop"]["x"], 3);
    assert_eq!(rotated_state["params"]["crop"]["y"], 3);
}

#[test]
fn save_image_writes_rendered_result() {
    let dir = TempDir::new("save");
    let input = dir.path().join("input.png");
    write_png(&input, 6, 4, [100, 120, 140, 255]);
    let session = empty_session();
    assert_ok(&open_image(&session, &input));
    assert_ok(&execute_tool(&session, "adjust_exposure", &json!({ "ev": 1.0 })));
    assert_ok(&execute_tool(
        &session,
        "crop",
        &json!({ "x": 0, "y": 0, "width": 3, "height": 2 }),
    ));

    let output = dir.path().join("output.png");
    let saved = execute_tool(
        &session,
        "save_image",
        &json!({ "path": output.to_string_lossy() }),
    );
    assert_ok(&saved);
    assert_eq!(saved["path"], output.to_string_lossy().as_ref());
    assert_eq!(saved["width"], 3);
    assert_eq!(saved["height"], 2);
    assert!(output.exists());
    let written = image::open(&output).expect("saved output should decode");
    assert_eq!(written.width(), 3);
    assert_eq!(written.height(), 2);
    let pixel = written.to_rgba8().get_pixel(0, 0).0;
    assert!(pixel[0] > 100, "exposure should have brightened pixel: {pixel:?}");

    // 按扩展名编码为 JPEG
    let output_jpg = dir.path().join("output.jpg");
    let saved_jpg = execute_tool(
        &session,
        "save_image",
        &json!({ "path": output_jpg.to_string_lossy() }),
    );
    assert_ok(&saved_jpg);
    assert_eq!(saved_jpg["width"], 3);
    assert_eq!(saved_jpg["height"], 2);
    let written_jpg = image::open(&output_jpg).expect("saved jpg should decode");
    assert_eq!(written_jpg.width(), 3);
    assert_eq!(written_jpg.height(), 2);
}

#[test]
fn tool_errors_when_no_image_open() {
    let dir = TempDir::new("no-image");
    let session = empty_session();

    let state = execute_tool(&session, "get_image_state", &json!({}));
    assert_ok(&state);
    assert_eq!(state["open"], false);
    assert!(state.get("image").is_none());
    assert!(state.get("params").is_none());

    let calls = [
        ("adjust_exposure", json!({ "ev": 1.0 })),
        ("rotate", json!({ "degrees": 90.0 })),
        ("crop", json!({ "x": 0, "y": 0, "width": 1, "height": 1 })),
        (
            "adjust_white_balance",
            json!({ "temperature_k": 6500.0, "tint": 0.0 }),
        ),
        (
            "save_image",
            json!({ "path": dir.path().join("out.png").to_string_lossy() }),
        ),
    ];
    for (name, arguments) in calls {
        let result = execute_tool(&session, name, &arguments);
        let error = error_text(&result);
        assert!(error.contains("尚未打开图片"), "{name}: {error}");
    }

    // 不存在的路径打开失败且不 panic
    let missing = dir.path().join("missing.png");
    let failed = open_image(&session, &missing);
    let error = error_text(&failed);
    assert!(error.contains("打开图片失败"), "{error}");
    let state = execute_tool(&session, "get_image_state", &json!({}));
    assert_eq!(state["open"], false);

    // 打开失败保留原会话与参数
    let real = dir.path().join("real.png");
    write_png(&real, 7, 5, [10, 20, 30, 255]);
    assert_ok(&open_image(&session, &real));
    assert_ok(&execute_tool(&session, "adjust_exposure", &json!({ "ev": 0.5 })));
    error_text(&open_image(&session, &missing));
    let state = execute_tool(&session, "get_image_state", &json!({}));
    assert_eq!(state["open"], true);
    assert_eq!(state["image"]["width"], 7);
    assert_eq!(state["image"]["height"], 5);
    assert_eq!(state["image"]["format"], "png");
    assert_close(&state["params"]["exposure_ev"], 0.5);
}
