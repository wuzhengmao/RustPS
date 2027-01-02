use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine;
use image::GenericImageView;
use rustps::mcp::{SharedSession, TOOL_NAMES, execute_tool, llm_tools, tool_definitions};
use serde_json::{Value, json};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-mcp-preview-{}-{tag}-{id}",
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

#[test]
fn mcp_tools_include_get_image_preview() {
    assert_eq!(TOOL_NAMES.len(), 24);
    assert!(TOOL_NAMES.contains(&"get_image_preview"));
    assert!(TOOL_NAMES.contains(&"open_image"));
    assert!(TOOL_NAMES.contains(&"adjust_curve"));
    assert!(TOOL_NAMES.contains(&"adjust_cutout"));
    assert!(TOOL_NAMES.contains(&"erase_region"));
    assert!(TOOL_NAMES.contains(&"detect_faces"));
    assert!(TOOL_NAMES.contains(&"adjust_beauty"));
    assert!(TOOL_NAMES.contains(&"adjust_face_shape"));
    assert!(TOOL_NAMES.contains(&"adjust_makeup"));
    assert!(TOOL_NAMES.contains(&"adjust_background_blur"));
    assert!(TOOL_NAMES.contains(&"apply_recipe"));

    let llm = llm_tools();
    assert_eq!(llm.len(), 24);
    let llm_names: Vec<&str> = llm
        .iter()
        .map(|tool| tool["function"]["name"].as_str().expect("function name"))
        .collect();
    assert!(
        llm_names.contains(&"get_image_preview"),
        "LLM 工具列表应包含 get_image_preview：{llm_names:?}"
    );

    let definition = tool_definitions()
        .iter()
        .find(|definition| definition.name == "get_image_preview")
        .expect("注册表应包含 get_image_preview");
    assert!(!definition.description.is_empty());
    assert_eq!(definition.parameters["type"], "object");
    assert_eq!(definition.parameters["properties"], json!({}));
}

#[test]
fn get_image_preview_requires_open_image() {
    let session = empty_session();
    let result = execute_tool(&session, "get_image_preview", &json!({}));
    assert_eq!(result["ok"], false, "{result}");
    assert_eq!(result["error"], "尚未打开图片", "{result}");
}

#[test]
fn get_image_preview_returns_scaled_jpeg_fields() {
    let dir = TempDir::new("scaled");
    let png = dir.path().join("photo.png");
    write_png(&png, 1600, 800, [90, 120, 150, 255]);

    let session = empty_session();
    let opened = execute_tool(
        &session,
        "open_image",
        &json!({ "path": png.to_string_lossy() }),
    );
    assert_eq!(opened["ok"], true, "{opened}");

    let preview = execute_tool(&session, "get_image_preview", &json!({}));
    assert_eq!(preview["ok"], true, "{preview}");
    assert_eq!(preview["media_type"], "image/jpeg");
    assert_eq!(preview["width"], 768);
    assert_eq!(preview["height"], 384);
    let encoded = preview["image_base64"]
        .as_str()
        .expect("image_base64 应为字符串");
    assert!(!encoded.is_empty());
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .expect("image_base64 应为合法 base64");
    assert!(bytes.starts_with(&[0xFF, 0xD8]), "应为 JPEG 数据");
    let decoded = image::load_from_memory(&bytes).expect("预览应为可解码 JPEG");
    assert_eq!(decoded.dimensions(), (768, 384));
}

struct McpProcess {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
}

