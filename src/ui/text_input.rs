//! 轻量单行文本输入组件：纯状态 `TextInputState` 与 GPUI 实体 `TextInput`。

use std::ops::Range;

use gpui::prelude::*;
use gpui::{
    App, Bounds, Context, CursorStyle, Element, ElementId, ElementInputHandler, Entity,
    EntityInputHandler, FocusHandle, Focusable, GlobalElementId, InspectorElementId, IntoElement,
    KeyDownEvent, LayoutId, MouseButton, MouseDownEvent, PaintQuad, Pixels, Point, Render,
    ShapedLine, SharedString, Style, TextRun, UTF16Selection, UnderlineStyle, Window, div, fill,
    point, px, relative,
};

use crate::app::{Redo, Undo};
use crate::ui::ai_settings::mask_secret;
use crate::ui::theme::Theme;

const BULLET_LEN: usize = '•'.len_utf8();
const LINE_HEIGHT: f32 = 20.0;
const MAX_TEXT_UNDO: usize = 50;

fn floor_char_boundary(text: &str, index: usize) -> usize {
    let mut index = index.min(text.len());
    while index > 0 && !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

fn ceil_char_boundary(text: &str, index: usize) -> usize {
    let mut index = index.min(text.len());
    while index < text.len() && !text.is_char_boundary(index) {
        index += 1;
    }
    index
}

fn normalize_replace_range(text: &str, range: Range<usize>) -> Range<usize> {
    let len = text.len();
    let mut start = range.start.min(len);
    let mut end = range.end.min(len);
    if end < start {
        std::mem::swap(&mut start, &mut end);
    }
    if start == end && !text.is_char_boundary(start) {
        let boundary = floor_char_boundary(text, start);
        return boundary..boundary;
    }
    let start = floor_char_boundary(text, start);
    let end = ceil_char_boundary(text, end);
    if end < start {
        start..start
    } else {
        start..end
    }
}

/// 与 GPUI 解耦的单行文本编辑状态，`cursor` 为字节下标且总在字符边界。
#[derive(Debug, Clone, Default)]
pub struct TextInputState {
    pub value: String,
    pub cursor: usize,
    undo_stack: Vec<(String, usize)>,
    redo_stack: Vec<(String, usize)>,
}

impl TextInputState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn set_value(&mut self, value: &str) {
        self.value = value.to_string();
        self.cursor = self.value.len();
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    fn snapshot(&self) -> (String, usize) {
        (self.value.clone(), self.cursor)
    }

    fn push_undo(&mut self) {
        if self.undo_stack.len() >= MAX_TEXT_UNDO {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.snapshot());
        self.redo_stack.clear();
    }

    /// 文本撤销：恢复上一个快照，当前内容进入重做栈。
    pub fn undo(&mut self) -> bool {
        let Some((value, cursor)) = self.undo_stack.pop() else {
            return false;
        };
        let current = self.snapshot();
        self.redo_stack.push(current);
        self.value = value;
        self.cursor = floor_char_boundary(&self.value, cursor);
        true
    }

    /// 文本重做：恢复被撤销的内容。
    pub fn redo(&mut self) -> bool {
        let Some((value, cursor)) = self.redo_stack.pop() else {
            return false;
        };
        let current = self.snapshot();
        if self.undo_stack.len() >= MAX_TEXT_UNDO {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(current);
        self.value = value;
        self.cursor = floor_char_boundary(&self.value, cursor);
        true
    }

    pub fn insert(&mut self, text: &str) {
        self.normalize_cursor();
        if text.is_empty() {
            return;
        }
        self.push_undo();
        let start = self.cursor;
        self.value.insert_str(start, text);
        self.cursor = start + text.len();
    }

    pub fn backspace(&mut self) {
        self.normalize_cursor();
        if self.cursor == 0 {
            return;
        }
        self.push_undo();
        let previous = self.value[..self.cursor]
            .char_indices()
            .next_back()
            .map(|(index, _)| index)
            .unwrap_or(0);
        self.value.replace_range(previous..self.cursor, "");
        self.cursor = previous;
    }

    pub fn delete(&mut self) {
        self.normalize_cursor();
        let Some(character) = self.value[self.cursor..].chars().next() else {
            return;
        };
        self.push_undo();
        let next = self.cursor + character.len_utf8();
        self.value.replace_range(self.cursor..next, "");
    }

    pub fn move_left(&mut self) {
        self.normalize_cursor();
        if self.cursor == 0 {
            return;
        }
        self.cursor = self.value[..self.cursor]
            .char_indices()
            .next_back()
            .map(|(index, _)| index)
            .unwrap_or(0);
    }

    pub fn move_right(&mut self) {
        self.normalize_cursor();
        if let Some(character) = self.value[self.cursor..].chars().next() {
            self.cursor += character.len_utf8();
        }
    }

    pub fn home(&mut self) {
        self.cursor = 0;
    }

    pub fn end(&mut self) {
        self.cursor = self.value.len();
    }

    pub fn clear(&mut self) {
        if !self.value.is_empty() {
            self.push_undo();
        }
        self.value.clear();
        self.cursor = 0;
    }

    pub fn text_range(&self) -> Range<usize> {
        self.cursor..self.cursor
    }

    /// 替换指定范围；越界自动 clamp，非字符边界放宽到字符边界或按空范围处理，永不 panic。
    pub fn replace_range(&mut self, range: Range<usize>, text: &str) {
        let normalized = normalize_replace_range(&self.value, range);
        self.push_undo();
        self.value.replace_range(normalized.clone(), text);
        self.cursor = (normalized.start + text.len()).min(self.value.len());
    }

    fn normalize_cursor(&mut self) {
        let cursor = self.cursor.min(self.value.len());
        self.cursor = floor_char_boundary(&self.value, cursor);
    }
}

type EnterCallback = Box<dyn Fn(&mut Window, &mut App) + 'static>;

/// GPUI 单行文本输入实体，支持输入法组合、方向键与 Enter 回调。
pub struct TextInput {
    id: SharedString,
    group: Option<SharedString>,
    state: TextInputState,
    placeholder: SharedString,
    masked: bool,
    disabled: bool,
    palette: &'static Theme,
    focus_handle: FocusHandle,
    marked_range: Option<Range<usize>>,
    last_layout: Option<ShapedLine>,
    last_bounds: Option<Bounds<Pixels>>,
    on_enter: Option<EnterCallback>,
}

impl TextInput {
    pub fn new(
        cx: &mut Context<Self>,
        id: impl Into<SharedString>,
        placeholder: impl Into<SharedString>,
        on_enter: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            group: None,
            state: TextInputState::new(),
            placeholder: placeholder.into(),
            masked: false,
            disabled: false,
            palette: &crate::ui::theme::LIGHT,
            focus_handle: cx.focus_handle(),
            marked_range: None,
            last_layout: None,
            last_bounds: None,
            on_enter: Some(Box::new(on_enter)),
        }
    }

    pub fn with_group(mut self, group: impl Into<SharedString>) -> Self {
        self.group = Some(group.into());
        self
    }

    pub fn with_masked(mut self, masked: bool) -> Self {
        self.masked = masked;
        self
    }

    pub fn value(&self) -> &str {
        self.state.value()
    }

    pub fn set_value(&mut self, value: &str, cx: &mut Context<Self>) {
        self.state.set_value(value);
        self.marked_range = None;
        self.last_layout = None;
        cx.notify();
    }

    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        if self.disabled != disabled {
            self.disabled = disabled;
            cx.notify();
        }
    }

    pub fn set_palette(&mut self, palette: &'static Theme, cx: &mut Context<Self>) {
        if self.palette != palette {
            self.palette = palette;
            cx.notify();
        }
    }

    pub fn handle(&self) -> FocusHandle {
        self.focus_handle.clone()
    }

    fn display_text(&self) -> String {
        if self.masked {
            mask_secret(&self.state.value)
        } else {
            self.state.value.clone()
        }
    }

    fn display_offset(&self, byte_offset: usize) -> usize {
        let clamped = floor_char_boundary(&self.state.value, byte_offset);
        if self.masked {
            self.state.value[..clamped].chars().count() * BULLET_LEN
        } else {
            clamped
        }
    }

    fn state_offset_from_display(&self, display_offset: usize) -> usize {
        if !self.masked {
            return floor_char_boundary(&self.state.value, display_offset);
        }
        let display = mask_secret(&self.state.value);
        let clamped = floor_char_boundary(&display, display_offset);
        let count = display[..clamped].chars().count();
        self.state
            .value
            .char_indices()
            .nth(count)
            .map(|(index, _)| index)
            .unwrap_or(self.state.value.len())
    }

    fn display_marked_range(&self) -> Option<Range<usize>> {
        let range = self.marked_range.as_ref()?;
        Some(self.display_offset(range.start)..self.display_offset(range.end))
    }

    fn display_cursor_offset(&self) -> usize {
        self.display_offset(self.state.cursor)
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;
        for character in self.state.value.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += character.len_utf16();
            utf8_offset += character.len_utf8();
        }
        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;
        for character in self.state.value.chars() {
            if utf8_count >= offset {
                break;
            }
            utf8_count += character.len_utf8();
            utf16_offset += character.len_utf16();
        }
        utf16_offset
    }

    fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        let start = self.offset_from_utf16(range.start);
        let end = self.offset_from_utf16(range.end);
        if end < start {
            end..start
        } else {
            start..end
        }
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        let start = self.offset_to_utf16(range.start);
        let end = self.offset_to_utf16(range.end);
        if end < start {
            end..start
        } else {
            start..end
        }
    }

    fn index_for_point(&self, position: Point<Pixels>) -> Option<usize> {
        let bounds = self.last_bounds.as_ref()?;
        let line = self.last_layout.as_ref()?;
        if line.text != self.display_text() {
            return None;
        }
        let local = bounds.localize(&position)?;
        let display_index = line.closest_index_for_x(local.x);
        Some(self.state_offset_from_display(display_index))
    }

    fn notify_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.notify_text_input_changed(&self.focus_handle);
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn notify_cursor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn apply_text_undo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.disabled && self.state.undo() {
            self.marked_range = None;
            self.last_layout = None;
            self.notify_changed(window, cx);
        }
    }

    fn apply_text_redo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.disabled && self.state.redo() {
            self.marked_range = None;
            self.last_layout = None;
            self.notify_changed(window, cx);
        }
    }

    fn on_undo_action(&mut self, _: &Undo, window: &mut Window, cx: &mut Context<Self>) {
        if !self.disabled {
            self.apply_text_undo(window, cx);
        }
        cx.stop_propagation();
    }

    fn on_redo_action(&mut self, _: &Redo, window: &mut Window, cx: &mut Context<Self>) {
        if !self.disabled {
            self.apply_text_redo(window, cx);
        }
        cx.stop_propagation();
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled {
            return;
        }
        if let Some(offset) = self.index_for_point(event.position) {
            self.state.cursor = floor_char_boundary(&self.state.value, offset);
        }
        window.focus(&self.focus_handle, cx);
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        let keystroke = &event.keystroke;
        let primary_modifier = keystroke.modifiers.control || keystroke.modifiers.platform;
        if primary_modifier && !keystroke.modifiers.alt {
            match keystroke.key.as_str() {
                "z" | "Z" => {
                    if keystroke.modifiers.shift {
                        self.apply_text_redo(window, cx);
                    } else {
                        self.apply_text_undo(window, cx);
                    }
                    cx.stop_propagation();
                    return;
                }
                "y" | "Y" => {
                    self.apply_text_redo(window, cx);
                    cx.stop_propagation();
                    return;
                }
                _ => {}
            }
        }
        match event.keystroke.key.as_str() {
            "enter" | "return" => {
                self.marked_range = None;
                window.notify_text_input_changed(&self.focus_handle);
                if let Some(callback) = &self.on_enter {
                    callback(window, cx);
                }
                cx.stop_propagation();
                cx.notify();
            }
            "backspace" => {
                if let Some(marked) = self.marked_range.take() {
                    self.state.replace_range(marked, "");
                } else {
                    self.state.backspace();
                }
                self.notify_changed(window, cx);
                cx.stop_propagation();
            }
            "delete" => {
                if let Some(marked) = self.marked_range.take() {
                    self.state.replace_range(marked, "");
                } else {
                    self.state.delete();
                }
                self.notify_changed(window, cx);
                cx.stop_propagation();
            }
            "left" => {
                self.marked_range = None;
                self.state.move_left();
                self.notify_cursor(window, cx);
                cx.stop_propagation();
            }
            "right" => {
                self.marked_range = None;
                self.state.move_right();
                self.notify_cursor(window, cx);
                cx.stop_propagation();
            }
            "home" => {
                self.marked_range = None;
                self.state.home();
                self.notify_cursor(window, cx);
                cx.stop_propagation();
            }
            "end" => {
                self.marked_range = None;
                self.state.end();
                self.notify_cursor(window, cx);
                cx.stop_propagation();
            }
            _ => {}
        }
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let raw = self.range_from_utf16(&range_utf16);
        let start = floor_char_boundary(&self.state.value, raw.start);
        let end = ceil_char_boundary(&self.state.value, raw.end).max(start);
        let range = start..end;
        adjusted_range.replace(self.range_to_utf16(&range));
        Some(self.state.value[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.state.text_range()),
            reversed: false,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.marked_range.take().is_some() {
            self.notify_changed(window, cx);
        }
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled {
            return;
        }
        let range = range_utf16
            .map(|range| self.range_from_utf16(&range))
            .or_else(|| self.marked_range.clone())
            .unwrap_or_else(|| self.state.text_range());
        let sanitized = text.replace('\n', " ");
        self.state.replace_range(range, &sanitized);
        self.marked_range = None;
        self.last_layout = None;
        self.notify_changed(window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled {
            return;
        }
        let sanitized = new_text.replace('\n', " ");
        let raw_range = range_utf16
            .map(|range| self.range_from_utf16(&range))
            .or_else(|| self.marked_range.clone())
            .unwrap_or_else(|| self.state.text_range());
        let normalized = normalize_replace_range(&self.state.value, raw_range);
        let new_end = normalized.start + sanitized.len();
        self.state.replace_range(normalized.clone(), &sanitized);
        if sanitized.is_empty() {
            self.marked_range = None;
        } else {
            self.marked_range = Some(normalized.start..new_end);
            if let Some(selected) = new_selected_range_utf16 {
                let (selected_start, selected_end) = if selected.start <= selected.end {
                    (selected.start, selected.end)
                } else {
                    (selected.end, selected.start)
                };
                let inserted_utf16_len = sanitized.encode_utf16().count();
                let base_utf16 = self.offset_to_utf16(normalized.start);
                let start_utf16 = base_utf16 + selected_start.min(inserted_utf16_len);
                let end_utf16 = base_utf16 + selected_end.min(inserted_utf16_len);
                let start_byte = self
                    .offset_from_utf16(start_utf16)
                    .clamp(normalized.start, new_end);
                let end_byte = self
                    .offset_from_utf16(end_utf16)
                    .clamp(start_byte, new_end);
                self.state.cursor = end_byte;
            }
        }
        self.last_layout = None;
        self.notify_changed(window, cx);
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let line = self.last_layout.as_ref()?;
        if line.text != self.display_text() {
            return None;
        }
        let raw = self.range_from_utf16(&range_utf16);
        let start = self.display_offset(raw.start);
        let end = self.display_offset(raw.end);
        Some(Bounds::from_corners(
            point(
                element_bounds.left() + line.x_for_index(start),
                element_bounds.top(),
            ),
            point(
                element_bounds.left() + line.x_for_index(end),
                element_bounds.bottom(),
            ),
        ))
    }

    fn character_index_for_point(
        &mut self,
        position: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let state_offset = self.index_for_point(position)?;
        Some(self.offset_to_utf16(state_offset))
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let raw = self.range_from_utf16(&range_utf16);
        self.state.cursor = floor_char_boundary(&self.state.value, raw.end);
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.state.value.encode_utf16().count())
    }

    fn accepts_text_input(&self, _window: &mut Window, _cx: &mut Context<Self>) -> bool {
        !self.disabled
    }
}

