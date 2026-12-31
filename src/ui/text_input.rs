//! 轻量单行文本输入组件：纯状态 `TextInputState` 与 GPUI 实体 `TextInput`。

use std::ops::Range;

use gpui::prelude::*;
use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, Element, ElementId, ElementInputHandler,
    Entity, EntityInputHandler, FocusHandle, Focusable, GlobalElementId, Hsla, InspectorElementId,
    IntoElement, KeyDownEvent, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    PaintQuad, Pixels, Point, Render, ShapedLine, SharedString, Style, TextRun, UTF16Selection,
    UnderlineStyle, Window, anchored, deferred, div, fill, point, px, relative,
};

use crate::app::{Redo, Undo};
use crate::ui::ai_settings::mask_secret;
use crate::ui::theme::Theme;
use crate::ui::tooltip::{SHORTCUT_COPY, SHORTCUT_CUT, SHORTCUT_PASTE, SHORTCUT_SELECT_ALL};

/// 词字符判定：Unicode 字母数字与下划线。
fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

/// 计算 `offset` 处单词的字节区间：向左扩展到词首、向右扩展到词尾。
///
/// 偏移先钳制到 `0..=text.len()` 并落到字符边界；`offset` 恰在词首且前一个字符不是
/// 词字符时向右选中其后的词；空文本返回 `0..0`。
pub fn word_range_at(text: &str, offset: usize) -> std::ops::Range<usize> {
    if text.is_empty() {
        return 0..0;
    }
    let offset = floor_char_boundary(text, offset);
    let mut start = offset;
    while let Some(ch) = text[..start].chars().next_back() {
        if is_word_char(ch) {
            start -= ch.len_utf8();
        } else {
            break;
        }
    }
    let mut end = offset;
    while let Some(ch) = text[end..].chars().next() {
        if is_word_char(ch) {
            end += ch.len_utf8();
        } else {
            break;
        }
    }
    start..end
}

/// 文本框上下文菜单的一项。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem {
    pub id: &'static str,
    pub label: &'static str,
    pub shortcut: &'static str,
    pub enabled: bool,
}

/// 文本框右键上下文菜单：窗口坐标位置与菜单项。
#[derive(Debug, Clone)]
pub struct TextContextMenu {
    pub position: Point<Pixels>,
    pub items: Vec<MenuItem>,
}

/// 生成上下文菜单项：掩码框或无选区时剪切/复制禁用，粘贴与全选始终可用。
pub fn menu_items(masked: bool, has_selection: bool) -> Vec<MenuItem> {
    let editable = !masked && has_selection;
    vec![
        MenuItem {
            id: "text-input-menu-cut",
            label: "剪切",
            shortcut: SHORTCUT_CUT,
            enabled: editable,
        },
        MenuItem {
            id: "text-input-menu-copy",
            label: "复制",
            shortcut: SHORTCUT_COPY,
            enabled: editable,
        },
        MenuItem {
            id: "text-input-menu-paste",
            label: "粘贴",
            shortcut: SHORTCUT_PASTE,
            enabled: true,
        },
        MenuItem {
            id: "text-input-menu-select-all",
            label: "全选",
            shortcut: SHORTCUT_SELECT_ALL,
            enabled: true,
        },
    ]
}

/// 上下文菜单动作（与键盘 Ctrl+X/C/V/A 等价）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    Cut,
    Copy,
    Paste,
    SelectAll,
}

impl MenuAction {
    /// 由菜单项 id 解析动作。
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "text-input-menu-cut" => Some(MenuAction::Cut),
            "text-input-menu-copy" => Some(MenuAction::Copy),
            "text-input-menu-paste" => Some(MenuAction::Paste),
            "text-input-menu-select-all" => Some(MenuAction::SelectAll),
            _ => None,
        }
    }
}

/// 菜单动作的执行结果：需要写回剪贴板的文本与文本状态是否变化。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MenuOutcome {
    pub clipboard_write: Option<String>,
    pub changed: bool,
}

