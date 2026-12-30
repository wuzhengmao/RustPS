# RustPS 设计文档

> 版本：v0.0.4 | 最后更新：2026-12-31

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
        ├── ui/toolbar.rs    (工具条：裁剪/旋转控件，v0.0.4)
        ├── ui/crop_tool.rs  (裁剪选区数学与遮罩渲染，v0.0.4)
        ├── ui/adjust_bar.rs (调整栏：曝光滑块等手动调整)
        ├── ui/chat.rs       (对话面板)
        ├── ui/theme.rs      (主题/样式)
        ├── settings.rs      (主题模式与配置持久化)
        ├── engine/          (修图引擎)
        │     ├── image.rs
        │     ├── session.rs (非破坏性编辑会话)
        │     ├── exposure.rs
        │     ├── crop.rs
        │     └── white_balance.rs
        └── mcp/             (MCP 通信)
              ├── server.rs
              └── tools.rs
```

### 3.2 引擎模块接口设计

```rust
/// 单个修图操作（实际签名见 src/engine/mod.rs）
trait ImageOperation {
    fn name(&self) -> &'static str;
    fn apply(&self, image: &mut ImageDocument) -> Result<()>;
}

/// 非破坏性编辑会话（src/engine/session.rs，v0.0.4 扩展）
struct EditSession {
    original: ImageDocument, // 打开时的原始像素，永不修改
    params: EditParams,      // 当前生效的编辑参数
}
struct EditParams {
    exposure_ev: f32,             // 范围 -5.0..=+5.0，默认 0.0
    rotation_degrees: f32,        // 顺时针角度，规范化到 [0, 360)，默认 0.0
    crop: Option<Crop>,           // 旋转后图像坐标系中的裁剪矩形，默认 None
}

impl EditSession {
    fn new(original: ImageDocument) -> Self;
    fn original(&self) -> &ImageDocument;
    fn params(&self) -> EditParams;
    fn set_exposure(&mut self, ev: f32) -> Result<()>;   // 校验有限且在 [-5,5]，越界返回 Err 且不改 params
    fn set_rotation(&mut self, degrees: f32) -> Result<()>; // 非有限 → Err；规范化到 [0,360)；角度变化时清空 crop
    fn set_crop(&mut self, crop: Option<Crop>) -> Result<()>; // 非 None 时按旋转后尺寸校验，不合法 → Err 且不改 params
    fn render(&self) -> ImageDocument;                    // original → 旋转 → 裁剪 → 曝光
}

/// 曝光调整参数（MCP 工具层）
struct ExposureParams {
    /// 曝光值，范围 -5.0 到 +5.0 EV（绝对参数）
    value: f64,
}