struct TextElement {
    input: Entity<TextInput>,
}

struct PrepaintState {
    line: Option<ShapedLine>,
    cursor: Option<PaintQuad>,
}

fn build_text_runs(text_len: usize, base: TextRun, marked: Option<Range<usize>>) -> Vec<TextRun> {
    let Some(marked) = marked else {
        return vec![base];
    };
    let start = marked.start.min(text_len);
    let end = marked.end.min(text_len).max(start);
    let mut runs = Vec::new();
    if start > 0 {
        runs.push(TextRun {
            len: start,
            ..base.clone()
        });
    }
    if end > start {
        runs.push(TextRun {
            len: end - start,
            underline: Some(UnderlineStyle {
                color: Some(base.color),
                thickness: px(1.0),
                wavy: false,
            }),
            ..base.clone()
        });
    }
    if text_len > end {
        runs.push(TextRun {
            len: text_len - end,
            ..base.clone()
        });
    }
    if runs.is_empty() {
        runs.push(TextRun {
            len: text_len,
            ..base
        });
    }
    runs
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.size.height = px(LINE_HEIGHT).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let input = self.input.read(cx);
        let (display_text, text_color) = if input.state.value.is_empty() {
            (input.placeholder.clone(), input.palette.text_muted)
        } else {
            (SharedString::from(input.display_text()), input.palette.text)
        };
        let style = window.text_style();
        let base_run = TextRun {
            len: display_text.len(),
            font: style.font(),
            color: text_color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let marked = if input.state.value.is_empty() {
            None
        } else {
            input.display_marked_range()
        };
        let runs = build_text_runs(display_text.len(), base_run, marked);
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window
            .text_system()
            .shape_line(display_text, font_size, &runs, None);
        let cursor_pos = line.x_for_index(input.display_cursor_offset());
        let cursor = fill(
            Bounds::new(
                point(bounds.left() + cursor_pos, bounds.top()),
                gpui::size(px(2.0), bounds.bottom() - bounds.top()),
            ),
            input.palette.accent,
        );
        PrepaintState {
            line: Some(line),
            cursor: Some(cursor),
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (focus_handle, focused, disabled) = {
            let input = self.input.read(cx);
            (
                input.focus_handle.clone(),
                input.focus_handle.is_focused(window),
                input.disabled,
            )
        };
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        let line = prepaint.line.take().expect("文本布局已完成");
        let _ = line.paint(
            bounds.origin,
            px(LINE_HEIGHT),
            gpui::TextAlign::Left,
            None,
            window,
            cx,
        );
        if focused && !disabled {
            if let Some(cursor) = prepaint.cursor.take() {
                window.paint_quad(cursor);
            }
        }
        self.input.update(cx, |input, _cx| {
            input.last_layout = Some(line);
            input.last_bounds = Some(bounds);
        });
    }
}

impl Render for TextInput {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = self.palette;
        let text_color = if self.disabled {
            palette.text_muted
        } else {
            palette.text
        };
        let mut root = div()
            .id(self.id.clone())
            .flex()
            .items_center()
            .w_full()
            .h(px(32.0))
            .px_2()
            .rounded_md()
            .bg(palette.surface)
            .border_1()
            .border_color(palette.border)
            .text_sm()
            .text_color(text_color)
            .line_height(px(LINE_HEIGHT))
            .cursor(CursorStyle::IBeam)
            .track_focus(&self.focus_handle)
            .key_context("TextInput")
            .focus(move |style| style.border_color(palette.accent))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_action(cx.listener(Self::on_undo_action))
            .on_action(cx.listener(Self::on_redo_action))
            .on_key_down(cx.listener(Self::on_key_down))
            .child(TextElement { input: cx.entity() });
        if let Some(group) = &self.group {
            root = root.group(group.clone());
        }
        root
    }
}