impl McpProcess {
    fn spawn() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_rustps"))
            .arg("--mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("spawn rustps --mcp");
        let stdin = child.stdin.take().expect("child stdin");
        let stdout = child.stdout.take().expect("child stdout");
        let (sender, lines) = mpsc::channel();
        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                match line {
                    Ok(line) => {
                        if sender.send(line).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            child,
            stdin,
            lines,
        }
    }

    fn send(&mut self, message: &Value) {
        let mut line = message.to_string();
        line.push('\n');
        self.stdin.write_all(line.as_bytes()).expect("write stdin");
        self.stdin.flush().expect("flush stdin");
    }

    fn notify(&mut self, method: &str, params: Value) {
        self.send(&json!({ "jsonrpc": "2.0", "method": method, "params": params }));
    }

    fn request(&mut self, id: i64, method: &str, params: Value) -> Value {
        self.send(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        }));
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            let line = self
                .lines
                .recv_timeout(remaining)
                .unwrap_or_else(|_| panic!("timed out waiting for response id {id}"));
            let value: Value = serde_json::from_str(&line)
                .unwrap_or_else(|error| panic!("invalid JSON-RPC line `{line}`: {error}"));
            if value.get("id").and_then(Value::as_i64) == Some(id) {
                assert!(
                    value.get("error").is_none(),
                    "JSON-RPC error for {method}: {value}"
                );
                return value;
            }
        }
    }

    fn call_tool(&mut self, id: i64, name: &str, arguments: Value) -> Value {
        let response = self.request(
            id,
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        );
        let result = response
            .get("result")
            .unwrap_or_else(|| panic!("missing result for `{name}`: {response}"));
        let text = result["content"][0]["text"]
            .as_str()
            .unwrap_or_else(|| panic!("missing text content for `{name}`: {result}"));
        serde_json::from_str(text)
            .unwrap_or_else(|error| panic!("tool result is not JSON `{text}`: {error}"))
    }

    fn kill_and_wait(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for McpProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn mcp_stdio_get_image_preview_returns_image_block() {
    let dir = TempDir::new("stdio");
    let png = dir.path().join("photo.png");
    write_png(&png, 400, 300, [60, 120, 180, 255]);

    let mut process = McpProcess::spawn();
    let initialize = process.request(
        1,
        "initialize",
        json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "rustps-mcp-preview-test", "version": "0.1.0" },
        }),
    );
    assert!(initialize["result"].is_object(), "{initialize}");
    process.notify("notifications/initialized", json!({}));

    let opened = process.call_tool(
        2,
        "open_image",
        json!({ "path": png.to_string_lossy() }),
    );
    assert_eq!(opened["ok"], true, "{opened}");
    assert_eq!(opened["width"], 400);
    assert_eq!(opened["height"], 300);

    let response = process.request(
        3,
        "tools/call",
        json!({ "name": "get_image_preview", "arguments": {} }),
    );
    let result = response
        .get("result")
        .unwrap_or_else(|| panic!("missing result: {response}"));
    let content = result["content"]
        .as_array()
        .unwrap_or_else(|| panic!("missing content array: {result}"));
    assert!(content.len() >= 2, "应同时返回文本与图片内容块：{result}");

    assert_eq!(content[0]["type"], "text", "{result}");
    let text = content[0]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("text block missing text: {result}"));
    let parsed: Value = serde_json::from_str(text).expect("文本块应为 JSON");
    assert_eq!(parsed["ok"], true, "{parsed}");
    assert!(parsed.get("image_base64").is_none(), "文本块不应含 base64：{parsed}");
    assert_eq!(parsed["width"], 400);
    assert_eq!(parsed["height"], 300);
    assert_eq!(parsed["media_type"], "image/jpeg");

    assert_eq!(content[1]["type"], "image", "{result}");
    assert_eq!(content[1]["mimeType"], "image/jpeg", "{result}");
    let data = content[1]["data"]
        .as_str()
        .unwrap_or_else(|| panic!("image block missing data: {result}"));
    assert!(!data.is_empty());
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .expect("图片块 data 应为合法 base64");
    assert!(bytes.starts_with(&[0xFF, 0xD8]), "图片块应为 JPEG");
    let decoded = image::load_from_memory(&bytes).expect("图片块应为可解码 JPEG");
    assert_eq!(decoded.dimensions(), (400, 300));

    process.kill_and_wait();
}
