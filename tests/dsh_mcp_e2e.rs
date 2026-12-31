//! F-DSHE2E-01：DSH（DeepSeek Harness）通过 `--patch` 临时注册 RustPS MCP，
//! 在离线假 OpenAI 兼容 SSE 模型驱动下完成「打开 → 曝光 → 保存」的端到端测试。
//!
//! 默认不执行：仅当环境变量 `RUSTPS_DSH_E2E=1` 且能找到 `dsh` 可执行文件时真实运行，
//! 否则打印跳过原因并直接通过。

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// 测试使用的修图任务提示词。
const TASK_PROMPT: &str = "把图片调亮一点并保存";
/// 假模型在最后一轮返回的文本。
const FINAL_TEXT: &str = "已完成修图并保存。";
/// 等待 dsh 退出的超时时间。
const DSH_TIMEOUT: Duration = Duration::from_secs(120);
/// RustPS 暴露的 7 个 MCP 工具名。
const RUSTPS_TOOLS: [&str; 7] = [
    "open_image",
    "save_image",
    "get_image_state",
    "adjust_exposure",
    "rotate",
    "crop",
    "adjust_white_balance",
];

/// 测试结束（含 panic）时自动清理的临时目录。
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-dsh-e2e-{}-{tag}-{id}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("创建临时目录失败");
        let dir = if dir.is_absolute() {
            dir
        } else {
            std::env::current_dir()
                .expect("读取当前目录失败")
                .join(dir)
        };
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

/// 当前用户的真实主目录。
fn real_home() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("HOME").map(PathBuf::from)
    }
}

#[cfg(unix)]
fn link_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(src, dst)
}

#[cfg(windows)]
fn link_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::os::windows::fs::symlink_dir(src, dst)
}

