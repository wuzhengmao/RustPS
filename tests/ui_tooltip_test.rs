use rustps::ui::tooltip::{
    SHORTCUT_OPEN, SHORTCUT_REDO, SHORTCUT_SAVE, SHORTCUT_UNDO, shortcut_text, tooltip_label,
    tooltip_text,
};

#[test]
fn tooltip_label_includes_shortcut() {
    assert_eq!(tooltip_label("撤销", Some("Ctrl+Z")), "撤销 (Ctrl+Z)");
    assert_eq!(tooltip_label("重做", Some("Ctrl+Y")), "重做 (Ctrl+Y)");
    assert_eq!(
        tooltip_label("打开图片", Some("Ctrl+O")),
        "打开图片 (Ctrl+O)"
    );
    assert_eq!(
        tooltip_label("保存图片", Some("Ctrl+S")),
        "保存图片 (Ctrl+S)"
    );
}

#[test]
fn tooltip_label_without_shortcut() {
    assert_eq!(tooltip_label("设置", None), "设置");
    assert_eq!(tooltip_label("最小化", None), "最小化");
    assert_eq!(tooltip_label("最大化", None), "最大化");
    assert_eq!(tooltip_label("还原", None), "还原");
    assert_eq!(tooltip_label("关闭", None), "关闭");
    // 空字符串快捷键视为无快捷键。
    assert_eq!(tooltip_label("基础", Some("")), "基础");
}

#[test]
fn tooltip_shortcuts_match_key_bindings() {
    // 与 main.rs 绑定的全局快捷键一致。
    assert_eq!(SHORTCUT_UNDO, "Ctrl+Z");
    assert_eq!(SHORTCUT_REDO, "Ctrl+Y");
    assert_eq!(SHORTCUT_OPEN, "Ctrl+O");
    assert_eq!(SHORTCUT_SAVE, "Ctrl+S");

    assert_eq!(tooltip_text("撤销", Some(SHORTCUT_UNDO)), "撤销 (Ctrl+Z)");
    assert_eq!(tooltip_text("重做", Some(SHORTCUT_REDO)), "重做 (Ctrl+Y)");
    assert_eq!(
        tooltip_text("打开图片", Some(SHORTCUT_OPEN)),
        "打开图片 (Ctrl+O)"
    );
    assert_eq!(
        tooltip_text("保存图片", Some(SHORTCUT_SAVE)),
        "保存图片 (Ctrl+S)"
    );
    assert_eq!(tooltip_text("设置", None), "设置");

    #[cfg(not(target_os = "macos"))]
    {
        assert_eq!(shortcut_text(SHORTCUT_UNDO), "Ctrl+Z");
        assert_eq!(shortcut_text("Ctrl+Shift+Z"), "Ctrl+Shift+Z");
        assert_eq!(shortcut_text(""), "");
    }
}
