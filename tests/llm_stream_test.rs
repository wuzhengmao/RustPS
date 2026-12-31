use std::cell::Cell;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use rustps::llm::{
    CANCELED_MESSAGE, ChatMessage, SseAccumulator, ToolCall, chat_completion_stream,
    parse_sse_response, sse_data_payload,
};
use rustps::mcp::llm_tools;
use rustps::settings::LlmConfig;
use serde_json::{Value, json};

fn read_http_request(stream: &mut TcpStream) -> String {
    let mut buffer = Vec::new();
    let mut chunk = [0_u8; 1024];
    let header_end = loop {
        let read = stream.read(&mut chunk).expect("read request");
        if read == 0 {
            return String::from_utf8_lossy(&buffer).to_string();
        }
        buffer.extend_from_slice(&chunk[..read]);
        if let Some(position) = buffer.windows(4).position(|window| window == b"\r\n\r\n") {
            break position + 4;
        }
    };
    let headers = String::from_utf8_lossy(&buffer[..header_end]).to_string();
    let content_length = headers
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            if name.eq_ignore_ascii_case("content-length") {
                value.trim().parse::<usize>().ok()
            } else {
                None
            }
        })
        .unwrap_or(0);
    while buffer.len() - header_end < content_length {
        let read = stream.read(&mut chunk).expect("read body");
        if read == 0 {
            break;
        }
        buffer.extend_from_slice(&chunk[..read]);
    }
    String::from_utf8_lossy(&buffer).to_string()
}

fn spawn_fake_sse_server(
    status_line: &str,
    content_type: &str,
    body: &str,
) -> (String, Arc<Mutex<Option<String>>>, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind fake server");
    let address = listener.local_addr().expect("server address");
    let response = format!(
        "HTTP/1.1 {status_line}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.as_bytes().len()
    );
    let captured = Arc::new(Mutex::new(None));
    let captured_clone = Arc::clone(&captured);
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept request");
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        stream
            .set_write_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let request = read_http_request(&mut stream);
        *captured_clone.lock().unwrap() = Some(request);
        stream.write_all(response.as_bytes()).unwrap();
        stream.flush().unwrap();
    });
    (format!("http://{address}/v1"), captured, handle)
}

fn parse_request(raw: &str) -> (String, String, Value) {
    let (head, body) = raw.split_once("\r\n\r\n").expect("HTTP head separator");
    let mut lines = head.lines();
    let request_line = lines.next().expect("request line").to_string();
    let headers = lines.collect::<Vec<_>>().join("\n");
    let json: Value = serde_json::from_str(body).expect("JSON request body");
    (request_line, headers, json)
}

fn test_config(base_url: &str, api_key: &str) -> LlmConfig {
    LlmConfig {
        base_url: base_url.to_string(),
        model: "gpt-test".to_string(),
        api_key: api_key.to_string(),
    }
}

fn sse_chunk(delta: Value) -> String {
    format!("data: {}", json!({ "choices": [{ "delta": delta }] }))
}

#[test]
fn sse_data_payload_extracts_data_lines() {
    assert_eq!(sse_data_payload("data: {\"a\":1}"), Some("{\"a\":1}"));
    assert_eq!(sse_data_payload("data: [DONE]\r"), Some("[DONE]"));
    assert_eq!(sse_data_payload("data: [DONE]\n"), Some("[DONE]"));
    assert_eq!(sse_data_payload("data:"), Some(""));
    assert_eq!(sse_data_payload("data:   "), Some(""));
    assert_eq!(sse_data_payload("  data: hello  "), Some("hello"));
    assert_eq!(sse_data_payload(": keepalive"), None);
    assert_eq!(sse_data_payload("event: message"), None);
    assert_eq!(sse_data_payload("id: 42"), None);
    assert_eq!(sse_data_payload(""), None);
    assert_eq!(sse_data_payload("   "), None);
}

#[test]
fn sse_accumulator_collects_text_deltas() {
    let mut accumulator = SseAccumulator::new();
    let mut deltas = Vec::new();
    let mut on_delta = |delta: &str| deltas.push(delta.to_string());

    let first = sse_chunk(json!({ "content": "你好", "finish_reason": null }));
    let second = format!(
        "data: {}",
        json!({
            "choices": [
                { "delta": { "content": "，世界" }, "finish_reason": "stop" }
            ]
        })
    );
    accumulator.push_line(&first, &mut on_delta).expect("第一行应成功");
    accumulator.push_line(&second, &mut on_delta).expect("第二行应成功");
    assert!(!accumulator.is_done());

    let response = accumulator.finish().expect("应返回完整响应");
    assert_eq!(deltas, vec!["你好".to_string(), "，世界".to_string()]);
    assert_eq!(response.content.as_deref(), Some("你好，世界"));
    assert!(response.tool_calls.is_empty());
}

