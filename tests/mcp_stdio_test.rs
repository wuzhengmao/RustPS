use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-mcp-stdio-{}-{tag}-{id}",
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
        let parsed: Value = serde_json::from_str(text)
            .unwrap_or_else(|error| panic!("tool result is not JSON `{text}`: {error}"));
        let is_error = result
            .get("isError")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        assert_eq!(parsed["ok"], !is_error, "isError 与 ok 不一致：{result}");
        parsed
    }
}

impl Drop for McpProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn mcp_stdio_open_adjust_save_roundtrip() {
    let dir = TempDir::new("roundtrip");
    let input = dir.path().join("input.png");
    write_png(&input, 12, 8, [90, 110, 130, 255]);
    let output = dir.path().join("output.png");

    let mut process = McpProcess::spawn();

    let initialize = process.request(
        1,
        "initialize",
        json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "rustps-stdio-test", "version": "0.1.0" },
        }),
    );
    assert!(initialize["result"].is_object(), "{initialize}");
    process.notify("notifications/initialized", json!({}));

    let tools = process.request(2, "tools/list", json!({}));
    let names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .expect("tools array")
        .iter()
        .map(|tool| tool["name"].as_str().expect("tool name"))
        .collect();
    assert!(names.len() >= 11, "tools: {names:?}");
    for expected in [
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
    ] {
        assert!(names.contains(&expected), "missing tool `{expected}`");
    }

    let opened = process.call_tool(
        3,
        "open_image",
        json!({ "path": input.to_string_lossy() }),
    );
    assert_eq!(opened["width"], 12);
    assert_eq!(opened["height"], 8);
    assert_eq!(opened["format"], "png");

    let state = process.call_tool(4, "get_image_state", json!({}));
    assert_eq!(state["open"], true);
    assert_eq!(state["image"]["width"], 12);
    assert_eq!(state["image"]["height"], 8);
    assert_eq!(state["image"]["format"], "png");

    let exposure = process.call_tool(5, "adjust_exposure", json!({ "ev": 1.0 }));
    assert_eq!(exposure["before"]["exposure_ev"], 0.0);
    assert_eq!(exposure["after"]["exposure_ev"], 1.0);

    let white_balance = process.call_tool(
        6,
        "adjust_white_balance",
        json!({ "temperature_k": 6500.0, "tint": 0.0 }),
    );
    assert_eq!(white_balance["before"]["temperature_k"], 6500.0);
    assert_eq!(white_balance["after"]["temperature_k"], 6500.0);
    assert_eq!(white_balance["after"]["tint"], 0.0);

    let saved = process.call_tool(
        7,
        "save_image",
        json!({ "path": output.to_string_lossy() }),
    );
    assert_eq!(saved["width"], 12);
    assert_eq!(saved["height"], 8);
    assert_eq!(saved["path"], output.to_string_lossy().as_ref());
    assert!(output.exists(), "saved image should exist");

    let written = image::open(&output).expect("saved image should decode");
    assert_eq!(written.width(), 12);
    assert_eq!(written.height(), 8);
}