/// 裁剪参数
struct CropParams {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}
```

**曝光算法（v0.0.3）**：RGBA8 像素按 sRGB 解码为线性光，RGB 三通道乘以 `2^ev` 后钳制到 `[0,1]`，再编码回 sRGB 8 位；alpha 通道保持不变。`ev = 0.0` 时像素必须逐字节不变。建议用 256 项查找表避免逐像素 `powf`。

**裁剪算法（v0.0.4）**：`Crop::apply` 校验 `width > 0`、`height > 0`、`x + width <= 图宽`、`y + height <= 图高`（用防溢出加法）；不合法返回 `Err` 且不改动文档；合法则把像素替换为 `(x, y, width, height)` 区域（可用 `imageops::crop_imm(...).to_image()`），`name`/`path` 不变。

**旋转算法（v0.0.4）**：顺时针为正，`degrees` 非有限（NaN/±inf）→ `Err` 且不改文档。先按 `degrees.rem_euclid(360.0)` 规范化：
- 规范化为 0 → 不作任何改动（逐字节相同）；
- 规范化为 90/180/270（与整 90 的差 < 1e-6）→ 用 `imageops::rotate90/rotate180/rotate270` 精确旋转（`rotate90` 为顺时针，源 `(x,y)` → 目标 `(h-1-y, x)`）；
- 其他角度 → 绕图像中心顺时针旋转，画布扩展到外接矩形：`新宽 = ceil(|w·cosθ| + |h·sinθ|)`、`新高 = ceil(|w·sinθ| + |h·cosθ|)`（θ 为弧度）；输出初始为透明 `(0,0,0,0)`，目标像素中心 `(x+0.5, y+0.5)` 反向旋转映射回源坐标（像素中心坐标系），在源图内用双线性插值采样（含 alpha，越界分量按透明处理），越界像素保持透明。

**裁剪选区数学（v0.0.4，`src/ui/crop_tool.rs`）**：
- `pub enum CropRatio { Free, Square, FourThree, SixteenNine, ThreeTwo }`，`CropRatio::ALL: [CropRatio; 5]`，`label() -> &'static str` 依次为 `自由` / `1:1` / `4:3` / `16:9` / `3:2`，`aspect() -> Option<f32>` 依次为 `None` / `Some(1.0)` / `Some(4.0/3.0)` / `Some(16.0/9.0)` / `Some(1.5)`。
- `pub fn image_rect(viewport: (f32, f32, f32, f32), pan: (f32, f32), zoom: f32, image_size: (u32, u32)) -> (f32, f32, f32, f32)`：由视口矩形 `(x, y, w, h)`、平移与缩放算出图像显示矩形 `(left, top, w*zoom, h*zoom)`，与 `preview::image_view` 的定位一致（窗口坐标）。
- `pub fn screen_to_image(screen: (f32, f32), image_rect: (f32, f32, f32, f32), image_size: (u32, u32)) -> (f32, f32)`：把窗口坐标映射到图像像素坐标，结果钳制到 `[0, w] × [0, h]`。
- `pub fn selection_from_drag(anchor: (f32, f32), cursor: (f32, f32), image_size: (u32, u32), aspect: Option<f32>) -> Option<Crop>`：两端点都是图像像素坐标（先各自钳制到图像范围）。自由比例时取两点的外接矩形并四舍五入到整数像素；有比例 `r`（宽/高）时以锚点为固定角、朝光标方向取矩形，先令 `宽 = max(|dx|, |dy|·r)`、`高 = 宽 / r`，再按图像边界等比缩小，最后四舍五入取整并保证在界内。取整后宽或高为 0（拖拽小于 1 像素）返回 `None`。