#[test]
fn sse_accumulator_merges_tool_call_fragments() {
    let mut accumulator = SseAccumulator::new();
    let mut on_delta = |_: &str| panic!("工具调用分片不应触达文本增量回调");

    let first = sse_chunk(json!({
        "tool_calls": [
            {
                "index": 0,
                "id": "call_1",
                "type": "function",
                "function": { "name": "adjust_exposure", "arguments": "{\"ev\":" }
            }
        ]
    }));
    let second = sse_chunk(json!({
        "tool_calls": [
            {
                "index": 0,
                "function": { "arguments": "1.0}" }
            }
        ]
    }));
    accumulator.push_line(&first, &mut on_delta).expect("首片应成功");
    accumulator
        .push_line(&second, &mut on_delta)
        .expect("后续分片应成功");

    let response = accumulator.finish().expect("应返回完整响应");
    assert_eq!(response.content, None);
    assert_eq!(
        response.tool_calls,
        vec![ToolCall {
            id: "call_1".to_string(),
            name: "adjust_exposure".to_string(),
            arguments: "{\"ev\":1.0}".to_string(),
        }]
    );
}

#[test]
fn sse_accumulator_supports_multiple_tool_calls() {
    let mut accumulator = SseAccumulator::new();
    let mut on_delta = |_: &str| {};

    let chunks = [
        sse_chunk(json!({
            "tool_calls": [{
                "index": 0,
                "id": "call_0",
                "function": { "name": "adjust_exposure", "arguments": "{\"ev\":" }
            }]
        })),
        sse_chunk(json!({
            "tool_calls": [{
                "index": 1,
                "id": "call_1",
                "function": { "name": "rotate", "arguments": "{\"deg" }
            }]
        })),
        sse_chunk(json!({
            "tool_calls": [{
                "index": 0,
                "function": { "arguments": "1.0}" }
            }]
        })),
        sse_chunk(json!({
            "tool_calls": [{
                "index": 1,
                "function": { "arguments": "rees\":90}" }
            }]
        })),
    ];
    for chunk in &chunks {
        accumulator.push_line(chunk, &mut on_delta).expect("分片应成功");
    }

    let response = accumulator.finish().expect("应返回完整响应");
    assert_eq!(response.content, None);
    assert_eq!(
        response.tool_calls,
        vec![
            ToolCall {
                id: "call_0".to_string(),
                name: "adjust_exposure".to_string(),
                arguments: "{\"ev\":1.0}".to_string(),
            },
            ToolCall {
                id: "call_1".to_string(),
                name: "rotate".to_string(),
                arguments: "{\"degrees\":90}".to_string(),
            },
        ]
    );
}

#[test]
fn sse_accumulator_reports_malformed_chunk() {
    let mut accumulator = SseAccumulator::new();
    let mut on_delta = |_: &str| {};
    let error = accumulator
        .push_line("data: {oops", &mut on_delta)
        .expect_err("非法 JSON 应报错");
    assert!(error.contains("SSE 行不是合法 JSON"), "{error}");

    let mut accumulator = SseAccumulator::new();
    let error = accumulator
        .push_line("data: {\"foo\":1}", &mut on_delta)
        .expect_err("缺少 choices 应报错");
    assert!(error.contains("choices[0]"), "{error}");

    // v0.2.4 起：`choices` 为空数组的帧（usage/保活控制帧）应被忽略而不是中断整条流。
    let mut accumulator = SseAccumulator::new();
    accumulator
        .push_line("data: {\"choices\":[]}", &mut on_delta)
        .expect("空 choices 控制帧应被忽略");
    let error = accumulator
        .finish()
        .expect_err("仅有控制帧时仍是空流");
    assert!(error.contains("流式响应为空"), "{error}");

    let mut accumulator = SseAccumulator::new();
    accumulator
        .push_line("data: {\"choices\":null}", &mut on_delta)
        .expect("choices 为 null 的控制帧应被忽略");
}

#[test]
fn sse_accumulator_requires_non_empty_stream() {
    let error = SseAccumulator::new()
        .finish()
        .expect_err("空流应报错");
    assert!(error.contains("流式响应为空"), "{error}");

    let mut accumulator = SseAccumulator::new();
    let mut on_delta = |_: &str| {};
    accumulator.push_line(": ping", &mut on_delta).unwrap();
    accumulator.push_line("", &mut on_delta).unwrap();
    accumulator.push_line("event: message", &mut on_delta).unwrap();
    accumulator.push_line("data: [DONE]", &mut on_delta).unwrap();
    let error = accumulator.finish().expect_err("仅注释与空行应视为空流");
    assert!(error.contains("流式响应为空"), "{error}");
}