/// 按 `RUSTPS_DSH_BIN` 优先、其次 `PATH` 的顺序查找 dsh 可执行文件。
fn find_dsh() -> Option<PathBuf> {
    if let Some(configured) = std::env::var_os("RUSTPS_DSH_BIN") {
        if !configured.is_empty() {
            let path = PathBuf::from(configured);
            if is_executable_file(&path) {
                return Some(path);
            }
        }
    }
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        for name in dsh_executable_names() {
            let candidate = dir.join(name);
            if is_executable_file(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

fn dsh_executable_names() -> &'static [&'static str] {
    #[cfg(windows)]
    {
        &["dsh.exe", "dsh.cmd", "dsh.bat", "dsh"]
    }
    #[cfg(not(windows))]
    {
        &["dsh"]
    }
}

#[cfg(unix)]
fn is_executable_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .map(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable_file(path: &Path) -> bool {
    std::fs::metadata(path)
        .map(|meta| meta.is_file())
        .unwrap_or(false)
}

/// 临时 DSH_HOME 守卫：优先用软链真实 profiles/skills 的隔离目录；
/// 软链不可用（如 Windows 无权限）时退化为真实 DSH_HOME，并记录会话目录以便清理。
struct DshHomeGuard {
    path: PathBuf,
    _isolated: Option<TempDir>,
    fallback_sessions_root: Option<PathBuf>,
    preexisting_sessions: Vec<PathBuf>,
}

impl DshHomeGuard {
    fn new() -> Self {
        let real_dsh = real_home().map(|home| home.join(".dsh"));
        if let Some(real_dsh) = &real_dsh {
            let isolated = TempDir::new("dsh-home");
            let mut linked = true;
            let profiles = real_dsh.join("profiles");
            if profiles.is_dir()
                && link_dir(&profiles, &isolated.path().join("profiles")).is_err()
            {
                linked = false;
            }
            let skills = real_dsh.join("skills");
            if linked
                && skills.is_dir()
                && link_dir(&skills, &isolated.path().join("skills")).is_err()
            {
                linked = false;
            }
            if linked {
                let path = isolated.path().to_path_buf();
                return Self {
                    path,
                    _isolated: Some(isolated),
                    fallback_sessions_root: None,
                    preexisting_sessions: Vec::new(),
                };
            }
        }
        // 退化：软链不可用时使用真实 DSH_HOME，并记录现有会话目录
        let real_dsh = real_dsh.unwrap_or_else(|| {
            std::env::temp_dir().join(format!("rustps-dsh-e2e-fallback-{}", std::process::id()))
        });
        let _ = std::fs::create_dir_all(&real_dsh);
        let sessions_root = real_dsh.join("sessions");
        let preexisting_sessions = list_session_dirs(&sessions_root);
        Self {
            path: real_dsh,
            _isolated: None,
            fallback_sessions_root: Some(sessions_root),
            preexisting_sessions,
        }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for DshHomeGuard {
    fn drop(&mut self) {
        if let Some(root) = &self.fallback_sessions_root {
            for dir in list_session_dirs(root) {
                if !self.preexisting_sessions.contains(&dir) {
                    let _ = std::fs::remove_dir_all(&dir);
                }
            }
        }
    }
}

/// 列出 `sessions/<项目>/<会话>` 两级结构下的全部会话目录。
fn list_session_dirs(sessions_root: &Path) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let Ok(projects) = std::fs::read_dir(sessions_root) else {
        return dirs;
    };
    for project in projects.flatten() {
        let project_path = project.path();
        if !project_path.is_dir() {
            continue;
        }
        if let Ok(sessions) = std::fs::read_dir(&project_path) {
            for session in sessions.flatten() {
                let session_path = session.path();
                if session_path.is_dir() {
                    dirs.push(session_path);
                }
            }
        }
    }
    dirs
}

/// 假模型脚本所需的输入输出路径。
struct Script {
    input_path: String,
    output_path: String,
}

/// 假服务记录的单次 `/v1/chat/completions` 请求。
#[derive(Clone)]
struct RecordedRequest {
    tools: Vec<String>,
    tool_messages: Vec<String>,
}

/// 内置的假 OpenAI 兼容 SSE 服务。
struct FakeOpenAiServer {
    port: u16,
    records: Arc<Mutex<Vec<RecordedRequest>>>,
    stop: Arc<AtomicBool>,
    accept_thread: Option<JoinHandle<()>>,
}

impl FakeOpenAiServer {
    fn start(script: Script) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("绑定假模型服务端口失败");
        let port = listener
            .local_addr()
            .expect("读取假模型服务端口失败")
            .port();
        listener
            .set_nonblocking(true)
            .expect("设置假模型服务为非阻塞失败");
        let records = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let stop_for_thread = Arc::clone(&stop);
        let records_for_thread = Arc::clone(&records);
        let accept_thread = thread::spawn(move || {
            while !stop_for_thread.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        handle_connection(stream, &script, &records_for_thread);
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => {
                        if stop_for_thread.load(Ordering::SeqCst) {
                            break;
                        }
                        thread::sleep(Duration::from_millis(5));
                    }
                }
            }
        });
        Self {
            port,
            records,
            stop,
            accept_thread: Some(accept_thread),
        }
    }

    fn port(&self) -> u16 {
        self.port
    }

    fn records(&self) -> Vec<RecordedRequest> {
        self.records
            .lock()
            .expect("读取假服务记录失败")
            .clone()
    }
}

impl Drop for FakeOpenAiServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.accept_thread.take() {
            let _ = handle.join();
        }
    }
}

fn handle_connection(
    mut stream: TcpStream,
    script: &Script,
    records: &Mutex<Vec<RecordedRequest>>,
) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));

    let Some((method, path, body)) = read_http_request(&mut stream) else {
        return;
    };
    let path_only = path.split('?').next().unwrap_or(&path);

    if method == "GET" && path_only.ends_with("/models") {
        let body = json!({
            "object": "list",
            "data": [{ "id": "fake-model", "object": "model" }],
        })
        .to_string();
        write_http_response(&mut stream, "200 OK", "application/json", body.as_bytes());
        return;
    }

    if method != "POST" || path_only != "/v1/chat/completions" {
        let body = json!({ "error": "not found" }).to_string();
        write_http_response(
            &mut stream,
            "404 Not Found",
            "application/json",
            body.as_bytes(),
        );
        return;
    }

    let request: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let tools: Vec<String> = request["tools"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|tool| {
                    tool["function"]["name"]
                        .as_str()
                        .or_else(|| tool["name"].as_str())
                        .map(str::to_string)
                })
                .collect()
        })
        .unwrap_or_default();
    let tool_messages: Vec<String> = request["messages"]
        .as_array()
        .map(|messages| {
            messages
                .iter()
                .filter(|message| message["role"].as_str() == Some("tool"))
                .map(|message| content_to_string(&message["content"]))
                .collect()
        })
        .unwrap_or_default();
    records
        .lock()
        .expect("写入假服务记录失败")
        .push(RecordedRequest {
            tools: tools.clone(),
            tool_messages: tool_messages.clone(),
        });

    let sse_body = build_sse_body(&tools, &tool_messages, script);
    write_http_response(
        &mut stream,
        "200 OK",
        "text/event-stream",
        sse_body.as_bytes(),
    );
}

