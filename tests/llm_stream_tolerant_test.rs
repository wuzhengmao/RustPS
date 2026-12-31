use rustps::llm::client::SseAccumulator;

#[test]
fn sse_ignores_usage_only_chunk() {
    let mut accumulator = SseAccumulator::new();
    let mut deltas = Vec::new();
    {
        let mut on_delta = |s: &str| deltas.push(s.to_string());
        accumulator
            .push_line(
                "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":10,\"completion_tokens\":5,\"total_tokens\":15}}",
                &mut on_delta,
            )
            .expect("usage-only 控制帧应被忽略");
    }
    assert!(deltas.is_empty(), "控制帧不应触发增量回调：{deltas:?}");

    let mut on_delta = |s: &str| deltas.push(s.to_string());
    accumulator
        .push_line(
            "data: {\"choices\":[{\"delta\":{\"content\":\"你好\"}}]}",
            &mut on_delta,
        )
        .expect("正常帧应成功");
    let response = accumulator.finish().expect("应返回完整响应");
    assert_eq!(deltas, vec!["你好".to_string()]);
    assert_eq!(response.content.as_deref(), Some("你好"));
}

#[test]
fn sse_ignores_null_choices_chunk() {
    let mut accumulator = SseAccumulator::new();
    let mut deltas = Vec::new();
    let mut on_delta = |s: &str| deltas.push(s.to_string());

    accumulator
        .push_line("data: {\"choices\":null,\"id\":\"x\"}", &mut on_delta)
        .expect("choices 为 null 的保活帧应被忽略");
    assert!(deltas.is_empty(), "保活帧不应触发增量回调：{deltas:?}");

    let error = accumulator.finish().expect_err("仅有控制帧时应视为空流");
    assert!(error.contains("流式响应为空"), "{error}");
}

#[test]
fn sse_surfaces_error_object() {
    let mut accumulator = SseAccumulator::new();
    let mut deltas = Vec::new();
    let mut on_delta = |s: &str| deltas.push(s.to_string());

    let error = accumulator
        .push_line(
            "data: {\"error\":{\"message\":\"This model does not support image input\",\"type\":\"invalid_request_error\"}}",
            &mut on_delta,
        )
        .expect_err("error 对象帧应报错");
    assert!(error.starts_with("LLM 流式响应错误"), "{error}");
    assert!(error.contains("does not support image input"), "{error}");
    assert!(deltas.is_empty(), "错误帧不应触发增量回调");
}

#[test]
fn sse_surfaces_error_string() {
    let mut accumulator = SseAccumulator::new();
    let mut on_delta = |_: &str| {};

    let error = accumulator
        .push_line("data: {\"error\":\"上游模型不可用\"}", &mut on_delta)
        .expect_err("error 字符串帧应报错");
    assert!(error.contains("LLM 流式响应错误"), "{error}");
    assert!(error.contains("上游模型不可用"), "{error}");
}

#[test]
fn sse_truncates_long_error_payload() {
    let long_message = "A".repeat(2000);
    let line = format!(
        "data: {}",
        serde_json::json!({"error": {"message": long_message, "code": 500}})
    );
    let mut accumulator = SseAccumulator::new();
    let mut on_delta = |_: &str| {};

    let error = accumulator
        .push_line(&line, &mut on_delta)
        .expect_err("超长错误应报错");
    assert!(error.starts_with("LLM 流式响应错误"), "{error}");
    assert!(
        error.chars().count() < 320,
        "错误串应被截断到 200 字符摘要量级，实际长度 {}",
        error.chars().count()
    );
}

#[test]
fn sse_still_reports_missing_choices_key() {
    let mut accumulator = SseAccumulator::new();
    let mut on_delta = |_: &str| {};

    let error = accumulator
        .push_line("data: {\"foo\":1}", &mut on_delta)
        .expect_err("缺少 choices 键应报错");
    assert!(error.contains("choices[0]"), "{error}");

    let error = accumulator
        .push_line("data: {\"choices\":[\"x\"]}", &mut on_delta)
        .expect_err("choices 首项不是对象应报错");
    assert!(error.contains("choices[0]"), "{error}");
}

#[test]
fn sse_usage_chunk_after_finish_reason_is_harmless() {
    let mut accumulator = SseAccumulator::new();
    let mut deltas = Vec::new();
    let mut on_delta = |s: &str| deltas.push(s.to_string());

    for line in [
        "data: {\"choices\":[{\"delta\":{\"content\":\"好\"},\"finish_reason\":null}]}",
        "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}",
        "data: {\"choices\":[],\"usage\":{\"total_tokens\":3}}",
        "data: [DONE]",
    ] {
        accumulator
            .push_line(line, &mut on_delta)
            .expect("每一帧都应成功");
    }

    assert_eq!(deltas, vec!["好".to_string()]);
    let response = accumulator.finish().expect("应返回完整响应");
    assert_eq!(response.content.as_deref(), Some("好"));
    assert!(response.tool_calls.is_empty());
}