/// 在纯状态上执行菜单动作（界面与测试共用同一语义）；掩码框禁止剪切与复制。
pub fn apply_menu_action(
    state: &mut TextInputState,
    action: MenuAction,
    clipboard: &str,
    masked: bool,
) -> MenuOutcome {
    match action {
        MenuAction::Cut => {
            if masked {
                return MenuOutcome::default();
            }
            match state.cut_selection() {
                Some(text) => MenuOutcome {
                    clipboard_write: Some(text),
                    changed: true,
                },
                None => MenuOutcome::default(),
            }
        }
        MenuAction::Copy => {
            if masked {
                return MenuOutcome::default();
            }
            match state.selected_text().map(str::to_string) {
                Some(text) => MenuOutcome {
                    clipboard_write: Some(text),
                    changed: false,
                },
                None => MenuOutcome::default(),
            }
        }
        MenuAction::Paste => {
            let pasted = sanitize_pasted_text(clipboard);
            if pasted.is_empty() {
                return MenuOutcome::default();
            }
            state.insert(&pasted);
            MenuOutcome {
                clipboard_write: None,
                changed: true,
            }
        }
        MenuAction::SelectAll => {
            state.select_all();
            MenuOutcome {
                clipboard_write: None,
                changed: true,
            }
        }
    }
}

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

/// 将粘贴文本清洗为单行：换行替换为空格，其余控制字符移除。
pub fn sanitize_pasted_text(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                output.push(' ');
            }
            '\n' => output.push(' '),
            ch if ch.is_control() => {}
            ch => output.push(ch),
        }
    }
    output
}

/// 与 GPUI 解耦的单行文本编辑状态，`cursor` 为字节下标且总在字符边界。
#[derive(Debug, Clone, Default)]
pub struct TextInputState {
    pub value: String,
    pub cursor: usize,
    /// 选区锚点（字节下标，始终在字符边界），与 `cursor` 相等表示无选区。
    pub anchor: usize,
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
        self.anchor = self.cursor;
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
        self.anchor = self.cursor;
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
        self.anchor = self.cursor;
        true
    }

    /// 当前选区（升序区间）；`anchor == cursor` 时返回 `None`。
    pub fn selection(&self) -> Option<Range<usize>> {
        if self.anchor == self.cursor {
            return None;
        }
        let (start, end) = if self.anchor < self.cursor {
            (self.anchor, self.cursor)
        } else {
            (self.cursor, self.anchor)
        };
        Some(start..end)
    }

    /// 选中的文本；无选区时返回 `None`。
    pub fn selected_text(&self) -> Option<&str> {
        let range = self.selection()?;
        let start = floor_char_boundary(&self.value, range.start);
        let end = floor_char_boundary(&self.value, range.end).max(start);
        Some(&self.value[start..end])
    }

    /// 全选：锚点移到 0，光标移到末尾。
    pub fn select_all(&mut self) {
        self.anchor = 0;
        self.cursor = self.value.len();
    }

    /// 设置光标位置并收拢选区锚点（clamp 到字符边界）。
    pub fn set_cursor(&mut self, offset: usize) {
        self.cursor = floor_char_boundary(&self.value, offset);
        self.anchor = self.cursor;
    }

    /// 将光标扩展到指定位置，保持锚点不动（clamp 到字符边界）。
    pub fn extend_selection_to(&mut self, offset: usize) {
        self.anchor = floor_char_boundary(&self.value, self.anchor);
        self.cursor = floor_char_boundary(&self.value, offset);
    }

    /// 向左扩展选区一个字符，保持锚点不动。
    pub fn extend_left(&mut self) {
        self.normalize_selection();
        if self.cursor == 0 {
            return;
        }
        self.cursor = self.value[..self.cursor]
            .char_indices()
            .next_back()
            .map(|(index, _)| index)
            .unwrap_or(0);
    }

    /// 向右扩展选区一个字符，保持锚点不动。
    pub fn extend_right(&mut self) {
        self.normalize_selection();
        if let Some(character) = self.value[self.cursor..].chars().next() {
            self.cursor += character.len_utf8();
        }
    }

    /// 剪切选区：有选区时记一条撤销并删除，返回被剪切的文本。
    pub fn cut_selection(&mut self) -> Option<String> {
        let range = self.selection()?;
        let start = floor_char_boundary(&self.value, range.start);
        let end = floor_char_boundary(&self.value, range.end).max(start);
        if start == end {
            self.cursor = start;
            self.anchor = start;
            return None;
        }
        let removed = self.value[start..end].to_string();
        self.push_undo();
        self.value.replace_range(start..end, "");
        self.cursor = start;
        self.anchor = start;
        Some(removed)
    }

    pub fn insert(&mut self, text: &str) {
        self.normalize_selection();
        if text.is_empty() {
            return;
        }
        self.push_undo();
        if let Some(range) = self.selection() {
            self.value.replace_range(range.clone(), "");
            self.cursor = range.start;
            self.anchor = range.start;
        }
        let start = self.cursor;
        self.value.insert_str(start, text);
        self.cursor = start + text.len();
        self.anchor = self.cursor;
    }

    pub fn backspace(&mut self) {
        self.normalize_selection();
        if let Some(range) = self.selection() {
            self.push_undo();
            self.value.replace_range(range.clone(), "");
            self.cursor = range.start;
            self.anchor = range.start;
            return;
        }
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
        self.anchor = previous;
    }

    pub fn delete(&mut self) {
        self.normalize_selection();
        if let Some(range) = self.selection() {
            self.push_undo();
            self.value.replace_range(range.clone(), "");
            self.cursor = range.start;
            self.anchor = range.start;
            return;
        }
        let Some(character) = self.value[self.cursor..].chars().next() else {
            return;
        };
        self.push_undo();
        let next = self.cursor + character.len_utf8();
        self.value.replace_range(self.cursor..next, "");
        self.anchor = self.cursor;
    }

    pub fn move_left(&mut self) {
        self.normalize_selection();
        if let Some(range) = self.selection() {
            self.cursor = range.start;
            self.anchor = self.cursor;
            return;
        }
        if self.cursor == 0 {
            return;
        }
        self.cursor = self.value[..self.cursor]
            .char_indices()
            .next_back()
            .map(|(index, _)| index)
            .unwrap_or(0);
        self.anchor = self.cursor;
    }

    pub fn move_right(&mut self) {
        self.normalize_selection();
        if let Some(range) = self.selection() {
            self.cursor = range.end;
            self.anchor = self.cursor;
            return;
        }
        if let Some(character) = self.value[self.cursor..].chars().next() {
            self.cursor += character.len_utf8();
        }
        self.anchor = self.cursor;
    }

    pub fn home(&mut self) {
        self.normalize_selection();
        let target = self.selection().map(|range| range.start).unwrap_or(0);
        self.cursor = target;
        self.anchor = self.cursor;
    }

    pub fn end(&mut self) {
        self.normalize_selection();
        let target = self
            .selection()
            .map(|range| range.end)
            .unwrap_or(self.value.len());
        self.cursor = target;
        self.anchor = self.cursor;
    }

    pub fn clear(&mut self) {
        if !self.value.is_empty() {
            self.push_undo();
        }
        self.value.clear();
        self.cursor = 0;
        self.anchor = 0;
    }

    pub fn text_range(&self) -> Range<usize> {
        self.selection().unwrap_or(self.cursor..self.cursor)
    }

    /// 替换指定范围；越界自动 clamp，非字符边界放宽到字符边界或按空范围处理，永不 panic。
    pub fn replace_range(&mut self, range: Range<usize>, text: &str) {
        let normalized = normalize_replace_range(&self.value, range);
        self.push_undo();
        self.value.replace_range(normalized.clone(), text);
        self.cursor = (normalized.start + text.len()).min(self.value.len());
        self.anchor = self.cursor;
    }

    fn normalize_cursor(&mut self) {
        let cursor = self.cursor.min(self.value.len());
        self.cursor = floor_char_boundary(&self.value, cursor);
    }

    fn normalize_selection(&mut self) {
        self.normalize_cursor();
        let anchor = self.anchor.min(self.value.len());
        self.anchor = floor_char_boundary(&self.value, anchor);
    }
}

