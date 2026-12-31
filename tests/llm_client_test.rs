use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use rustps::llm::{ChatMessage, ChatModel, ChatResponse, OpenAiClient, ToolCall, chat_completion};
use rustps::mcp::llm_tools;
use rustps::settings::LlmConfig;
use serde_json::Value;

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

fn spawn_fake_server(
    status_line: &str,
    body: &str,
) -> (String, Arc<Mutex<Option<String>>>, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind fake server");
    let address = listener.local_addr().expect("server address");
    let response = format!(
        "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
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

#[test]
fn client_request_uses_openai_chat_completions() {
    let (base_url, captured, handle) = spawn_fake_server(
        "200 OK",
        r#"{"choices":[{"message":{"role":"assistant","content":"ok"}}]}"#,
    );
    let cfg = test_config(&format!("{base_url}/"), "test-key");
    let messages = vec![ChatMessage::system("系统提示"), ChatMessage::user("你好")];
    let tools = llm_tools();
    let client = OpenAiClient::new();
    let response = client
        .complete(&cfg, &messages, &tools)
        .expect("request should succeed");
    handle.join().expect("server thread");
    assert_eq!(response, ChatResponse::text("ok"));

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
    assert!(
        lower_headers.contains("content-type: application/json"),
        "headers: {headers}"
    );
    assert_eq!(body["model"], "gpt-test");
    assert_eq!(body["tool_choice"], "auto");
    assert_eq!(body["messages"][0]["role"], "system");
    assert_eq!(body["messages"][0]["content"], "系统提示");
    assert_eq!(body["messages"][1]["role"], "user");
    assert_eq!(body["messages"][1]["content"], "你好");
    let tools = body["tools"].as_array().expect("tools array");
    assert_eq!(tools.len(), rustps::mcp::TOOL_NAMES.len());
    assert_eq!(tools[0]["type"], "function");
    assert!(tools[0]["function"]["name"].is_string());
    assert_eq!(tools[0]["function"]["parameters"]["type"], "object");
}

#[test]
fn client_parses_tool_calls_response() {
    let body = r#"{
        "choices": [{
            "message": {
                "role": "assistant",
                "content": null,
                "tool_calls": [{
                    "id": "call_1",
                    "type": "function",
                    "function": {
                        "name": "adjust_exposure",
                        "arguments": "{\"ev\":1.5}"
                    }
                }]
            }
        }]
    }"#;
    let (base_url, _captured, handle) = spawn_fake_server("200 OK", body);
    let cfg = test_config(&base_url, "test-key");
    let response = chat_completion(&cfg, &[ChatMessage::user("hi")], &llm_tools())
        .expect("tool_calls response should parse");
    handle.join().expect("server thread");
    assert_eq!(response.content, None);
    assert_eq!(
        response.tool_calls,
        vec![ToolCall {
            id: "call_1".to_string(),
            name: "adjust_exposure".to_string(),
            arguments: "{\"ev\":1.5}".to_string(),
        }]
    );

    // 带文本 content 的响应也应保留文本
    let (base_url, _captured, handle) = spawn_fake_server(
        "200 OK",
        r#"{"choices":[{"message":{"role":"assistant","content":"  已完成  ","tool_calls":[]}}]}"#,
    );
    let response = chat_completion(
        &test_config(&base_url, "test-key"),
        &[ChatMessage::user("hi")],
        &[],
    )
    .expect("text response should parse");
    handle.join().expect("server thread");
    assert_eq!(response.content.as_deref(), Some("  已完成  "));
    assert!(response.tool_calls.is_empty());
}

#[test]
fn client_reports_http_error_with_body_snippet() {
    let long_body = format!("error-body-{}", "x".repeat(400));
    let (base_url, _captured, handle) = spawn_fake_server("401 Unauthorized", &long_body);
    let secret = "sk-secret-key-123456";
    let cfg = test_config(&base_url, secret);
    let error = chat_completion(&cfg, &[ChatMessage::user("hi")], &[])
        .expect_err("HTTP 401 should fail");
    handle.join().expect("server thread");
    assert!(error.contains("401"), "{error}");
    assert!(error.contains("error-body-"), "{error}");
    assert!(
        !error.contains(&"x".repeat(301)),
        "响应正文应截断到 300 字符以内：{error}"
    );
    assert!(!error.contains(secret), "错误消息不得包含 API Key：{error}");
}

#[test]
fn client_reports_invalid_json_response() {
    let (base_url, _captured, handle) = spawn_fake_server("200 OK", "not a json response");
    let error = chat_completion(
        &test_config(&base_url, "test-key"),
        &[ChatMessage::user("hi")],
        &[],
    )
    .expect_err("invalid JSON should fail");
    handle.join().expect("server thread");
    assert!(error.contains("JSON"), "{error}");
    assert!(error.contains("not a json response"), "{error}");
}

#[test]
fn client_reports_missing_choices() {
    let (base_url, _captured, handle) = spawn_fake_server(
        "200 OK",
        r#"{"id":"chatcmpl-1","object":"chat.completion"}"#,
    );
    let error = chat_completion(
        &test_config(&base_url, "test-key"),
        &[ChatMessage::user("hi")],
        &[],
    )
    .expect_err("missing choices should fail");
    handle.join().expect("server thread");
    assert!(error.contains("choices"), "{error}");
}

#[test]
fn client_reports_network_error() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let address = listener.local_addr().expect("address");
    drop(listener);
    let secret = "sk-network-secret";
    let cfg = test_config(&format!("http://{address}/v1"), secret);
    let error = chat_completion(&cfg, &[ChatMessage::user("hi")], &llm_tools())
        .expect_err("closed port should fail");
    assert!(
        error.contains("网络") || error.contains("请求失败"),
        "{error}"
    );
    assert!(!error.contains(secret), "错误消息不得包含 API Key：{error}");
}
