//! 批量处理对话框：选择输入/输出目录、参数来源、文件名后缀，开始/取消并展示结果。

use std::path::Path;

use gpui::prelude::*;
use gpui::{
    ClickEvent, Context, Div, ElementId, Entity, FontWeight, IntoElement, MouseButton,
    SharedString, Stateful, Window, div, px, svg,
};

use crate::app::App;
use crate::batch::{BatchReport, BatchSource};
use crate::engine::RecipeId;
use crate::ui::text_input::TextInput;
use crate::ui::theme::Theme;
use crate::ui::tooltip::build_tooltip;

/// 批量对话框宽度（px）。
pub const BATCH_DIALOG_WIDTH: f32 = 520.0;
/// 批量对话框最大高度（px）。
pub const BATCH_DIALOG_MAX_HEIGHT: f32 = 560.0;
/// 文件名后缀输入框的占位文本。
pub const BATCH_SUFFIX_PLACEHOLDER: &str = "_edited";
/// 全屏遮罩元素 id。
pub const BATCH_OVERLAY_ID: &str = "batch-overlay";
/// 对话框元素 id。
pub const BATCH_DIALOG_ID: &str = "batch-dialog";
/// 输入目录路径文本 id。
pub const BATCH_INPUT_DIR_ID: &str = "batch-input-dir";
/// 选择输入目录按钮 id。
pub const BATCH_PICK_INPUT_ID: &str = "batch-pick-input";
/// 输出目录路径文本 id。
pub const BATCH_OUTPUT_DIR_ID: &str = "batch-output-dir";
/// 选择输出目录按钮 id。
pub const BATCH_PICK_OUTPUT_ID: &str = "batch-pick-output";
/// 文件名后缀输入框 id。
pub const BATCH_SUFFIX_INPUT_ID: &str = "batch-suffix-input";
/// 开始处理按钮 id。
pub const BATCH_START_ID: &str = "batch-start";
/// 取消按钮 id。
pub const BATCH_CANCEL_ID: &str = "batch-cancel";
/// 关闭按钮 id。
pub const BATCH_CLOSE_ID: &str = "batch-close";
/// 进度文本 id。
pub const BATCH_PROGRESS_ID: &str = "batch-progress";
/// 结果区 id。
pub const BATCH_RESULT_ID: &str = "batch-result";

const ICON_CLOSE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 16 16"><path d="M3.5 3.5l9 9M12.5 3.5l-9 9" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/></svg>"##;

/// 参数来源按钮元素 id：`batch-source-{id}`。
pub fn source_button_id(source: BatchSource) -> String {
    format!("batch-source-{}", source.id())
}

/// 进度文本：`已处理 {done} / {total}`。
pub fn progress_text(done: usize, total: usize) -> String {
    format!("已处理 {done} / {total}")
}

/// 结果汇总文本：整体错误优先原样返回，其次区分取消与完成。
pub fn report_text(report: &BatchReport) -> String {
    if let Some(error) = &report.error {
        return error.clone();
    }
    let succeeded = report.succeeded();
    let failed = report.failed();
    if report.canceled {
        format!("已取消：成功 {succeeded} 张，失败 {failed} 张")
    } else {
        format!("完成：成功 {succeeded} 张，失败 {failed} 张")
    }
}

/// 目录展示文本：未选择时显示「未选择」，否则显示路径。
pub fn dir_text(dir: Option<&Path>) -> String {
    match dir {
        None => "未选择".to_string(),
        Some(path) => path.to_string_lossy().into_owned(),
    }
}

fn source_label(source: BatchSource) -> String {
    match source {
        BatchSource::Current => "当前编辑参数".to_string(),
        BatchSource::Recipe(id) => id.label().to_string(),
    }
}

fn dir_line(
    id: &'static str,
    label: &'static str,
    path: Option<&Path>,
    palette: &'static Theme,
) -> Div {
    let color = if path.is_some() {
        palette.text
    } else {
        palette.text_muted
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .flex_1()
        .min_w(px(0.0))
        .child(
            div()
                .flex_shrink_0()
                .w(px(72.0))
                .text_sm()
                .text_color(palette.text_muted)
                .child(label),
        )
        .child(
            div()
                .id(id)
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .text_sm()
                .text_color(color)
                .child(dir_text(path)),
        )
}

fn action_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    palette: &'static Theme,
    cx: &mut Context<App>,
    on_click: impl Fn(&mut App, &mut Window, &mut Context<App>) + 'static,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    div()
        .id(id)
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .h(px(28.0))
        .px_3()
        .rounded_md()
        .bg(palette.surface)
        .border_1()
        .border_color(palette.border)
        .text_sm()
        .text_color(palette.text)
        .cursor_pointer()
        .hover(move |style| style.border_color(palette.accent).bg(palette.panel))
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            on_click(this, window, cx);
        }))
        .child(label)
}

fn source_button(
    source: BatchSource,
    selected: bool,
    running: bool,
    palette: &'static Theme,
    cx: &mut Context<App>,
) -> Stateful<Div> {
    let mut button = div()
        .id(source_button_id(source))
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .h(px(28.0))
        .px_3()
        .rounded_md()
        .border_1()
        .text_sm()
        .cursor_pointer()
        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
            this.set_batch_source(source, cx);
        }));
    if selected {
        button = button
            .border_color(palette.accent)
            .bg(palette.accent.opacity(0.18))
            .text_color(palette.accent);
    } else {
        button = button
            .border_color(palette.border)
            .bg(palette.surface)
            .text_color(palette.text)
            .hover(move |style| style.border_color(palette.accent).bg(palette.panel));
    }
    if running {
        button = button.opacity(0.45);
    }
    button.child(source_label(source))
}

