# RustPS 设计文档

> 版本：v0.0.2 | 最后更新：2026-12-31

## 一、总体架构

```
┌─────────────────────────────────────────────────────────┐
│                    GPUI 桌面界面                          │
│  ┌──────────────┐  ┌──────────────┐  ┌───────────────┐  │
│  │  预览画布      │  │  对话面板      │  │  工具栏/菜单   │  │
│  │  (wgpu 渲染)  │  │  (聊天式交互)  │  │  (最简操作)    │  │
│  └──────┬───────┘  └──────┬───────┘  └───────────────┘  │
│         │                 │                              │
│         │          MCP Client (rmcp)                     │
│         └─────────────────┼──────────────────────────────│
├───────────────────────────┼──────────────────────────────┤
│                    MCP Server (rmcp)                      │
│  ┌───────────────────────┼──────────────────────────────┐│
│  │  Tool 层               │                              ││
│  │  · adjust_exposure    │  · crop_image                ││
│  │  · rotate_image       │  · adjust_white_balance      ││
│  │  · open_image         │  · save_image                ││
│  └───────────────────────┼──────────────────────────────┘│
│                   修图引擎核心                             │
│  ┌──────────────┐ ┌──────────────┐ ┌───────────────────┐ │
│  │ 传统算法      │ │ GPU 加速      │ │ 后续：ONNX 推理   │ │
│  │ image crate  │ │ wgpu compute │ │ (v0.2+)           │ │
│  └──────────────┘ └──────────────┘ └───────────────────┘ │
└─────────────────────────────────────────────────────────┘
```

### 核心设计原则

1. **AI 优先**：所有修图操作通过 MCP Tool 暴露，AI 可直接调用
2. **所见即所得**：预览窗口即时反映所有修改
3. **操作简单**：界面元素最少化，主要交互通过对话完成
4. **非破坏性编辑**：保留原始图片，操作以参数形式应用，可撤销

---

## 二、数据流

### 2.1 用户自然语言修图流程

```
用户输入 "把照片调亮一点"
    │
    ▼
对话面板 ──→ LLM (外部 AI 服务)
    │
    ▼
AI 生成 MCP Tool 调用
    │
    ▼
MCP Server 接收 Tool 调用 ──→ 修图引擎执行操作
    │
    ▼
引擎处理完成 ──→ 更新图片状态
    │
    ▼
GPUI 响应式更新 ──→ 预览窗口刷新
    │
    ▼
AI 回复 "已将曝光提升 0.5 EV，效果如何？" ──→ 对话面板显示
```

### 2.2 手动修图流程

```
用户操作滑块/菜单
    │
    ▼
UI 事件 ──→ 修图引擎执行操作
    │
    ▼
引擎处理完成 ──→ 更新图片状态
    │
    ▼
GPUI 响应式更新 ──→ 预览窗口刷新
```

---

## 三、模块设计

### 3.1 模块依赖关系

```
main.rs
  └── app.rs
        ├── ui/title_bar.rs  (一体化标题栏与快捷按钮)
        ├── ui/settings.rs   (设置弹窗)
        ├── ui/preview.rs    (预览画布)
        ├── ui/chat.rs       (对话面板)
        ├── ui/theme.rs      (主题/样式)
        ├── settings.rs      (主题模式与配置持久化)
        ├── engine/          (修图引擎)
        │     ├── image.rs
        │     ├── exposure.rs
        │     ├── crop.rs
        │     └── white_balance.rs
        └── mcp/             (MCP 通信)
              ├── server.rs
              └── tools.rs
```

### 3.2 引擎模块接口设计

```rust
/// 修图引擎的核心 trait：所有修图操作实现此 trait
trait EditOperation {
    /// 对图片应用操作，返回处理后的新图片
    fn apply(&self, img: &DynamicImage) -> Result<DynamicImage>;
}

/// 曝光调整参数
struct ExposureParams {
    /// 曝光值，范围 -5.0 到 +5.0 EV
    value: f64,
}

/// 裁剪参数
struct CropParams {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

/// 旋转参数
struct RotateParams {
    /// 旋转角度（度），逆时针
    degrees: f64,
}

/// 白平衡参数
struct WhiteBalanceParams {
    /// 色温，单位开尔文，范围约 2000-50000
    temperature: f64,
    /// 色调偏移，范围 -150 到 +150
    tint: f64,
}
```

### 3.3 MCP Tool 定义