type EnterCallback = Box<dyn Fn(&mut Window, &mut App) + 'static>;

/// GPUI 单行文本输入实体，支持输入法组合、方向键、鼠标选词与右键菜单。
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
    dragging: bool,
    on_enter: Option<EnterCallback>,
    /// 右键上下文菜单（打开时非空）。
    menu: Option<TextContextMenu>,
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
            dragging: false,
            on_enter: Some(Box::new(on_enter)),
            menu: None,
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

    /// 全选当前文本（供数值编辑等场景预选内容）。
    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        self.state.select_all();
        self.marked_range = None;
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

    fn display_selection(&self) -> Option<Range<usize>> {
        let range = self.state.selection()?;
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
        if end < start { end..start } else { start..end }
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        let start = self.offset_to_utf16(range.start);
        let end = self.offset_to_utf16(range.end);
        if end < start { end..start } else { start..end }
    }

    fn index_for_point(&self, position: Point<Pixels>) -> Option<usize> {
        let bounds = self.last_bounds.as_ref()?;
        let line = self.last_layout.as_ref()?;
        if line.text != self.display_text() {
            return None;
        }
        let display_index = line.closest_index_for_x(position.x - bounds.left());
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
        self.menu = None;
        let offset = self.index_for_point(event.position);
        self.marked_range = None;
        if event.click_count >= 3 {
            self.state.select_all();
            self.dragging = false;
        } else if event.click_count == 2 {
            if let Some(offset) = offset {
                let range = word_range_at(&self.state.value, offset);
                self.state.anchor = range.start;
                self.state.cursor = range.end;
            }
            self.dragging = false;
        } else {
            if let Some(offset) = offset {
                if event.modifiers.shift {
                    self.state.extend_selection_to(offset);
                } else {
                    self.state.set_cursor(offset);
                }
            }
            self.dragging = true;
        }
        window.focus(&self.focus_handle, cx);
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    /// 右键：把光标移到点击处并弹出上下文菜单。
    fn on_mouse_down_right(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled {
            return;
        }
        if let Some(offset) = self.index_for_point(event.position) {
            self.state.set_cursor(offset);
        }
        self.dragging = false;
        self.marked_range = None;
        window.focus(&self.focus_handle, cx);
        self.menu = Some(TextContextMenu {
            position: event.position,
            items: menu_items(self.masked, self.state.selection().is_some()),
        });
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
        cx.stop_propagation();
    }

    /// 执行上下文菜单动作：与键盘快捷键等价，随后关闭菜单。
    fn run_menu_action(&mut self, action: MenuAction, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        let clipboard = cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .unwrap_or_default();
        let outcome = apply_menu_action(&mut self.state, action, &clipboard, self.masked);
        if let Some(text) = outcome.clipboard_write {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
        if outcome.changed {
            self.marked_range = None;
            self.last_layout = None;
            self.notify_changed(window, cx);
        } else {
            cx.notify();
        }
    }

    fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            cx.notify();
        }
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled || !self.dragging {
            return;
        }
        if !event.dragging() {
            self.dragging = false;
            return;
        }
        if let Some(offset) = self.index_for_point(event.position) {
            self.marked_range = None;
            self.state.extend_selection_to(offset);
            cx.notify();
        }
    }

    fn on_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.dragging {
            self.dragging = false;
            cx.notify();
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        if event.keystroke.key == "escape" && self.menu.is_some() {
            self.menu = None;
            cx.notify();
            cx.stop_propagation();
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
                "a" | "A" => {
                    self.state.select_all();
                    self.notify_cursor(window, cx);
                    cx.stop_propagation();
                    return;
                }
                "c" | "C" => {
                    if let Some(text) = self.state.selected_text().map(str::to_string) {
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                    }
                    cx.stop_propagation();
                    return;
                }
                "x" | "X" => {
                    if let Some(text) = self.state.cut_selection() {
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                        self.marked_range = None;
                        self.notify_changed(window, cx);
                    }
                    cx.stop_propagation();
                    return;
                }
                "v" | "V" => {
                    let pasted = cx
                        .read_from_clipboard()
                        .and_then(|item| item.text())
                        .map(|text| sanitize_pasted_text(&text))
                        .unwrap_or_default();
                    if !pasted.is_empty() {
                        self.marked_range = None;
                        self.last_layout = None;
                        self.state.insert(&pasted);
                        self.notify_changed(window, cx);
                    }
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
                if keystroke.modifiers.shift {
                    self.state.extend_left();
                } else {
                    self.state.move_left();
                }
                self.notify_cursor(window, cx);
                cx.stop_propagation();
            }
            "right" => {
                self.marked_range = None;
                if keystroke.modifiers.shift {
                    self.state.extend_right();
                } else {
                    self.state.move_right();
                }
                self.notify_cursor(window, cx);
                cx.stop_propagation();
            }
            "home" => {
                self.marked_range = None;
                if keystroke.modifiers.shift {
                    self.state.extend_selection_to(0);
                } else {
                    self.state.home();
                }
                self.notify_cursor(window, cx);
                cx.stop_propagation();
            }
            "end" => {
                self.marked_range = None;
                if keystroke.modifiers.shift {
                    let len = self.state.value.len();
                    self.state.extend_selection_to(len);
                } else {
                    self.state.end();
                }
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
        let range = self.state.text_range();
        Some(UTF16Selection {
            range: self.range_to_utf16(&range),
            reversed: self.state.anchor > self.state.cursor,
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
                let end_byte = self.offset_from_utf16(end_utf16).clamp(start_byte, new_end);
                self.state.cursor = end_byte;
                self.state.anchor = end_byte;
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
        let start = floor_char_boundary(&self.state.value, raw.start);
        let end = floor_char_boundary(&self.state.value, raw.end).max(start);
        self.state.anchor = start;
        self.state.cursor = end;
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

fn build_text_runs(
    text_len: usize,
    base: TextRun,
    marked: Option<Range<usize>>,
    selection: Option<Range<usize>>,
    selection_color: Hsla,
) -> Vec<TextRun> {
    let clamp_range = |range: Range<usize>| {
        let start = range.start.min(text_len);
        let end = range.end.min(text_len).max(start);
        start..end
    };
    let marked = marked
        .map(clamp_range)
        .filter(|range| range.end > range.start);
    let selection = selection
        .map(clamp_range)
        .filter(|range| range.end > range.start);
    if marked.is_none() && selection.is_none() {
        return vec![TextRun {
            len: text_len,
            ..base
        }];
    }
    let mut boundaries = vec![0, text_len];
    for range in marked.iter().chain(selection.iter()) {
        boundaries.push(range.start);
        boundaries.push(range.end);
    }
    boundaries.sort_unstable();
    boundaries.dedup();
    let mut runs = Vec::new();
    for window in boundaries.windows(2) {
        let start = window[0];
        let end = window[1];
        if end <= start {
            continue;
        }
        let in_marked = marked
            .as_ref()
            .is_some_and(|range| start >= range.start && end <= range.end);
        let in_selection = selection
            .as_ref()
            .is_some_and(|range| start >= range.start && end <= range.end);
        let mut run = TextRun {
            len: end - start,
            ..base.clone()
        };
        if in_selection {
            run.background_color = Some(selection_color);
        }
        if in_marked {
            run.underline = Some(UnderlineStyle {
                color: Some(base.color),
                thickness: px(1.0),
                wavy: false,
            });
        }
        runs.push(run);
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
        let selection = if input.state.value.is_empty() {
            None
        } else {
            input.display_selection()
        };
        let runs = build_text_runs(
            display_text.len(),
            base_run,
            marked,
            selection,
            input.palette.accent.opacity(0.25),
        );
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
        let dragging = self.input.read(cx).dragging;
        let _ = line.paint_background(
            bounds.origin,
            px(LINE_HEIGHT),
            gpui::TextAlign::Left,
            None,
            window,
            cx,
        );
        let _ = line.paint(
            bounds.origin,
            px(LINE_HEIGHT),
            gpui::TextAlign::Left,
            None,
            window,
            cx,
        );
        if dragging {
            let input = self.input.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, _phase, _window, cx| {
                input.update(cx, |input, cx| {
                    if input.dragging {
                        if let Some(offset) = input.index_for_point(event.position) {
                            input.marked_range = None;
                            input.state.extend_selection_to(offset);
                            cx.notify();
                        }
                    }
                });
            });
            let input = self.input.clone();
            window.on_mouse_event(move |_event: &MouseUpEvent, _phase, _window, cx| {
                input.update(cx, |input, cx| {
                    if input.dragging {
                        input.dragging = false;
                        cx.notify();
                    }
                });
            });
        }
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
            .on_mouse_down(MouseButton::Right, cx.listener(Self::on_mouse_down_right))
            .on_mouse_down_out(cx.listener(|this, _: &MouseDownEvent, _window, cx| {
                this.close_menu(cx);
            }))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_action(cx.listener(Self::on_undo_action))
            .on_action(cx.listener(Self::on_redo_action))
            .on_key_down(cx.listener(Self::on_key_down))
            .child(TextElement { input: cx.entity() });
        if let Some(group) = &self.group {
            root = root.group(group.clone());
        }
        if let Some(menu) = &self.menu {
            let mut menu_view = div()
                .id("text-input-context-menu")
                .occlude()
                .absolute()
                .rounded_md()
                .border_1()
                .border_color(palette.border)
                .bg(palette.panel)
                .shadow_lg()
                .py_1()
                .min_w(px(140.0));
            for item in &menu.items {
                let action = MenuAction::from_id(item.id);
                let enabled = item.enabled;
                let mut row = div()
                    .id(item.id)
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .px_3()
                    .py_1()
                    .gap_4()
                    .text_sm()
                    .text_color(if enabled {
                        palette.text
                    } else {
                        palette.text_muted
                    });
                if enabled {
                    row = row
                        .cursor_pointer()
                        .hover(move |style| style.bg(palette.surface))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                                if let Some(action) = action {
                                    this.run_menu_action(action, window, cx);
                                }
                            }),
                        );
                }
                menu_view = menu_view.child(
                    row.child(item.label).child(
                        div()
                            .text_xs()
                            .text_color(palette.text_muted)
                            .child(item.shortcut),
                    ),
                );
            }
            root = root.child(
                deferred(
                    anchored()
                        .position(menu.position)
                        .snap_to_window_with_margin(px(8.0))
                        .child(menu_view),
                )
                .with_priority(20),
            );
        }
        root
    }
}
