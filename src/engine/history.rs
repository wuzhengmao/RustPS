//! 编辑参数历史栈：纯逻辑实现，不依赖 GPUI。

use super::EditParams;
use super::region::{MAX_REGION_LAYERS, RegionLayer};

/// 默认最多保留的历史记录条数。
pub const DEFAULT_HISTORY_LIMIT: usize = 50;

/// 一个历史状态（含可读标签）的视图。
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryEntry {
    pub label: String,
    pub params: EditParams,
    pub is_current: bool,
}

/// 按固定顺序比较前后参数，生成可读的变化描述；无变化返回空串。
pub fn describe_change(before: &EditParams, after: &EditParams) -> String {
    let mut parts: Vec<String> = Vec::new();
    if before.exposure_ev != after.exposure_ev {
        parts.push(format!("曝光 {:+.2} EV", after.exposure_ev));
    }
    if before.rotation_degrees != after.rotation_degrees {
        parts.push(format!("旋转 {:.1}°", after.rotation_degrees));
    }
    if before.crop != after.crop {
        match after.crop {
            Some(crop) => parts.push(format!("裁剪 {}×{}", crop.width, crop.height)),
            None => parts.push("取消裁剪".to_string()),
        }
    }
    if before.erase != after.erase {
        match after.erase {
            Some(region) => parts.push(format!("擦除 {}×{}", region.width, region.height)),
            None => parts.push("清除擦除".to_string()),
        }
    }
    if before.temperature_k != after.temperature_k {
        parts.push(format!("色温 {:.0}K", after.temperature_k));
    }
    if before.tint != after.tint {
        parts.push(format!("色调 {:+.2}", after.tint));
    }
    if before.filter != after.filter {
        parts.push(format!("滤镜 {}", after.filter.display_name()));
    }
    if before.regions != after.regions {
        if after.regions == [RegionLayer::default(); MAX_REGION_LAYERS] {
            parts.push("清除区域".to_string());
        } else {
            parts.push("区域调整".to_string());
        }
    }
    if before.levels != after.levels {
        parts.push("色阶".to_string());
    }
    if before.curve != after.curve {
        parts.push("曲线".to_string());
    }
    if before.detail != after.detail {
        parts.push("细节".to_string());
    }
    if before.beauty != after.beauty {
        parts.push("美颜".to_string());
    }
    if before.face_shape != after.face_shape {
        parts.push("脸型".to_string());
    }
    if before.body != after.body {
        parts.push("美体".to_string());
    }
    if before.makeup != after.makeup {
        parts.push("妆容".to_string());
    }
    if before.background_blur != after.background_blur {
        parts.push("背景虚化".to_string());
    }
    if before.mesh_warp != after.mesh_warp {
        parts.push("参考变形".to_string());
    }
    if before.cutout != after.cutout {
        if after.cutout.enabled {
            parts.push("抠图".to_string());
        } else {
            parts.push("关闭抠图".to_string());
        }
    }
    if before.tone != after.tone {
        parts.push("影调".to_string());
    }
    parts.join("、")
}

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

    /// 导出「从旧到新」的历史状态序列：undo_stack + current + redo_stack 逆序。
    pub fn entries(&self, current: EditParams) -> Vec<HistoryEntry> {
        let mut states = Vec::with_capacity(self.undo_stack.len() + 1 + self.redo_stack.len());
        states.extend_from_slice(&self.undo_stack);
        states.push(current);
        states.extend(self.redo_stack.iter().rev().copied());
        let current_index = self.undo_stack.len();
        let mut entries = Vec::with_capacity(states.len());
        for (index, params) in states.iter().copied().enumerate() {
            let label = if index == 0 {
                if params == EditParams::default() {
                    "原始".to_string()
                } else {
                    "更早状态".to_string()
                }
            } else {
                describe_change(&states[index - 1], &params)
            };
            entries.push(HistoryEntry {
                label,
                params,
                is_current: index == current_index,
            });
        }
        entries
    }
}