> 说明：旧版此处写的 `EditOperation`/`DynamicImage` 为草案，以本节最新内容为准。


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
├─────────────────────────────────────────────────────────┤
│ [裁剪] [↺ 90°] [↻ 90°] [180°]  角度 ──●── +0°          │  ← 工具条 40px（v0.0.4）
├─────────────────────────────┬───────────────────────────┤
│                             │                           │
│                             │  ┌─────────────────────┐  │
│                             │  │ AI 回复消息           │  │
│      预览画布                │  │                     │  │
│      (图片居中显示)          │  │ 对话历史             │  │
│                             │  │                     │  │
│                             │  └─────────────────────┘  │
├─────────────────────────────┤  ┌─────────────────────┐  │
│ 调整栏：曝光 ──●── +0.50 EV [重置] │ [用户输入框]  [发送]  │  │
├─────────────────────────────┴───────────────────────────┤
│  状态栏：图片信息 | 操作历史 | 缩放比例                     │
└─────────────────────────────────────────────────────────┘
```

- **工具条**（v0.0.4）：位于标题栏下方、主区域上方，高 40px、全宽、背景 `panel`、下边框 `border`，仅当已打开图片时显示；普通模式为裁剪/旋转控件，裁剪模式切换为比例与确认/取消控件，详见 §4.3

- **调整栏**（v0.0.3）：仅横跨预览画布下方（状态栏上方），高 48px，仅当已打开图片时显示；含 `曝光` 标签、滑块（步进 0.05，范围 -5.0..=+5.0）、等宽数值文本与 `重置` 按钮
- **标题栏**：一体化自绘标题栏（高 40px），左侧为应用图标、标题与快捷操作按钮（打开、设置），右侧为窗口控制按钮（最小化、最大化、关闭；macOS 使用系统红绿灯）；标题栏空白区域可拖拽移动窗口、双击最大化。参考 ViewRS 的界面风格（仅参考设计，不复制其代码）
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

### 4.2 曝光调整交互（v0.0.3）

- **调整栏**几何：位于预览列底部（预览画布下方、状态栏上方），高 48px，背景 `panel`，上边框 `border`；无图片时不显示
- **滑块**：轨道宽约 220px、高 4px、圆角，已选部分用 `accent` 填充，圆形手柄约 12px，hover 时手柄放大/变亮；按下轨道任意位置直接跳到对应值，按住拖动实时更新；`Esc` 不适用。滑块映射：`fraction = (ev - MIN) / (MAX - MIN)`，拖动位置换算回 EV 后量化到 0.05 步进并钳制到 [-5.0, +5.0]。双击滑块把曝光重置为 0
- **数值文本**：固定宽度（约 72px，等宽字体或 tabular），格式 `0.00 EV` / `+0.50 EV` / `-0.25 EV`
- **重置按钮**：文字「重置」，点击后曝光归零并刷新预览
- **数据流**：滑块事件 → `EditSession::set_exposure(ev)` → `EditSession::render()` → 替换共享 `ImageDocument` 的像素 → 预览纹理重建（纹理缓存必须能感知像素变化，不能只按 name/width/height） → `cx.notify()`
- 打开新图片：`EditSession` 重建（曝光归 0），并重置缩放/平移视图
- 曝光变化后台渲染可以异步化，但最终只允许最新参数对应的画面生效（丢弃过期结果）；12MP 图片目标 <100ms（NF-PERF-01）

### 4.3 裁剪与旋转交互（v0.0.4）

- **工具条几何**：位于标题栏下方、主区域上方，高 40px、全宽，背景 `panel`、下边框 `border`，左右内边距约 16px；仅当已打开图片时渲染。控件 id：`toolbar-crop`、`toolbar-rotate-ccw`、`toolbar-rotate-cw`、`toolbar-rotate-180`、`toolbar-angle-slider`、比例按钮 `toolbar-ratio-free` / `toolbar-ratio-square` / `toolbar-ratio-four-three` / `toolbar-ratio-sixteen-nine` / `toolbar-ratio-three-two`、`toolbar-crop-confirm`、`toolbar-crop-cancel`
- **普通模式控件**（从左到右）：`裁剪`（按钮，id `toolbar-crop`）、`↺ 90°`、`↻ 90°`、`180°`（旋转按钮）、`角度` 标签 + 滑块（轨道宽约 140px，样式同曝光滑块：轨道高 4px、圆形手柄 12px，hover 变亮）+ 数值（约 48px 宽，等宽）；按钮样式同「重置」按钮（高 28px、圆角、`surface` 背景、`border` 边框、hover `accent` 边框）
- **角度滑块映射**（`src/ui/toolbar.rs` 纯函数，测试可见）：
  - `pub const TOOLBAR_HEIGHT: f32 = 40.0;`
  - `pub fn fraction_from_angle(degrees: f32) -> f32`：把角度按 `rem_euclid(360.0)` 规范化，映射到显示区间 `(-180, 180]`（大于 180 的值减 360，例如 270° → -90°），再换算 `fraction = (display + 180) / 360`，结果钳制在 `0.0..=1.0`（0° → 0.5，90° → 0.75，270° → 0.25，180° → 1.0）
  - `pub fn angle_from_fraction(fraction: f32) -> f32`：`fraction` 先钳制到 `0.0..=1.0`，`display = round(fraction * 360 - 180)`（-180..=180 整数），结果 `display.rem_euclid(360.0)`，返回 `[0, 360)` 的整数角度
  - `pub fn format_angle(degrees: f32) -> String`：规范化并四舍五入为整数后取显示值（大于 180 减 360），`0` → `"0°"`，否则 `"{:+}°"`（如 `+90°`、`-90°`、`+180°`、`-15°`）
- **旋转行为**：三个旋转按钮对 `EditSession` 当前角度叠加（`↺ 90°` 减 90、`↻ 90°` 加 90、`180°` 加 180），滑块直接设定绝对角度；角度变化 → `set_rotation` → `render()` → 替换共享文档 → 修订号递增 → `preview.reset_view()`（新尺寸适应窗口居中）→ `cx.notify()`。滑块按住拖动时实时更新
- **裁剪模式**：点击 `裁剪` 进入：`crop_mode = true`、清空选区、比例重置为 `自由`；工具条切换为：比例按钮组 `自由`/`1:1`/`4:3`/`16:9`/`3:2`（选中项 `accent` 高亮）、`确认裁剪`（id `toolbar-crop-confirm`，accent 背景）、`取消`（id `toolbar-crop-cancel`）、提示文案「在画布上拖拽选择裁剪区域」。裁剪模式下不显示旋转控件
- **选区拖拽**：裁剪模式下画布左键按下记录锚点（`screen_to_image` 换算到当前显示图像坐标），拖动中用 `selection_from_drag(anchor, cursor, 当前显示图像尺寸, 比例.aspect())` 更新选区，松开结束；在裁剪模式下画布左键拖拽不平移视口，滚轮缩放保持可用。选区坐标是当前显示图像（渲染后文档）的像素坐标
- **选区渲染**：选区用 2px `accent` 边框标出，选区外区域覆盖半透明暗色遮罩（可用 4 个矩形实现：上方、下方、左侧、右侧）；无选区时不绘制；遮罩层为绝对定位元素，位于图像之上（`preview::image_view` 之后），不拦截鼠标事件
- **确认裁剪**：要求当前选区存在（`selection_from_drag` 非 `None`），否则状态栏提示「请先在画布上拖拽选择裁剪区域」且不生效；有效时设 `base = session.params().crop.unwrap_or(Crop::new(0, 0, 旋转后宽, 旋转后高))`，新绝对矩形 `Crop::new(base.x + sel.x, base.y + sel.y, sel.width, sel.height)`，调用 `set_crop(Some(...))`；成功后 `render()` → 共享文档 → 修订号递增 → 退出裁剪模式、清空选区 → `preview.reset_view()`；失败则状态栏显示错误
- **取消裁剪**：点击 `取消` 或按 `Esc`（设置弹窗优先关闭）退出裁剪模式并清空选区，不调用 `set_crop`。打开新图片时退出裁剪模式、清空选区、比例回到 `自由`
- **选中/按键**：`on_key_down` 中 Esc 优先级为：设置弹窗打开时关闭弹窗；否则裁剪模式下退出裁剪模式
- **事件隔离**：裁剪模式下画布的 `on_mouse_down`/`on_mouse_move`/`on_mouse_up`/`on_mouse_exit` 走选区逻辑，不调用 `PreviewState::start_drag/drag_to`；普通模式保持既有平移行为
- **数据流**：所有旋转/裁剪修改都经 `EditSession` 参数重渲染，共享文档替换后预览纹理重建（指纹已包含 `EditParams` 与修订号）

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
| 曝光算法 | sRGB ↔ 线性光，RGB × 2^ev，256 项 LUT | 符合摄影学语义，性能满足实时预览 |
| 曝光参数语义 | 绝对参数（配合 `EditSession` 从原图重渲染） | 多次设置不累加，调回 0 即原图，符合非破坏性编辑原则 |
| 曝光参数范围校验 | 引擎/会话拒绝 NaN、无穷与超出 [-5,5] 的值并返回错误 | 与需求 F-EXP-01 和 MCP 工具描述一致 |
| 旋转方向 | 顺时针为正，与 `imageops::rotate90` 方向一致 | 与 MCP `rotate` 工具文档和用户直觉一致 |
| 任意角度旋转 | 画布扩展为外接矩形、透明背景、双线性插值；90° 整数倍走精确无损路径 | 兼顾质量与确定性，避免额外依赖 |
| 裁剪坐标系 | 裁剪矩形存于「旋转后图像」坐标；旋转角度变化时清空裁剪 | 避免旋转后裁剪越界的歧义，规则简单可预期 |
| 裁剪与旋转界面 | 新增高 40px 全宽工具条，裁剪模式切换控件 | 避免调整栏在最小窗口宽度下溢出，交互分区清晰 |

---

## 六、开发约定

- 所有代码注释使用简体中文
- 模块可见性：引擎和 MCP 模块 `pub(crate)`，不对外暴露内部实现
- 错误处理：引擎层返回 `Result<T, EngineError>`，不 panic
- 非破坏性编辑：引擎操作不修改原始图片数据，返回新的 `DynamicImage`
- 命名规范：Rust 标准 snake_case，类型 PascalCase