/// 读取一个 HTTP/1.x 请求，返回方法、路径与请求体。
fn read_http_request(stream: &mut TcpStream) -> Option<(String, String, Vec<u8>)> {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        let read = stream.read(&mut chunk).ok()?;
        if read == 0 {
            return None;
        }
        buffer.extend_from_slice(&chunk[..read]);
        if let Some(position) = find_bytes(&buffer, b"\r\n\r\n") {
            break position;
        }
        if buffer.len() > 64 * 1024 {
            return None;
        }
    };
    let head = String::from_utf8_lossy(&buffer[..header_end]).into_owned();
    let mut lines = head.split("\r\n");
    let request_line = lines.next()?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next()?.to_string();
    let path = parts.next()?.to_string();
    let mut content_length = 0usize;
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("content-length") {
                content_length = value.trim().parse().unwrap_or(0);
            }
        }
    }
    let mut body = buffer[header_end + 4..].to_vec();
    while body.len() < content_length {
        let read = stream.read(&mut chunk).ok()?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..read]);
    }
    body.truncate(content_length);
    Some((method, path, body))
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn write_http_response(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

/// 把 OpenAI 消息的 content（字符串或内容片段数组）统一转成文本。
fn content_to_string(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts
            .iter()
            .map(|part| match part {
                Value::String(text) => text.clone(),
                other => other
                    .get("text")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .unwrap_or_else(|| other.to_string()),
            })
            .collect::<Vec<_>>()
            .join("\n"),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// 按请求中 `role:"tool"` 消息条数推进脚本并生成 SSE 正文。
fn build_sse_body(tools: &[String], tool_messages: &[String], script: &Script) -> String {
    let chunks = if tools.is_empty() {
        // DSH 的辅助请求（如标题生成）不带工具：直接文本回复，不推进工具脚本
        text_chunks("RustPS 端到端测试")
    } else {
        match tool_messages.len() {
            0 => {
                let arguments = json!({ "path": script.input_path.as_str() }).to_string();
                tool_call_chunks("call_0", "mcp__rustps__open_image", &arguments)
            }
            1 => {
                let arguments = json!({ "ev": 1.0 }).to_string();
                tool_call_chunks("call_1", "mcp__rustps__adjust_exposure", &arguments)
            }
            2 => {
                let arguments = json!({ "path": script.output_path.as_str() }).to_string();
                tool_call_chunks("call_2", "mcp__rustps__save_image", &arguments)
            }
            _ => text_chunks(FINAL_TEXT),
        }
    };
    let mut body = String::new();
    for chunk in chunks {
        body.push_str("data: ");
        body.push_str(&chunk.to_string());
        body.push_str("\n\n");
    }
    body.push_str("data: [DONE]\n\n");
    body
}

fn chunk_payload(delta: Value, finish_reason: Option<&str>) -> Value {
    json!({
        "id": "c1",
        "object": "chat.completion.chunk",
        "created": 1,
        "model": "fake-model",
        "choices": [{
            "index": 0,
            "delta": delta,
            "finish_reason": finish_reason,
        }],
    })
}

fn tool_call_chunks(call_id: &str, name: &str, arguments: &str) -> Vec<Value> {
    vec![
        chunk_payload(
            json!({
                "role": "assistant",
                "tool_calls": [{
                    "index": 0,
                    "id": call_id,
                    "type": "function",
                    "function": {
                        "name": name,
                        "arguments": arguments,
                    },
                }],
            }),
            None,
        ),
        chunk_payload(json!({}), Some("tool_calls")),
    ]
}

fn text_chunks(text: &str) -> Vec<Value> {
    vec![
        chunk_payload(json!({ "role": "assistant", "content": text }), None),
        chunk_payload(json!({}), Some("stop")),
    ]
}

fn yaml_single_quoted(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

/// 生成测试用的 DSH 补丁 YAML：fake provider、fake 默认模型与 rustps MCP 客户端。
fn build_patch_yaml(port: u16, rustps_bin: &Path) -> String {
    let command = yaml_single_quoted(&rustps_bin.to_string_lossy());
    format!(
        "\
- id: llm-pi-ai
  name: '@deepseek-ai/dsh-llm-pi-ai'
  config:
    providers:
      fake:
        api: openai-completions
        baseURL: http://127.0.0.1:{port}/v1
        apiKeyEnv: RUSTPS_DSH_E2E_KEY
        models:
          - id: fake-model
            name: Fake Model
            contextWindow: 128000
- id: agent-default-model
  name: '@deepseek-ai/dsh-agent-default-model'
  config:
    provider: fake
    model: fake-model
- insert:
    - id: mcp-rustps
      name: '@deepseek-ai/dsh-mcp-client'
      config:
        serverName: rustps
        transport: stdio
        command: {command}
        args: ['--mcp']
        failOnStartupError: true
        startupTimeoutMs: 15000
"
    )
}

/// 子进程守卫：未回收时 Drop 会终止整个进程组（含 dsh 拉起的 rustps --mcp）。
struct ChildGuard {
    child: Child,
    reaped: bool,
}

impl ChildGuard {
    fn kill_group(&mut self) {
        if self.reaped {
            return;
        }
        #[cfg(unix)]
        {
            let pid = self.child.id() as i32;
            // 子进程以 process_group(0) 启动，向负 pid 发送 SIGKILL 可一并结束其 MCP 子进程
            unsafe {
                kill(-pid, 9);
            }
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        self.reaped = true;
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if !self.reaped {
            self.kill_group();
        }
    }
}

#[cfg(unix)]
unsafe extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}

fn spawn_line_reader<R: Read + Send + 'static>(
    reader: R,
) -> (JoinHandle<()>, mpsc::Receiver<String>) {
    let (sender, receiver) = mpsc::channel();
    let handle = thread::spawn(move || {
        let reader = BufReader::new(reader);
        for line in reader.lines() {
            let Ok(line) = line else { break };
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    (handle, receiver)
}

fn drain_lines(receiver: &mpsc::Receiver<String>, deadline: Instant) -> Vec<String> {
    let mut lines = Vec::new();
    loop {
        match receiver.try_recv() {
            Ok(line) => {
                lines.push(line);
                continue;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => break,
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        match receiver.recv_timeout(remaining) {
            Ok(line) => lines.push(line),
            Err(_) => break,
        }
    }
    lines
}

struct DshRunResult {
    status: ExitStatus,
    stdout: String,
    stderr: String,
}

fn run_dsh(dsh: &Path, work_dir: &Path, patch_path: &Path, dsh_home: &Path) -> DshRunResult {
    let mut command = Command::new(dsh);
    command
        .arg("--profile")
        .arg("headless")
        .arg("--patch")
        .arg(patch_path)
        .arg("--json")
        .arg(TASK_PROMPT)
        .current_dir(work_dir)
        .env("DSH_HOME", dsh_home)
        .env("RUSTPS_DSH_E2E_KEY", "test")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }

    let mut child = command
        .spawn()
        .unwrap_or_else(|error| panic!("启动 dsh 失败（{dsh:?}）：{error}"));
    let stdout = child.stdout.take().expect("获取 dsh stdout 失败");
    let stderr = child.stderr.take().expect("获取 dsh stderr 失败");
    let (stdout_handle, stdout_rx) = spawn_line_reader(stdout);
    let (stderr_handle, stderr_rx) = spawn_line_reader(stderr);
    let mut guard = ChildGuard {
        child,
        reaped: false,
    };

    let deadline = Instant::now() + DSH_TIMEOUT;
    let status = loop {
        match guard.child.try_wait().expect("等待 dsh 退出失败") {
            Some(status) => {
                guard.reaped = true;
                break status;
            }
            None => {
                if Instant::now() >= deadline {
                    guard.kill_group();
                    let stderr_lines =
                        drain_lines(&stderr_rx, Instant::now() + Duration::from_secs(1));
                    panic!(
                        "dsh 执行超时（{} 秒），已终止子进程。stderr:\n{}",
                        DSH_TIMEOUT.as_secs(),
                        stderr_lines.join("\n")
                    );
                }
                thread::sleep(Duration::from_millis(50));
            }
        }
    };

    let drain_deadline = Instant::now() + Duration::from_secs(5);
    let stdout_lines = drain_lines(&stdout_rx, drain_deadline);
    let stderr_lines = drain_lines(&stderr_rx, drain_deadline);
    if stdout_handle.is_finished() {
        let _ = stdout_handle.join();
    }
    if stderr_handle.is_finished() {
        let _ = stderr_handle.join();
    }
    DshRunResult {
        status,
        stdout: stdout_lines.join("\n"),
        stderr: stderr_lines.join("\n"),
    }
}

fn parse_ndjson(stdout: &str) -> Vec<Value> {
    stdout
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                None
            } else {
                serde_json::from_str::<Value>(trimmed).ok()
            }
        })
        .collect()
}

/// 判断 `tool_result.result`（JSON 字符串或对象）是否带 `"ok":true`。
fn result_is_ok(result: &Value) -> bool {
    match result {
        Value::String(text) => match serde_json::from_str::<Value>(text) {
            Ok(parsed) => parsed.get("ok").and_then(Value::as_bool) == Some(true),
            Err(_) => text.contains("\"ok\":true"),
        },
        other => other.get("ok").and_then(Value::as_bool) == Some(true),
    }
}

fn content_has_ok_true(content: &str) -> bool {
    serde_json::from_str::<Value>(content)
        .map(|value| value.get("ok").and_then(Value::as_bool) == Some(true))
        .unwrap_or(false)
}

#[test]
fn dsh_registers_rustps_mcp_and_edits_image() {
    if std::env::var("RUSTPS_DSH_E2E").ok().as_deref() != Some("1") {
        println!("跳过：未设置 RUSTPS_DSH_E2E=1，不执行 DSH 端到端测试");
        return;
    }
    let Some(dsh) = find_dsh() else {
        println!("跳过：未找到 dsh 可执行文件（未设置 RUSTPS_DSH_BIN 且 PATH 中没有 dsh）");
        return;
    };

    let work = TempDir::new("work");
    let work_dir = work.path().to_path_buf();
    let input = work_dir.join("input.png");
    let output = work_dir.join("output.png");
    image::RgbImage::from_pixel(16, 16, image::Rgb([100, 100, 100]))
        .save(&input)
        .expect("写入输入 PNG 失败");

    let script = Script {
        input_path: input.to_string_lossy().into_owned(),
        output_path: output.to_string_lossy().into_owned(),
    };
    let server = FakeOpenAiServer::start(script);
    let dsh_home = DshHomeGuard::new();

    let patch_path = work_dir.join("rustps-mcp.patch.yml");
    let rustps_bin = PathBuf::from(env!("CARGO_BIN_EXE_rustps"));
    std::fs::write(&patch_path, build_patch_yaml(server.port(), &rustps_bin))
        .expect("写入 DSH 补丁 YAML 失败");

    let DshRunResult {
        status,
        stdout,
        stderr,
    } = run_dsh(&dsh, &work_dir, &patch_path, dsh_home.path());
    assert!(
        status.success() && status.code() == Some(0),
        "dsh 退出码应为 0，实际 {status:?}\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );

    let events = parse_ndjson(&stdout);

    let final_event = events
        .iter()
        .rev()
        .find(|event| event["type"].as_str() == Some("final"))
        .unwrap_or_else(|| {
            panic!("NDJSON 输出中没有 final 事件\nstdout:\n{stdout}\nstderr:\n{stderr}")
        });
    assert_eq!(
        final_event["reason"]["kind"].as_str(),
        Some("completed"),
        "final 事件 reason.kind 应为 completed：{final_event}"
    );
    assert_eq!(
        final_event["text"].as_str(),
        Some(FINAL_TEXT),
        "final 事件文本不符：{final_event}"
    );

    for tool in [
        "mcp__rustps__open_image",
        "mcp__rustps__adjust_exposure",
        "mcp__rustps__save_image",
    ] {
        let call = events
            .iter()
            .find(|event| {
                event["type"].as_str() == Some("tool_call")
                    && event["tool"].as_str() == Some(tool)
            })
            .unwrap_or_else(|| panic!("缺少 {tool} 的 tool_call 事件\nstdout:\n{stdout}"));
        let call_id = call["callId"]
            .as_str()
            .unwrap_or_else(|| panic!("tool_call 缺少 callId：{call}"));
        let result = events
            .iter()
            .find(|event| {
                event["type"].as_str() == Some("tool_result")
                    && event["callId"].as_str() == Some(call_id)
            })
            .unwrap_or_else(|| panic!("缺少 {tool} 对应的 tool_result（callId={call_id}）"));
        assert_eq!(
            result["status"].as_str(),
            Some("completed"),
            "{tool} 的 tool_result 状态应为 completed：{result}"
        );
        let result_value = result.get("result").unwrap_or(&Value::Null);
        assert!(
            result_is_ok(result_value),
            "{tool} 的 tool_result 未包含 ok:true：{result}"
        );
    }

    let recorded = server.records();
    let expected_tools: Vec<String> = RUSTPS_TOOLS
        .iter()
        .map(|name| format!("mcp__rustps__{name}"))
        .collect();
    let tools_complete = recorded
        .iter()
        .any(|request| expected_tools.iter().all(|tool| request.tools.contains(tool)));
    assert!(
        tools_complete,
        "假服务收到的 tools 数组未包含全部 7 个 mcp__rustps__ 工具；记录：{:?}",
        recorded
            .iter()
            .map(|request| request.tools.clone())
            .collect::<Vec<_>>()
    );
    let max_tool_messages = recorded
        .iter()
        .map(|request| request.tool_messages.len())
        .max()
        .unwrap_or(0);
    assert!(
        max_tool_messages >= 3,
        "假服务收到的 role:\"tool\" 消息不足 3 条：{max_tool_messages}"
    );
    let last_main = recorded
        .iter()
        .rev()
        .find(|request| !request.tools.is_empty())
        .expect("假服务没有收到携带工具的请求");
    for (index, content) in last_main.tool_messages.iter().take(3).enumerate() {
        assert!(
            content_has_ok_true(content),
            "假服务记录的第 {} 条 role:\"tool\" 消息不含 ok:true：{content}",
            index + 1
        );
    }

    assert!(output.exists(), "输出图片不存在：{}", output.display());
    let decoded = image::open(&output).expect("输出图片无法解码");
    assert_eq!(decoded.width(), 16, "输出图片宽度应为 16");
    assert_eq!(decoded.height(), 16, "输出图片高度应为 16");
    let rgb = decoded.to_rgb8();
    for (x, y, pixel) in rgb.enumerate_pixels() {
        assert!(
            pixel[0] > 100,
            "输出像素 ({x},{y}) 的 R 通道 {} 未大于输入 100",
            pixel[0]
        );
        assert!(
            pixel[1] > 100,
            "输出像素 ({x},{y}) 的 G 通道 {} 未大于输入 100",
            pixel[1]
        );
        assert!(
            pixel[2] > 100,
            "输出像素 ({x},{y}) 的 B 通道 {} 未大于输入 100",
            pixel[2]
        );
    }

    let excerpt: Vec<String> = events
        .iter()
        .filter(|event| {
            matches!(
                event["type"].as_str(),
                Some("tool_call") | Some("tool_result") | Some("final")
            )
        })
        .map(Value::to_string)
        .collect();
    println!(
        "DSH 端到端测试通过，关键 NDJSON 事件：\n{}",
        excerpt.join("\n")
    );
}
