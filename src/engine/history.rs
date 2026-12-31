//! 编辑参数历史栈：纯逻辑实现，不依赖 GPUI。

use super::EditParams;

/// 默认最多保留的历史记录条数。
pub const DEFAULT_HISTORY_LIMIT: usize = 50;

/// 记录 `EditParams` 变化的撤销/重做栈（`before` 快照语义）。
#[derive(Debug, Clone)]
pub struct EditHistory {
    undo_stack: Vec<EditParams>,
    redo_stack: Vec<EditParams>,
    limit: usize,
}

impl EditHistory {
    /// 创建指定上限的历史栈；`limit == 0` 按 1 处理。
    pub fn new(limit: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            limit: limit.max(1),
        }
    }

    pub fn with_default_limit() -> Self {
        Self::new(DEFAULT_HISTORY_LIMIT)
    }

    /// 记录一次参数变化：参数相同不记录；记录后清空重做栈，超限丢弃最旧。
    pub fn record(&mut self, before: EditParams, after: EditParams) -> bool {
        if before == after {
            return false;
        }
        self.undo_stack.push(before);
        self.redo_stack.clear();
        if self.undo_stack.len() > self.limit {
            let excess = self.undo_stack.len() - self.limit;
            self.undo_stack.drain(0..excess);
        }
        true
    }

    /// 撤销：弹出最近的 `before` 快照并把当前参数压入重做栈。
    pub fn undo(&mut self, current: EditParams) -> Option<EditParams> {
        let previous = self.undo_stack.pop()?;
        self.redo_stack.push(current);
        Some(previous)
    }

    /// 重做：弹出重做栈顶并把当前参数压入撤销栈。
    pub fn redo(&mut self, current: EditParams) -> Option<EditParams> {
        let next = self.redo_stack.pop()?;
        self.undo_stack.push(current);
        Some(next)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }
}
