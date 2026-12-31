use rustps::llm::failure_hint;

#[test]
fn hint_absent_without_image() {
    assert!(
        failure_hint("LLM 请求失败：HTTP 状态码 400，响应：…", false).is_none(),
        "未发送图片时不应追加提示"
    );
}

#[test]
fn hint_present_for_http_status_error() {
    let hint = failure_hint("LLM 请求失败：HTTP 状态码 400，响应：…", true)
        .expect("发送图片且 HTTP 状态错误时应给出提示");
    assert!(hint.contains("支持视觉"), "提示应引导关闭「支持视觉」：{hint}");
}

#[test]
fn hint_present_for_stream_and_sse_errors() {
    for error in [
        "LLM 流式响应错误：bad request",
        "SSE 响应缺少 choices[0]",
        "流式响应为空",
    ] {
        let hint = failure_hint(error, true).unwrap_or_else(|| panic!("应给出提示：{error}"));
        assert!(hint.contains("支持视觉"), "{error} -> {hint}");
    }
}

#[test]
fn hint_absent_for_network_or_unknown_errors() {
    for error in [
        "LLM 网络请求失败：timeout",
        "读取 LLM 响应失败：eof",
        "尚未配置模型 API Key",
    ] {
        assert!(
            failure_hint(error, true).is_none(),
            "网络或未知错误不应给出视觉提示：{error}"
        );
    }
}