| Tool 名称 | 参数 | 返回值 | 描述 |
|---|---|---|---|
| `open_image` | `path: string` | `{ width, height, format }` | 打开图片文件 |
| `save_image` | `path: string` | `{ success, path }` | 保存当前编辑结果 |
| `adjust_exposure` | `value: float` | `{ before, after }` | 调整曝光度 |
| `crop_image` | `x, y, width, height: uint` | `{ before, after }` | 裁剪图片 |
| `rotate_image` | `degrees: float` | `{ before, after }` | 旋转图片 |
| `adjust_white_balance` | `temperature: float, tint?: float` | `{ before, after }` | 调整白平衡 |

---

## 四、UI 布局

```
┌─────────────────────────────────────────────────────────┐
│ [图标] 打开 保存 | 设置          [—] [□] [×]            │  ← 标题栏 40px
├─────────────────────────────┬───────────────────────────┤
│                             │                           │
│                             │  ┌─────────────────────┐  │
│                             │  │ AI 回复消息           │  │
│      预览画布                │  │                     │  │
│      (图片居中显示)          │  │ 对话历史             │  │
│                             │  │                     │  │
│                             │  └─────────────────────┘  │
│                             │  ┌─────────────────────┐  │
│                             │  │ [用户输入框]  [发送]  │  │
│                             │  └─────────────────────┘  │
├─────────────────────────────┴───────────────────────────┤
│  状态栏：图片信息 | 操作历史 | 缩放比例                     │
└─────────────────────────────────────────────────────────┘
```

- **标题栏**：一体化自绘标题栏（高 40px），左侧为应用图标、标题与快捷操作按钮（打开、保存、设置），右侧为窗口控制按钮（最小化、最大化、关闭；macOS 使用系统红绿灯）；标题栏空白区域可拖拽移动窗口、双击最大化。参考 ViewRS 的界面风格（仅参考设计，不复制其代码）
- **设置页面**：应用内居中弹窗，左侧分类导航（当前仅「外观」），右侧对应设置项
- **预览画布**：占据左侧约 70% 空间，图片居中显示
- **对话面板**：右侧约 30% 空间，聊天式布局
- **状态栏**：底部一行，显示图片路径、尺寸、当前操作状态

### 4.1 主题系统

```rust
/// 用户可选的三种主题模式
enum ThemeMode {
    Light,   // 浅色
    Dark,    // 深色
    System,  // 跟随系统
}

/// 实际渲染用的调色板
struct Theme { background, panel, surface, border, text, text_muted, accent, danger }
```

- `ThemeMode` 三态，默认值为「跟随系统」
- 选择「跟随系统」时读取 `window.appearance()`，并通过 `window.observe_window_appearance` 订阅系统外观变化实时切换
- 主题选择持久化到用户配置目录的 `settings.json`（Windows：`%APPDATA%\RustPS\settings.json`；Linux：`$XDG_CONFIG_HOME/rustps/settings.json`，无则 `~/.config/rustps/settings.json`）

---

## 五、技术决策记录

| 决策 | 选择 | 理由 |
|---|---|---|
| GUI 框架 | GPUI | 原生 wgpu 渲染，与修图引擎共用 GPU 设备，零拷贝纹理共享 |
| MCP 实现 | rmcp | Rust 原生，`#[tool]` 宏声明式定义，与 serde 深度集成 |
| 图片处理 | `image` crate | Rust 生态最成熟的图片库，覆盖 MVP 所有格式 |
| 异步运行时 | tokio | MCP Server 需要异步处理，GPUI 自身在独立线程 |
| 错误处理 | anyhow + thiserror | 引擎层用 thiserror 定义错误类型，应用层用 anyhow |
| 版本策略 | 锁定 GPUI git revision | GPUI 预 1.0，API 不稳定，锁定已知可用版本避免上游 break |
| Windows 无控制台 | release 构建使用 `windows_subsystem = "windows"` | 双击 exe 不弹出控制台黑窗；`--mcp` 模式仍然可用 |

---

## 六、开发约定

- 所有代码注释使用简体中文
- 模块可见性：引擎和 MCP 模块 `pub(crate)`，不对外暴露内部实现
- 错误处理：引擎层返回 `Result<T, EngineError>`，不 panic
- 非破坏性编辑：引擎操作不修改原始图片数据，返回新的 `DynamicImage`
- 命名规范：Rust 标准 snake_case，类型 PascalCase