/// 渲染批量处理对话框（全屏遮罩点击关闭，运行中不关闭）。
#[allow(clippy::too_many_arguments)]
pub fn render(
    input_dir: Option<&Path>,
    output_dir: Option<&Path>,
    source: BatchSource,
    suffix_input: &Entity<TextInput>,
    running: bool,
    progress: (usize, usize),
    report: Option<&BatchReport>,
    palette: &'static Theme,
    cx: &mut Context<App>,
) -> impl IntoElement + use<> {
    let scrim = palette.background.opacity(0.65);

    let mut close = div()
        .id(BATCH_CLOSE_ID)
        .flex()
        .items_center()
        .justify_center()
        .w(px(28.0))
        .h(px(28.0))
        .rounded_md()
        .tooltip(build_tooltip("关闭批量处理", palette))
        .child(
            svg()
                .data(ICON_CLOSE.as_bytes())
                .size(px(14.0))
                .text_color(palette.text),
        );
    if running {
        close = close.opacity(0.45);
    } else {
        close = close
            .cursor_pointer()
            .hover(move |style| style.bg(palette.surface))
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.close_batch(cx);
            }));
    }

    let header = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .w_full()
        .h(px(40.0))
        .px_4()
        .border_b_1()
        .border_color(palette.border)
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.text)
                .child("批量处理"),
        )
        .child(close);

    let mut content = div()
        .id("batch-content")
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .gap_3()
        .p_4()
        .overflow_y_scroll();

    let mut pick_input = action_button(
        BATCH_PICK_INPUT_ID,
        "选择…",
        palette,
        cx,
        |this, window, cx| {
            this.pick_batch_input_dir(window, cx);
        },
    );
    if running {
        pick_input = pick_input.opacity(0.45);
    }
    content = content.child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .w_full()
            .child(dir_line(BATCH_INPUT_DIR_ID, "输入目录", input_dir, palette))
            .child(pick_input),
    );

    let mut pick_output = action_button(
        BATCH_PICK_OUTPUT_ID,
        "选择…",
        palette,
        cx,
        |this, window, cx| {
            this.pick_batch_output_dir(window, cx);
        },
    );
    if running {
        pick_output = pick_output.opacity(0.45);
    }
    content = content.child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .w_full()
            .child(dir_line(
                BATCH_OUTPUT_DIR_ID,
                "输出目录",
                output_dir,
                palette,
            ))
            .child(pick_output),
    );

    let mut sources = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_2()
        .w_full()
        .child(source_button(
            BatchSource::Current,
            source == BatchSource::Current,
            running,
            palette,
            cx,
        ));
    for &recipe in RecipeId::ALL {
        let candidate = BatchSource::Recipe(recipe);
        sources = sources.child(source_button(
            candidate,
            source == candidate,
            running,
            palette,
            cx,
        ));
    }
    content = content.child(
        div()
            .flex()
            .flex_col()
            .gap_1()
            .w_full()
            .child(
                div()
                    .text_sm()
                    .text_color(palette.text_muted)
                    .child("参数来源"),
            )
            .child(sources),
    );

    content = content.child(
        div()
            .flex()
            .flex_col()
            .gap_1()
            .w_full()
            .child(
                div()
                    .text_sm()
                    .text_color(palette.text_muted)
                    .child("文件名后缀"),
            )
            .child(suffix_input.clone())
            .child(
                div()
                    .text_xs()
                    .text_color(palette.text_muted)
                    .child("输出文件名 = 原文件名 + 后缀，例如 IMG_0001_edited.jpg"),
            ),
    );

    if running {
        content = content.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .w_full()
                .child(
                    div()
                        .id(BATCH_PROGRESS_ID)
                        .flex_1()
                        .min_w(px(0.0))
                        .text_sm()
                        .text_color(palette.text)
                        .child(progress_text(progress.0, progress.1)),
                )
                .child(action_button(
                    BATCH_CANCEL_ID,
                    "取消",
                    palette,
                    cx,
                    |this, _window, cx| {
                        this.cancel_batch(cx);
                    },
                )),
        );
    } else {
        content = content.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .w_full()
                .child(action_button(
                    BATCH_START_ID,
                    "开始处理",
                    palette,
                    cx,
                    |this, window, cx| {
                        this.start_batch(window, cx);
                    },
                )),
        );
    }

    if let Some(report) = report {
        let mut result = div()
            .id(BATCH_RESULT_ID)
            .flex()
            .flex_col()
            .gap_1()
            .w_full()
            .text_sm()
            .text_color(palette.text)
            .child(report_text(report));
        for item in report.items.iter().filter(|item| !item.ok).take(3) {
            let name = item
                .input
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| item.input.to_string_lossy().into_owned());
            let error = item.error.as_deref().unwrap_or("");
            result = result.child(
                div()
                    .text_xs()
                    .text_color(palette.danger)
                    .child(format!("{name}：{error}")),
            );
        }
        content = content.child(result);
    }

    let panel = div()
        .id(BATCH_DIALOG_ID)
        .flex()
        .flex_col()
        .w(px(BATCH_DIALOG_WIDTH))
        .max_h(px(BATCH_DIALOG_MAX_HEIGHT))
        .rounded_lg()
        .bg(palette.panel)
        .border_1()
        .border_color(palette.border)
        .shadow_lg()
        .overflow_hidden()
        .text_color(palette.text)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(header)
        .child(content);

    div()
        .id(BATCH_OVERLAY_ID)
        .occlude()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(scrim)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                this.close_batch(cx);
            }),
        )
        .child(panel)
}