#[test]
fn parse_sse_response_emits_deltas_and_returns_response() {
    let body = "\
: keepalive
event: message
data: {\"choices\":[{\"delta\":{\"content\":\"你好\"}}]}
data: {\"choices\":[{\"delta\":{\"content\":\"，世界\"}}]}
data: [DONE]
data: {\"choices\":[{\"delta\":{\"content\":\"不应处理\"}}]}
";
    let mut deltas = Vec::new();
    let response = parse_sse_response(body, &mut |delta| deltas.push(delta.to_string()))
        .expect("SSE 文本应解析成功");
    assert_eq!(deltas, vec!["你好".to_string(), "，世界".to_string()]);
    assert_eq!(response.content.as_deref(), Some("你好，世界"));
    assert!(response.tool_calls.is_empty());
}

#[test]
fn chat_completion_stream_sends_stream_true_and_parses_sse() {
    let sse = format!(
        "{}\n\n{}\n\ndata: [DONE]\n\n",
        sse_chunk(json!({ "content": "你好" })),
        sse_chunk(json!({ "content": "，世界" }))
    );
    let (base_url, captured, handle) =
        spawn_fake_sse_server("200 OK", "text/event-stream", &sse);
    let config = test_config(&format!("{base_url}/"), "test-key");
    let messages = vec![ChatMessage::system("系统提示"), ChatMessage::user("你好")];
    let tools = llm_tools();
    let mut deltas = Vec::new();
    let response = chat_completion_stream(
        &config,
        &messages,
        &tools,
        &mut |delta| deltas.push(delta.to_string()),
        &|| false,
    )
    .expect("流式请求应成功");
    handle.join().expect("server thread");

    assert_eq!(deltas, vec!["你好".to_string(), "，世界".to_string()]);
    assert_eq!(response.content.as_deref(), Some("你好，世界"));
    assert!(response.tool_calls.is_empty());

    let raw = captured.lock().unwrap().take().expect("captured request");
    let (request_line, headers, body) = parse_request(&raw);
    assert!(
        request_line.starts_with("POST /v1/chat/completions "),
        "request line: {request_line}"
    );
    let lower_headers = headers.to_ascii_lowercase();
    assert!(
        lower_headers.contains("authorization: bearer test-key"),
        "headers: {headers}"
    );
    assert_eq!(body["stream"], true);
    assert_eq!(body["model"], "gpt-test");
    assert_eq!(body["tools"].as_array().map(Vec::len), Some(rustps::mcp::TOOL_NAMES.len()));
    assert_eq!(body["tool_choice"], "auto");
}

#[test]
fn chat_completion_stream_reports_http_error() {
    let (base_url, _captured, handle) =
        spawn_fake_sse_server("500 Internal Server Error", "text/plain", "boom");
    let config = test_config(&base_url, "test-key");
    let messages = vec![ChatMessage::user("你好")];
    let tools = llm_tools();
    let error = chat_completion_stream(
        &config,
        &messages,
        &tools,
        &mut |_| {},
        &|| false,
    )
    .expect_err("HTTP 500 应返回错误");
    handle.join().expect("server thread");
    assert!(error.contains("HTTP 状态码 500"), "{error}");
    assert!(error.contains("boom"), "{error}");
}

#[test]
fn chat_completion_stream_aborts_when_cancelled() {
    let sse = format!(
        "{}\n\n{}\n\ndata: [DONE]\n\n",
        sse_chunk(json!({ "content": "你好" })),
        sse_chunk(json!({ "content": "世界" }))
    );
    let (base_url, _captured, handle) =
        spawn_fake_sse_server("200 OK", "text/event-stream", &sse);
    let config = test_config(&base_url, "test-key");
    let messages = vec![ChatMessage::user("你好")];
    let tools = llm_tools();
    let cancel = Cell::new(false);
    let mut deltas = Vec::new();
    let result = chat_completion_stream(
        &config,
        &messages,
        &tools,
        &mut |delta| {
            deltas.push(delta.to_string());
            cancel.set(true);
        },
        &|| cancel.get(),
    );
    handle.join().expect("server thread");
    assert_eq!(result, Err(CANCELED_MESSAGE.to_string()));
    assert_eq!(deltas, vec!["你好".to_string()]);

    // 一开始就取消：不发起任何请求
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind listener");
    let address = listener.local_addr().expect("listener address");
    listener.set_nonblocking(true).expect("set nonblocking");
    let config = test_config(&format!("http://{address}/v1"), "test-key");
    let result = chat_completion_stream(&config, &messages, &tools, &mut |_| {}, &|| true);
    assert_eq!(result, Err(CANCELED_MESSAGE.to_string()));
    match listener.accept() {
        Err(error) if error.kind() == ErrorKind::WouldBlock => {}
        other => panic!("取消时不应发起请求，但服务端收到连接：{other:?}"),
    }
}
