use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use rustps::llm::{list_models, parse_models_response};
use rustps::settings::LlmConfig;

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

fn test_config(base_url: &str, api_key: &str) -> LlmConfig {
    LlmConfig {
        base_url: base_url.to_string(),
        model: "gpt-test".to_string(),
        api_key: api_key.to_string(),
    }
}

#[test]
fn parse_models_response_extracts_ids_in_order() {
    let body = r#"{
        "object": "list",
        "data": [
            {"id": "gpt-4o", "object": "model"},
            {"id": "gpt-4o-mini"},
            {"name": "缺少 id"},
            {"id": ""},
            {"id": 42},
            {"id": "deepseek-chat"}
        ]
    }"#;
    let ids = parse_models_response(body).expect("解析应成功");
    assert_eq!(ids, vec!["gpt-4o", "gpt-4o-mini", "deepseek-chat"]);
    assert_eq!(
        parse_models_response(r#"{"data":[]}"#).unwrap(),
        Vec::<String>::new()
    );
}

#[test]
fn parse_models_response_reports_invalid_json_and_missing_data() {
    let invalid = parse_models_response("not a json response").expect_err("非法 JSON 应失败");
    assert!(
        invalid.starts_with("模型列表响应不是合法 JSON："),
        "{invalid}"
    );

    for body in [
        r#"{"object":"list"}"#,
        r#"{"data":{}}"#,
        r#"{"data":null}"#,
        r#"{"data":"list"}"#,
    ] {
        let error = parse_models_response(body).expect_err("缺少 data 数组应失败");
        assert_eq!(error, "模型列表响应缺少 data 数组", "body: {body}");
    }
}

#[test]
fn list_models_requests_get_models_with_bearer() {
    let (base_url, captured, handle) = spawn_fake_server(
        "200 OK",
        r#"{"object":"list","data":[{"id":"gpt-4o"},{"id":"deepseek-chat"}]}"#,
    );
    let cfg = test_config(&format!("{base_url}/"), "sk-list-key");
    let models = list_models(&cfg).expect("list_models 应成功");
    handle.join().expect("server thread");
    assert_eq!(models, vec!["gpt-4o".to_string(), "deepseek-chat".to_string()]);

    let raw = captured.lock().unwrap().take().expect("captured request");
    let head = raw.split("\r\n\r\n").next().unwrap_or("");
    let mut lines = head.lines();
    let request_line = lines.next().expect("request line");
    assert!(
        request_line.starts_with("GET /v1/models "),
        "request line: {request_line}"
    );
    let lower_headers = lines.collect::<Vec<_>>().join("\n").to_ascii_lowercase();
    assert!(
        lower_headers.contains("authorization: bearer sk-list-key"),
        "headers: {lower_headers}"
    );
}

#[test]
fn list_models_reports_http_error_with_body_snippet() {
    let long_body = format!("error-body-{}", "x".repeat(400));
    let (base_url, _captured, handle) = spawn_fake_server("401 Unauthorized", &long_body);
    let secret = "sk-secret-key-list";
    let error = list_models(&test_config(&base_url, secret)).expect_err("HTTP 401 应失败");
    handle.join().expect("server thread");
    assert!(
        error.starts_with("获取模型列表失败：HTTP 状态码 401"),
        "{error}"
    );
    assert!(error.contains("error-body-"), "{error}");
    assert!(
        !error.contains(&"x".repeat(301)),
        "响应正文应截断到 300 字符以内：{error}"
    );
    assert!(!error.contains(secret), "错误消息不得包含 API Key：{error}");
}

#[test]
fn list_models_reports_network_error() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let address = listener.local_addr().expect("address");
    drop(listener);
    let secret = "sk-network-list-secret";
    let error = list_models(&test_config(&format!("http://{address}/v1"), secret))
        .expect_err("关闭的端口应失败");
    assert!(
        error.starts_with("获取模型列表网络请求失败："),
        "{error}"
    );
    assert!(!error.contains(secret), "错误消息不得包含 API Key：{error}");
}

#[test]
fn list_models_reports_missing_api_key_before_network() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let base_url = format!("http://{}/v1", listener.local_addr().unwrap());
    for api_key in ["", "   "] {
        let error = list_models(&test_config(&base_url, api_key)).expect_err("缺少 API Key 应失败");
        assert!(error.starts_with("未配置 LLM API Key"), "{error}");
        assert!(listener.accept().is_err(), "不应发起任何网络连接");
    }
}
