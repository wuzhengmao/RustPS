# RustPS 设计文档

> 版本：v0.2.24 | 最后更新：2027-01-02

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

> 说明（v0.0.6）：外部 MCP 客户端经 `rustps --mcp` 的 stdio 传输使用 §3.3 的工具；应用内 AI 对话不走 stdio，而是在同一进程内由对话控制器直接调用**同一份工具定义与执行器**（§3.4、§3.5），两端工具名称、参数与结果语义完全一致。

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
        ├── ui/adjust_bar.rs (调整栏：页签与曝光滑块等手动调整)
        ├── ui/white_balance_bar.rs (调整栏白平衡控件与映射纯函数，v0.0.5)
        ├── ui/filter_bar.rs (调整栏滤镜页签预设按钮，v0.0.14)
        ├── ui/levels_bar.rs (调整栏色阶页签滑块与映射，v0.0.15)
        ├── ui/detail_bar.rs (调整栏细节页签滑块与映射，v0.0.16)
        ├── ui/curve_bar.rs (调整栏曲线页签滑块与映射，v0.0.17)
        ├── ui/chat.rs       (对话面板与 ChatState，v0.0.7)
        ├── ui/text_input.rs (文本输入组件：纯状态 TextInputState + GPUI 实体，支持输入法组合，v0.0.7)
        ├── ui/ai_settings.rs(AI 设置草稿/校验/密文/环境变量提示纯函数，v0.0.7)
        ├── ui/theme.rs      (主题/样式)
        ├── settings.rs      (主题模式与配置持久化)
        ├── chat_sessions.rs (按图片路径索引的会话存储，v0.1.2)
        ├── llm/             (LLM 客户端与对话控制器，v0.0.6)
        │     ├── client.rs
        │     ├── controller.rs
        │     ├── context.rs (上下文预算与裁剪，v0.0.11)
        │     ├── skills.rs / memory.rs (技能与长期记忆，v0.0.12)
        │     └── vision.rs  (缩略预览图生成与 data URL，v0.1.2)
        ├── engine/          (修图引擎)
        │     ├── image.rs
        │     ├── session.rs (非破坏性编辑会话)
        │     ├── exposure.rs
        │     ├── crop.rs
        │     ├── white_balance.rs
        │     ├── filter.rs  (滤镜预设纯函数，v0.0.14)
        │     ├── levels.rs  (色阶纯函数与自动色阶，v0.0.15)
        │     ├── detail.rs  (降噪与锐化纯函数，v0.0.16)
        │     ├── curve.rs   (色调曲线 LUT 纯函数，v0.0.17)
        │     └── history.rs (撤销历史，v0.0.13)
        └── mcp/             (MCP 通信)
              ├── server.rs
              ├── executor.rs (共享会话执行器，v0.0.6)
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
    temperature_k: f32,           // 范围 2000.0..=50000.0，默认 6500.0（中性）
    tint: f32,                    // 范围 -1.0..=1.0，默认 0.0（中性）
}

impl EditSession {
    fn new(original: ImageDocument) -> Self;
    fn original(&self) -> &ImageDocument;
    fn params(&self) -> EditParams;
    fn set_exposure(&mut self, ev: f32) -> Result<()>;   // 校验有限且在 [-5,5]，越界返回 Err 且不改 params
    fn set_rotation(&mut self, degrees: f32) -> Result<()>; // 非有限 → Err；规范化到 [0,360)；角度变化时清空 crop
    fn set_crop(&mut self, crop: Option<Crop>) -> Result<()>; // 非 None 时按旋转后尺寸校验，不合法 → Err 且不改 params
    fn set_white_balance(&mut self, temperature_k: f32, tint: f32) -> Result<()>; // 任一非法（非有限或越界）→ Err 且不改 params
    fn auto_white_balance(&mut self) -> Result<()>;      // 由 original 估算并写入白平衡参数；失败 → Err 且不改 params
    fn render(&self) -> ImageDocument;                    // original → 旋转 → 裁剪 → 曝光 → 白平衡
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

**白平衡算法（v0.0.5）**：`WhiteBalance::new(temperature_k, tint)` 两个参数都必须是有限数且满足 `2000.0 <= temperature_k <= 50000.0`、`-1.0 <= tint <= 1.0`，否则 `apply` 与 `set_white_balance` 返回 `Err` 且不改动文档/`params`。通道增益按 `gains(temperature_k, tint) -> [f32; 3]`（`g = [g_r, g_g, g_b]`，归一化使 `g_g == 1.0`）计算：
- 色温部分：用色温到 RGB 的近似（参考 Tanner Helland 黑体近似：`t = T/100`，R: `t<=66 ? 255 : 329.698727446*(t-60)^-0.1332047592`，G: `t<=66 ? 99.4708025861*ln(t)-161.1195681661 : 288.1221695283*(t-60)^-0.0755148492`，B: `t>=66 ? 255 : (t<=19 ? 0 : 138.5177312231*ln(t-10)-305.0447927307)`，各通道钳制到 [0,255]）。令 `ref = kelvin_rgb(6500.0)`、`src = kelvin_rgb(T)`，色温增益 `base_c = ref_c / src_c`；再除以 `base_g` 使绿色增益为 1。方向：`T > 6500` 画面变暖（`g_r > g_b` 递增），`T < 6500` 变冷，`T == 6500` 时 `base = [1,1,1]`。
- 色调部分：`f_r = f_b = 1.0 + 0.25 * tint`、`f_g = 1.0 - 0.25 * tint`；最终 `g_c = base_c * f_c / (base_g * f_g)`（即仍以绿色为 1）。因增益始终以绿色归一化为 1，绿色通道数值在色调调整时保持不变；`tint > 0` 时红蓝相对增强（画面偏洋红），`tint < 0` 时红蓝相对减弱（画面偏绿）；`tint == 0` 不变。
- 应用：RGBA8 像素保持 sRGB 8 位不动，直接对 RGB 三通道乘以增益（`clamp(round(c * g_c), 0, 255)`），alpha 不变；`temperature_k == 6500.0 && tint == 0.0` 时增益必须精确为 `[1,1,1]`，像素逐字节不变（该路径直接返回，不做乘法/舍入）。

**自动白平衡算法（v0.0.5）**：`auto_white_balance` 对 `original` 的像素求 RGB 均值 `mr, mg, mb`（0..255 浮点，全部像素计入；任一均值为 0 → 返回 `Err` 且不改 `params`，界面提示「无法自动校正白平衡：图像过暗」）。目标增益（以 G 为基准）`tr = mg / mr`、`tb = mg / mb`。在 `T ∈ [2000, 50000]` 内二分求 `T` 使 `g_r(T, 0)/g_b(T, 0) ≈ tr/tb`（目标比率超出可达范围时取端点 2000 或 50000），再由所需 `g_r/g_g` 比例反解 `tint`（`m = (1+0.25t)/(1-0.25t)`，`t = (m-1)/(0.25(m+1))`，钳制到 [-1, 1]；取 R 与 B 两侧目标解的平均或任一侧均可，只要满足验收断言），最后经 `set_white_balance` 写入。验收性质：偏黄纯色图（如 `(200,180,120)`）自动校正后渲染结果的通道均值最大值/最小值之比严格小于校正前；中性灰图（如 `(128,128,128)`）自动后 `|temperature_k - 6500| <= 100` 且 `|tint| <= 0.05`。

> 说明：旧版此处写的 `EditOperation`/`DynamicImage` 为草案，以本节最新内容为准。


### 3.3 MCP Tool 定义（v0.0.6 起）

工具清单以本节为准，MCP 服务与应用内 AI 对话共用同一份工具定义与执行语义（见 §3.4）。

| Tool 名称 | 参数 | 成功返回值（`ok: true` 之外） | 描述 |
|---|---|---|---|
| `open_image` | `path: string` | `path, width, height, format` | 打开图片文件，编辑参数重置为默认 |
| `save_image` | `path: string` | `path, width, height` | 写出当前渲染结果 |
| `get_image_state` | 无 | `open`，以及 `image{width,height,format}` 与 `params` | 查询当前图片与全部编辑参数 |
| `adjust_exposure` | `ev: float` | `before, after` | 把曝光设为 `ev`（-5..5 EV） |
| `crop` | `x, y, width, height: uint` | `before, after` | 在当前显示图像坐标中裁剪 |
| `rotate` | `degrees: float` | `before, after` | 把顺时针旋转设为 `degrees`（规范化到 [0,360)） |
| `adjust_white_balance` | `temperature_k: float, tint?: float` | `before, after` | 把色温/色调设为给定值（2000–50000K，-1..1） |
| `apply_filter` | `preset: string` | `before, after` | 把滤镜设为给定预设（v0.0.14，见 §3.13） |
| `adjust_levels` | `black_point: float, white_point: float, gamma: float` | `before, after` | 设置色阶黑场/白场/伽马（v0.0.15，见 §3.14） |
| `adjust_detail` | `sharpen_amount: float, denoise_strength: float` | `before, after` | 设置锐化与降噪强度（v0.0.16，见 §3.15） |
| `adjust_curve` | `shadows: float, midtones: float, highlights: float` | `before, after` | 设置色调曲线三个锚点的输出值（v0.0.17，见 §3.16） |
| `detect_faces` | 无 | `faces`（人脸框、置信度、5 个关键点） | 检测当前渲染结果中的人脸（v0.2.2，见 §3.26） |

- 所有成功结果为 `{"ok": true, ...}`；失败为 `{"ok": false, "error": "可读中文原因"}` 且 MCP 层 `isError: true`。
- `<params>`：`{"exposure_ev": f32, "rotation_degrees": f32, "crop": {"x","y","width","height"} | null, "temperature_k": f32, "tint": f32, "filter": "<id>", "levels": {"black_point": f32, "white_point": f32, "gamma": f32}, "detail": {"sharpen_amount": f32, "denoise_strength": f32}, "curve": {"shadows": f32, "midtones": f32, "highlights": f32}}`（`filter` 自 v0.0.14、`levels` 自 v0.0.15、`detail` 自 v0.0.16、`curve` 自 v0.0.17 增加）。
- `format` 取图片文件扩展名小写，未知时为 `"unknown"`；`image` 的宽高为当前渲染结果的尺寸。
- 旧版此表中的 `crop_image`、`rotate_image`、`value`、`temperature` 等为草案命名，已由实际上线名称取代。

### 3.4 工具注册表与编辑会话后端（v0.0.6）

- **后端状态**：工具针对非破坏性编辑会话 `EditSession` 工作。`--mcp` 进程持有自己的会话（`open_image` 前为空）；GUI 进程的 `App` 不再持有未使用的 `RustPsServer` 字段（移除 `App.mcp`），预览只读的共享文档 `App.image` 保持现状。
- **工具调用映射**（工具 → 会话操作）：
  - `open_image(path)` → `ImageDocument::open(path)` → `EditSession::new(doc)`；失败时保留原会话不变。
  - `save_image(path)` → `session.render().save(path)`；未打开图片失败。
  - `get_image_state()` → `{"open": false}` 或 `{"open": true, "image": {...}, "params": {...}}`。
  - `adjust_exposure(ev)` → `session.set_exposure(ev)`；`rotate(degrees)` → `session.set_rotation(degrees)`；`adjust_white_balance(temperature_k, tint)` → `session.set_white_balance`；`crop(x,y,w,h)` → 以当前裁剪 `(x,y)` 为原点累加得到叠加后的矩形（与 `App::confirm_crop` 的 `base.x + selection.x` 规则一致）→ `session.set_crop(Some(叠加后))`。
  - 调整类结果：`before` 为调用前 `params`，`after` 为调用成功后 `params`；失败时无 `after` 且参数未变。
- **工具定义唯一来源**：工具注册表（名称、描述、参数 JSON schema、执行语义）同时供 MCP 服务注册与 LLM `tools` 请求使用。参数 schema 由既有参数结构（`ExposureParams`、`CropParams`、`RotateParams`、`WhiteBalanceParams` 及新增 `OpenImageParams`、`SaveImageParams`）经 `schemars` 生成；`get_image_state` 无参数（schema 为无属性对象）。
- **结果编码**：工具结果内容为 JSON 文本（成功 `{"ok": true, ...}`、失败 `{"ok": false, "error": "..."}`）；失败时 MCP 结果标记 `isError: true`。浮点按 serde_json 默认序列化；`tint` 缺省为 `0.0`。
- **`--mcp` 模式端到端**：测试以 `env!("CARGO_BIN_EXE_rustps")` 启动 `--mcp`，经 stdin/stdout 发送 newline-delimited JSON-RPC：`initialize` → `notifications/initialized` → `tools/list`（v0.0.17 起 11 个工具）→ `tools/call open_image` → `get_image_state` → `adjust_exposure(ev=1.0)` → `adjust_white_balance` → `save_image`（断言输出文件存在且尺寸正确）。所有测试不得访问外网。

### 3.5 LLM 客户端与对话控制器（v0.0.6）

- **配置**（`src/settings.rs`）：`Settings` 结构体保持仅 `theme` 字段（既有测试以 `Settings { theme: mode }` 字面量构造，增字段会破坏编译）。`LlmConfig`（`base_url`、`model`、`api_key` 三个 `String`，serde `default`）通过伴生 API `load_llm_config_from`/`load_llm_config`/`save_llm_config_to`/`save_llm_config` 读写 `settings.json` 的 `llm` 对象，`save_to` 保存主题时保留该对象；旧 `settings.json` 缺 `llm` 时用默认值，默认值为 `https://api.openai.com/v1`、`gpt-4o-mini`、空。环境变量 `RUSTPS_LLM_API_KEY`/`RUSTPS_LLM_BASE_URL`/`RUSTPS_LLM_MODEL` 非空时覆盖配置文件值；生效配置 api_key 为空视为「未配置」，发起对话前直接返回错误且不发网络请求。
- **HTTP 依赖**：新增一个基于 rustls 的 HTTP 客户端依赖（`ureq` 或 `reqwest`，由实现选择），不得依赖系统 OpenSSL / native-tls；仅 LLM 客户端使用。
- **LLM 客户端**（新模块，如 `src/llm/`）：
  - 请求：`POST {base_url.trim_end_matches('/')}/chat/completions`，头 `Authorization: Bearer {api_key}`、`Content-Type: application/json`，体 `{"model", "messages", "tools", "tool_choice": "auto"}`。
  - 消息 JSON（OpenAI 兼容）：`{"role":"system","content":...}`；`{"role":"user","content":...}`；助手工具调用 `{"role":"assistant","content": null | "...", "tool_calls":[{"id","type":"function","function":{"name","arguments"}}]}`；工具结果 `{"role":"tool","tool_call_id","content":"<结果 JSON 文本>"}`。
  - `tools` 数组：`[{"type":"function","function":{"name","description","parameters": <JSON schema>}}]`，来自 §3.4 注册表。
  - 解析：`choices[0].message.content`（可空）与 `choices[0].message.tool_calls[]`（`id`、`function.name`、`function.arguments` 字符串再解析为 JSON，解析失败按参数非法处理）；响应非 JSON 或缺 `choices[0]` 报错。
  - 超时 60 秒/请求；错误消息中文可读，含 HTTP 状态码或网络错误原因，响应正文截断 ≤300 字符。
- **对话控制器**（不依赖 GPUI，可同步驱动）：
  - 持有对话历史（system 由控制器内置）、生效 LLM 配置、模型客户端接口、工具执行接口（应用内为当前编辑会话，MCP 为共享会话，测试为假实现）。
  - 一次用户消息：追加用户消息 → 最多 8 次模型请求；每次拿到 `tool_calls` 则执行工具并回传 `role:"tool"` 消息后继续，拿到无 `tool_calls` 的文本回复则把该文本作为助手消息追加历史并结束；达到上限仍有工具调用则结束并返回「达到工具调用上限」说明。
  - 失败（未配置 key、网络、协议错误）返回错误，历史不追加虚假助手消息；工具执行失败或未知工具/坏 JSON 则以 `{"ok": false, "error": ...}` 回传并继续循环。
  - 系统提示词固定包含：身份（RustPS 修图助手）、工具用途、调整是绝对参数（先 `get_image_state` 再设置）、回答简洁并跟随用户语言。
- **测试要求（全部离线）**：
  - 假 HTTP 服务：`std::net::TcpListener` 绑定 `127.0.0.1:0` 返回脚本化响应，验证客户端请求方法/路径/鉴权头/请求体（含 `tools`、`tool_choice`、`messages` 中回传的 `tool` 结果）与解析（`tool_calls`、空 `content`、非 2xx、坏 JSON）。
  - 假模型/假工具驱动控制器：第一轮返回工具调用、第二轮返回文本 → 断言工具被调用一次、历史与最终文本正确；连续 9 轮工具调用 → 断言 8 次请求后停止并给出上限提示；未知工具/坏 JSON → 断言回传错误且继续。
  - 工具定义一致性：MCP 服务工具名集合（v0.0.17 起 11 个）与 LLM `tools` 数组名称集合相等；每个参数 schema 为 `type: object`。

---

### 3.6 对话面板、AI 设置与共享编辑会话（v0.0.7）

- **共享编辑会话**：`App.session` 改为 `SharedSession`（`Arc<Mutex<Option<EditSession>>>`），与 `SessionToolExecutor` 共享同一实例；手动调整（曝光/旋转/裁剪/白平衡）在锁内修改会话并渲染。`SharedImage`（`App.image`）仍是预览源的共享文档。`--mcp` 进程不受影响。
- **对话控制器扩展**（`src/llm/controller.rs`）：
  - `#[derive(Debug, Clone, PartialEq)] pub struct ExecutedStep { pub tool: String, pub arguments: Value, pub ok: bool, pub error: Option<String> }`
  - `impl ExecutedStep { pub fn summary(&self) -> String }`：无参数 `"{tool}() · 成功"`；有参数 `"{tool}(k=JSON, ...) · 成功"`（键按升序，值 `serde_json::to_string`）；失败时把 ` · 成功` 换成 ` · 失败：{error}`（`error` 为 `None` 时取空串）。
  - `ChatController::steps(&self) -> &[ExecutedStep]`：**最近一次 `send`** 的步骤，`send` 开始时清空；`set_config(&mut self, config: LlmConfig)` 更换配置并保留历史；其余行为与 §3.5 一致。
- **对话状态**（`src/ui/chat.rs`，类型从 `app.rs` 移入）：`ChatRole { User, Assistant, System }`；`ChatMessage { role, content, steps: Vec<ExecutedStep> }`；`ChatState { messages: Vec<ChatMessage>, is_busy: bool }`，`ChatState::push_user/push_assistant/push_system` 追加消息（`push_assistant` 带走 `steps`）。
- **文本输入组件**（`src/ui/text_input.rs`）：`TextInputState { value: String, cursor: usize }`（`cursor` 为字节下标且总在字符边界）提供纯方法 `new()`, `value() -> &str`, `set_value(&str)`（光标移到末尾）, `insert(&str)`, `backspace()`, `delete()`, `move_left()`, `move_right()`, `home()`, `end()`, `clear()`, `text_range() -> Range<usize>`（恒为 `cursor..cursor`）, `replace_range(range, text)`（用于输入法组合与粘贴，`range` 越界或不在字符边界时按空范围插入到尾部/就近处理，不得 panic）, `backspace`/`delete`/移动不得跨字符边界 panic。`pub struct TextInput` 为 GPUI 实体，封装 `TextInputState` 并实现 `EntityInputHandler`（`text_for_range`、`selected_text_range`、`marked_text_range`、`replace_text_in_range`、`unmark_text`、`bounds_for_range`、`character_index_for_point`），渲染文本与闪烁光标，`id/group` 可传入，`Enter` 触发构建时传入的回调，`set_value`/`value` 读写状态并 `cx.notify()`。输入框视觉：高约 32px、圆角、`surface` 背景、`border` 边框，聚焦时 `accent` 边框。
- **AI 设置纯逻辑**（`src/ui/ai_settings.rs`）：`AiSettingsDraft { base_url, model, api_key }`，`from_llm_config(&LlmConfig)`、`validate(&self) -> Result<LlmConfig, String>`（trim 三个字段；错误文案分别为「Base URL 不能为空」「Base URL 必须以 http:// 或 https:// 开头」「模型名称不能为空」；`api_key` 可为空）；`mask_secret(&str) -> String`（每个字符替换为一个 `•`）；`env_override_hint(env: &impl Fn(&str) -> Option<OsString>) -> Option<&'static str>`（三个 `RUSTPS_LLM_*` 任一非空时返回「部分配置由环境变量覆盖，保存后仅对未被覆盖的项生效」）。
- **App 集成**：`App.chat` 保存对话状态；`App.chat_input: Entity<TextInput>` 单行输入；`App.chat_controller: Arc<Mutex<ChatController>>`（`OpenAiClient` + `SessionToolExecutor(shared_session)`，配置取自 `settings::effective_llm_config`）。发送流程：`trim` 后为空或 `is_busy` 则忽略；否则 `push_user`、`is_busy = true`、清空输入框、`cx.notify()`；把控制器取出到后台任务（`cx.background_executor().spawn` 或 std 线程 + GPUI 定时器轮询，二者任选）执行 `send`；回到界面线程后按成功/失败更新 `ChatState`，写入当前会话步骤，再同步预览（见 §4.5）。后台执行期间不得持有 `SharedSession` 锁跨越 `send` 调用；界面渲染只在取参数时短暂加锁。
- **AI 设置弹窗**：`ui/settings.rs` 分类导航「外观」「AI」，`App.settings_category: SettingsCategory { Appearance, Ai }`；AI 页由三个 `TextInput` 实体承载 Base URL / 模型 / API Key（API Key 以 `mask_secret` 渲染），底部「保存」按钮调用 `AiSettingsDraft::validate`，成功后 `settings::save_llm_config` 写入配置文件、用 `settings::effective_llm_config` 调用 `chat_controller.lock().unwrap().set_config(...)`，并显示「已保存」或错误文案。打开设置弹窗时三个输入框以当前配置文件值（`settings::load_llm_config`）重新填充。

### 3.7 DSH MCP 注册与离线端到端测试（v0.0.8）

- **原理**：DeepSeek Harness 支持 `dsh --profile headless --patch <yaml> --json <任务>` 一次性会话；`--patch` 为 profile 补丁列表，带 `id` 的行替换字段且 `config` 整体替换，`insert: [...]` 追加行。测试补丁含三部分：
  1. `llm-pi-ai` 行：`providers.fake = { api: openai-completions, baseURL: "http://127.0.0.1:<端口>/v1", apiKeyEnv: "RUSTPS_DSH_E2E_KEY", models: [{ id: "fake-model", name: "Fake Model", contextWindow: 128000 }] }`（`config` 整体替换，故只需列出 fake 路由）；
  2. `agent-default-model` 行：`{ provider: "fake", model: "fake-model" }`；
  3. `insert`: 一条 `@deepseek-ai/dsh-mcp-client` 行：`{ serverName: "rustps", transport: "stdio", command: <rustps 可执行文件绝对路径>, args: ["--mcp"], failOnStartupError: true, startupTimeoutMs: 15000 }`。
- **DSH 行为要点（探针实测，测试实现需遵守）**：
  - 对 `/v1/chat/completions` 的请求固定带 `stream: true`，假服务必须回 SSE：`Content-Type: text/event-stream`，正文为若干 `data: <chunk JSON>\n\n` 加结尾 `data: [DONE]\n\n`；chunk 形如 `{id, object:"chat.completion.chunk", created, model, choices:[{index:0, delta, finish_reason}]}`。工具调用轮：`delta: {role:"assistant", tool_calls:[{index:0, id, type:"function", function:{name, arguments (JSON 字符串)}}]}` 且 `finish_reason: "tool_calls"`；文本轮：`delta: {role:"assistant", content: "..."}` 且 `finish_reason: "stop"`。缺 `finish_reason` 时 DSH 报 `TRANSPORT: Stream ended without finish_reason`。
  - MCP 工具以 `mcp__<serverName>__<toolName>` 暴露，RustPS 共 11 个（v0.0.17 起）。
  - DSH 会额外发送 `tools` 为空的辅助请求（实测首次会话出现 `tools=0, messages=2`）：假服务对此返回普通文本（`finish_reason: "stop"`）且不推进工具脚本；脚本推进只看请求中 `role:"tool"` 消息的条数。
  - `headless` profile 禁用了 `credentials-local`，无法读本机凭据；自定义 provider 的 `apiKeyEnv` 指向测试进程设置的环境变量（如 `RUSTPS_DSH_E2E_KEY=test`），不依赖真实 API Key。
  - 会话隔离：`DSH_HOME=<临时目录>`，把真实 `~/.dsh/profiles`（及存在时的 `~/.dsh/skills`）以软链放入临时目录，会话写入 `<临时目录>/sessions`，不污染真实 DSH 数据。
- **测试实现**（`tests/dsh_mcp_e2e.rs`，gated）：
  - 内置 HTTP 假服务：`std::net::TcpListener` 绑 `127.0.0.1:0`，按 `Content-Length` 读取请求体、按 SSE 写回；记录每次请求的 `tools` 名称列表与 `role:"tool"` 结果文本；响应在后台线程处理，测试结束关闭监听并回收线程（或 daemon 化，确保不阻塞退出）。
  - 输入图：用 `image` crate 生成 16x16 `Rgb<u8>(100,100,100)` PNG；输出图断言像素 R 通道高于输入（如 > 100）。
  - 子进程：`std::process::Command` 运行 `dsh`（`--profile headless --patch <yaml> --json <任务>`，cwd 为临时目录，`env("DSH_HOME", temp)`、`env("RUSTPS_DSH_E2E_KEY", "test")`、`env("PATH", 继承)`）；用线程读取 stdout/stderr，超时（120s）未结束则 kill 子进程并测试失败。
  - NDJSON 事件断言：`type: "tool_call"`（`tool`、`input`、`callId`）、`type: "tool_result"`（`status`、`result`）、`type: "final"`（`reason.kind`、`text`）；按需求 §2.9 断言。
  - 门控：未设 `RUSTPS_DSH_E2E=1` 或找不到 dsh 时直接返回并打印跳过原因（测试通过）；设了变量则必须真实执行并通过。
- **示例补丁与文档**：`docs/dsh/rustps-mcp.patch.yml` 为带注释模板（`command` 占位 `<RustPS 可执行文件绝对路径>`；`apiKeyEnv` 指向用户自己的环境变量名，或直接使用 DSH 自身的 provider 配置）；`docs/dsh-mcp.md` 给出临时注册命令、工具名前缀说明、在 DSH 会话中的修图示例和测试运行命令。
- **不改生产代码**：本版本不动 `src/`；若端到端测试暴露 MCP 缺陷，报告需单列并修复（附说明）。

---

### 3.8 模型档案与模型列表（v0.0.9）

- **数据结构**（`src/settings.rs`）：
  - `ModelProfile { id, name, base_url, model, api_key }`（serde `default` 容错）：`from_llm_config(id, name, &LlmConfig)`、`to_llm_config()`、`summary()`（「{name} · {model}」）。
  - `ModelSettings { profiles: Vec<ModelProfile>, active_id: Option<String> }`：`with_default_profile(&LlmConfig)`（单个「默认」档案 `id="default"`）、`active()`（`active_id` 对应档案，缺失或悬空回退第一个，空列表返回 `None`）、`active_config()`（`active()` 转 `LlmConfig`，否则默认配置）、`set_active(id)`（存在才切换）、`upsert_profile(profile)`（按 id 替换或追加；`active_id` 为空时设为该 id）、`remove_profile(id)`（删除；删的是当前选中则回退剩余第一个）、`new_profile_id()`（最小未占用的 `profile-<n>`）、`normalize()`（`active_id` 悬空或空且有档案时取第一个）。
  - `validate_profile_name(name)`：trim 后为空 → 「档案名称不能为空」；字符数 > 40 → 「档案名称不能超过 40 个字符」。
  - 持久化：`load_model_settings_from(path)` / `load_model_settings()` / `save_model_settings_to(path, settings)` / `save_model_settings(settings)`。`models` 键缺失或无效时由 `load_llm_config_from(path)` 迁移出单个「默认」档案。`save_model_settings_to` 保留文件其他键（`theme` 等），写入 `models`，并把 `llm` 写成当前选中档案的 `LlmConfig`（保持旧 `load_llm_config_from` 语义）。
  - 生效配置：`effective_model_config(settings, env)` = `resolve_llm_config(&settings.active_config(), env)`，即选中档案 + `RUSTPS_LLM_*` 环境变量覆盖。
- **模型列表**（`src/llm/client.rs`）：
  - `parse_models_response(body) -> Result<Vec<String>, String>`：解析 `{"data":[{"id": "..."}]}`，按顺序收集非空字符串 `id`（跳过非字符串或空 id）；非法 JSON 错误以「模型列表响应不是合法 JSON：」开头，缺 `data` 数组为「模型列表响应缺少 data 数组」。
  - `list_models(config) -> Result<Vec<String>, String>`：API Key 空白时直接返回未配置错误（与聊天相同文案，不发网络请求）；`GET {base_url.trim_end_matches('/')}/models`，头 `Authorization: Bearer {api_key}`；HTTP 非 2xx 错误以「获取模型列表失败：HTTP 状态码 {code}」开头（有正文时附「，响应：{截断 300 字符}」）；网络错误以「获取模型列表网络请求失败：」开头；成功时走 `parse_models_response`。
- **App 集成**（`src/app.rs`）：启动时 `load_model_settings()` → `effective_model_config` 构造对话控制器；AI 设置页三个输入框与档案名称输入框由当前选中档案预填；`select_model_profile(id)` 切换 → 保存 → 重算生效配置 → `chat_controller.set_config` → 重载输入框 → 关闭菜单；`save_ai_settings` 校验三字段与名称后写回当前选中档案并保存；`fetch_models` 用当前输入值校验后 `resolve_llm_config` 再后台 `list_models`，结果/错误存入 `App.ai_models` / `App.ai_models_error`。控制器配置切换后对下一次 `send` 立即生效（不重建对话历史）。

### 3.9 流式调用与取消（v0.0.10）

- **SSE 解析**（`src/ui` 无关，`src/llm/client.rs`）：
  - `pub const CANCELED_MESSAGE: &str = "已取消生成";`
  - `pub fn sse_data_payload(line: &str) -> Option<&str>`：去行尾 `\r`/`\n` 后 trim；以 `data:` 开头返回载荷（trim 后，可为空串），否则 `None`。
  - `pub struct SseAccumulator`：`new()`、`push_line(&mut self, line, on_delta: &mut dyn FnMut(&str)) -> Result<(), String>`、`is_done()`、`finish(self) -> Result<ChatResponse, String>`。状态机：忽略非 data 行；`[DONE]` 标记结束；空载荷忽略；JSON 解析失败「SSE 行不是合法 JSON：{error}」；缺 `choices` 数组或 `choices[0]` 非对象「SSE 响应缺少 choices[0]」；`delta.content` 追加并回调；`delta.tool_calls` 按 `index`（缺省 0）合并 `id`/`function.name`/`function.arguments` 片段（缺字段仅拼已有片段，未知 index 新建 `ToolCall`）；`finish()` 无任何 choices 时「流式响应为空」，否则 `ChatResponse { content: 空则 None, tool_calls: 按 index 升序 }`。
  - `pub fn parse_sse_response(body: &str, on_delta: &mut dyn FnMut(&str)) -> Result<ChatResponse, String>`：按行喂入，`is_done()` 后停止，最后 `finish()`。
  - `pub fn chat_completion_stream(config, messages, tools, on_delta: &mut dyn FnMut(&str), should_cancel: &dyn Fn() -> bool) -> Result<ChatResponse, String>`：未配置与 `chat_completion` 同样的错误；`should_cancel()` 为真时不发请求直接返回 `CANCELED_MESSAGE`；请求体为 `{model, messages, tools, tool_choice:"auto", stream:true}`；HTTP/网络错误沿用 `chat_completion` 文案，读取流失败为「LLM 响应读取失败：{error}」；逐行读取（`BufReader::lines()`）每行前后检查 `should_cancel()`，为真立即返回 `CANCELED_MESSAGE`；`is_done()` 跳出；`finish()`。
- **模型接口**：`ChatModel` 新增带默认实现的方法
  `fn complete_stream(&self, config: &LlmConfig, messages: &[ChatMessage], tools: &[Value], on_delta: &mut dyn FnMut(&str), should_cancel: &dyn Fn() -> bool) -> Result<ChatResponse, String>`，默认实现检查取消后调用 `self.complete`（忽略 `on_delta`）。`OpenAiClient::complete_stream` 调 `chat_completion_stream`；`complete` 保持非流式不变。
- **控制器**（`src/llm/controller.rs`）：`send_stream(&mut self, user_text: &str, on_delta: &mut dyn FnMut(&str), should_cancel: &dyn Fn() -> bool) -> Result<String, String>`：清空 `steps`；未配置错误同前；首次请求前 `should_cancel()` 为真即返回 `CANCELED_MESSAGE`（不 push 用户消息）；记录 `turn_start = history.len()` 后 push 用户消息；循环 `0..MAX_MODEL_REQUESTS`：请求前检查取消、调用 `complete_stream`、响应后检查取消、无 `tool_calls` 时追加 assistant 文本并返回、有 `tool_calls` 时追加 assistant 消息并逐个执行（执行前检查取消）、第 8 次返回 `LIMIT_MESSAGE`。任一取消点触发「回滚」：`history.truncate(turn_start)；steps.clear()`，返回 `Err(CANCELED_MESSAGE)`。`send` 委托 `send_stream(user_text, &mut |_| {}, &|| false)`，行为与 v0.0.9 一致。
- **界面事件流**（`src/app.rs`）：`App.cancel_flag: Arc<AtomicBool>`；私有 `enum ChatStreamEvent { Delta(String), Done(Result<(String, Vec<ExecutedStep>), String>) }`；`send_chat` 发送前 `cancel_flag.store(false)` 并 `chat.begin_streaming()`；后台任务锁控制器执行 `send_stream`，`on_delta` 里 `tx.send(Delta)`，结束后发送 `Done(outcome.map(|text| (text, steps)))`；界面线程 `cx.spawn_in` 用 `cx.background_executor().timer(Duration::from_millis(30)).await` 循环排空 `rx.try_recv()`：`Delta` → `chat.append_streaming` 并刷新；`Done` → `finish_chat` 并结束循环；`update_in` 失败（应用已退出）也结束循环。`finish_chat` 先 `take_streaming()` 清空流式文本再追加消息（`Ok` → `push_assistant`，`Err` → `push_system`，取消即「已取消生成」）、`sync_preview_from_session()`。`cancel_chat` 置 `cancel_flag = true` 并刷新。
- **状态**（`src/ui/chat.rs`）：`ChatState` 新增 `pub streaming: String` 与 `begin_streaming()`/`append_streaming(delta)`/`take_streaming() -> String`。

### 3.10 会话管理与上下文（v0.0.11）

> v0.1.2 起：多会话模型与菜单被 §3.18 替换（按图片单会话）；上下文预算、工具结果截断与裁剪逻辑（`context.rs`）继续沿用。

- **会话模型**（`src/chat_sessions.rs`）：`SessionRole { User, Assistant, System }`（serde rename_all = "lowercase"）；`SessionStep { tool: String, arguments: Value, ok: bool, error: Option<String> }`；`SessionMessage { role: SessionRole, content: String, steps: Vec<SessionStep> }`；`ChatSession { id: String, title: String, messages: Vec<SessionMessage> }`；`ChatSessions { sessions: Vec<ChatSession>, active_id: Option<String> }`（serde default 容错，未知字段忽略）。
  - `ChatSessions` 方法：`Default`（单个 `session-1`/「新会话」/active）；`active() -> Option<&ChatSession>`；`active_id() -> Option<&str>`；`set_active(&mut self, id: &str) -> bool`；`new_session(&mut self) -> String`（取最小未占用 `session-<n>`，追加并设为 active）；`upsert(&mut self, session: ChatSession)`；`remove(&mut self, id: &str) -> bool`（删空则补默认会话；删 active 则 active 取第一个）；`rename(&mut self, id: &str, title: &str) -> bool`（trim 空拒绝）；`normalize(&mut self)`；`auto_title(text: &str) -> String`（trim 前 20 字符 + 「…」；空 → 「新会话」）。
  - 转换：`session_messages_from_chat`、`chat_messages_from_session`、`llm_history_from_session`（跳过 System，不重放工具步骤）。`SessionStep` 与 `ExecutedStep` 互转保留 tool/arguments/ok/error。
  - 持久化：`sessions_path_for(platform, env)` 返回与 `settings.json` 同目录的 `sessions.json`（Windows `%APPDATA%/RustPS/sessions.json`，Unix `$XDG_CONFIG_HOME|~/.config/rustps/sessions.json`）；`load_chat_sessions_from`/`load_chat_sessions`（缺失或非法 JSON → 默认单会话）；`save_chat_sessions_to`/`save_chat_sessions`（pretty JSON，自动建目录）。`src/lib.rs` 增加 `pub mod chat_sessions;`。
- **上下文预算**（`src/llm/context.rs`，`src/llm/mod.rs` 增加 `pub mod context;`）：
  - 常量 `MAX_HISTORY_CHARS = 24_000`、`MAX_TOOL_RESULT_CHARS = 12_000`、`TOOL_RESULT_HEAD_CHARS = 4_000`、`TOOL_RESULT_TAIL_CHARS = 4_000`（单位：字符，`chars().count()`）。
  - `estimate_message_chars(&ChatMessage) -> usize`：System/User = content + 8；Assistant = content 字符 + Σ(tool_call.id + tool_call.name + tool_call.arguments + 8) + 8；Tool = content + tool_call_id + 8。
  - `estimate_history_chars(&[ChatMessage]) -> usize`。
  - `compact_tool_result(tool: &str, content: &str) -> String`：≤ 12,000 字符原样；否则 `前 4000 字符 + "\n[TOOL RESULT COMPACTED FOR CONTEXT] 原始 {total} 字符，已省略 {omitted} 字符（工具 {tool}）\n" + 后 4000 字符`。
  - `trim_history(history: &mut Vec<ChatMessage>, budget_chars: usize) -> usize`：先判总估算 ≤ 预算直接返回 0；首条 System 永不删除；从尾向前累加保留不超过预算的最长后缀；后缀起点不是 User 则向后推进到最近的 User（无 User 时只保留最后一条）；`drain` 丢弃中间消息，返回移除条数；若丢弃后仅剩 System 则保留最后一条。
- **控制器**（`src/llm/controller.rs`）：`send_stream` 每次请求前 `trim_context()`；工具结果入历史前 `compact_tool_result(&call.name, &result.to_string())`；`trim_context() -> usize`、`set_history(Vec<ChatMessage>) -> ()`（过滤 System 后前置 `SYSTEM_PROMPT`，并 `steps.clear()`）、`clear_history()`（回到仅系统提示与空步骤）；取消回滚改为从 `history` 末尾弹出直到移除本轮用户消息（content 等于本轮 `user_text` 的 User 消息；找不到则弹到只剩系统提示），不再使用 `turn_start` 下标，避免与裁剪冲突。
- **App 集成**（`src/app.rs`）：新增 `chat_sessions: ChatSessions`、`session_menu_open: bool`、`renaming_session: bool`、`session_name_input: Entity<TextInput>`（id `chat-session-rename-input`）；启动时 `load_chat_sessions()` 并装载 active 会话消息与控制器历史；`send_chat` 首条消息自动设标题并保存；`finish_chat` 保存；新增 `toggle_session_menu`、`select_session(id)`、`new_chat_session()`、`delete_chat_session()`、`confirm_rename_session()`；`is_busy` 时切换 / 新建 / 删除 / 重命名均忽略；保存失败忽略不阻塞对话。

### 3.11 技能与记忆（v0.0.12）

- **技能模块**（`src/llm/skills.rs`，`src/llm/mod.rs` 增加 `pub mod skills;` 与导出）：
  - `pub struct Skill { pub id: String, pub name: String, pub description: String, pub body: String }`。
  - `parse_skill(id: &str, content: &str) -> Skill`：trim 后以 `---` 开头时解析首尾 `---` 之间的 `key: value`（`name`、`description`），正文为剩余内容；缺省 `name = id`、`description = 正文第一条非空行`；无 front matter 时 `body = content.trim()`。
  - `load_skills_from(dir: &Path) -> Vec<Skill>`：遍历子目录读取 `SKILL.md`，缺失目录/无文件返回空，按 `id` 排序；`skills_dir() -> Option<PathBuf>`（配置目录 `skills`）；`load_skills() -> Vec<Skill>`。
  - `find_skill<'a>(&'a [Skill], name: &str) -> Option<&'a Skill>`：先精确 `id`，再忽略大小写匹配 `id` 或 `name`。
  - `skills_index_prompt(&[Skill]) -> String`：空 → 空串；否则 `"

可用技能（需要时调用 use_skill 工具读取正文）：
- {id}：{description}
..."`。
  - `pub const USE_SKILL_TOOL_NAME: &str = "use_skill"`；`skill_tool_definitions() -> Vec<Value>`（单个 OpenAI 函数工具，`parameters.type == "object"`、`required == ["name"]`）；`execute_skill_tool(&[Skill], name: &str, arguments: &Value) -> Value`（缺参「use_skill 缺少技能名」、未知「未知技能：{name}」、成功 `{"ok":true,"skill",...,"body"}`）。
- **记忆模块**（`src/llm/memory.rs`，`src/llm/mod.rs` 导出）：
  - `MEMORY_PROMPT_PREFIX`、`normalize_memory_notes(&str) -> Vec<String>`（按行拆、trim、丢空行）、`memory_prompt(&str) -> String`（无条目 → 空串；否则 `"

" + 前缀 + 每行 "- {entry}"`）。
  - `memory_path_for(platform, env) -> Option<PathBuf>`（配置目录 `memory.json`）、`load_memory_from`/`load_memory`（JSON `{"notes":"..."}`，缺失/非法 → 空串）、`save_memory_to`/`save_memory`（pretty JSON、自动建目录）。
- **控制器**（`src/llm/controller.rs`）：新增字段 `skills: Vec<Skill>`、`memory: String`；`set_skills`、`set_memory`（设置时同步替换 `history[0]` 的 System 内容，保留其它历史）；`system_prompt(&self) -> String`；工具列表 `effective_tools()` = `llm_tools()` + 有技能时 `skill_tool_definitions()`；`run_tool_call` 对 `use_skill` 走 `execute_skill_tool`（绕过 `ToolExecutor`）并记录 `ExecutedStep`；`set_history`/`clear_history` 使用 `system_prompt()`。默认无技能/无记忆时系统提示与工具列表与 v0.0.11 完全一致（既有测试不变）。
- **App 集成**（`src/app.rs`、`src/ui/settings.rs`）：`App::new` 加载 `load_skills()` 与 `load_memory()` 并写入控制器；AI 设置页新增 `ai-memory-input`（`TextInput`，单行），预填 `load_memory()`；`save_ai_settings` 保存 LLM 配置成功后保存记忆文本（trim）并 `set_memory`，失败记 `Err("保存记忆失败：…")`。
- **文档**：`docs/skills.md` 说明技能目录、`SKILL.md` 格式（含 front matter 示例）、`use_skill` 工具与 `memory.json`。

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

- **调整栏**（v0.0.3，v0.0.5 扩展为页签）：仅横跨预览画布下方（状态栏上方），高 48px，仅当已打开图片时显示；左侧两个页签 `曝光`、`白平衡`（id `adjust-tab-exposure`、`adjust-tab-white-balance`，选中项高亮），右侧显示当前页签的控件。`曝光` 页签：`曝光` 标签、滑块（步进 0.05，范围 -5.0..=+5.0）、等宽数值文本与 `重置` 按钮；`白平衡` 页签：色温/色调滑块与数值、`自动`、`重置`，详见 §4.4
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

### 4.4 白平衡交互（v0.0.5）

- **调整栏页签**：调整栏（id `adjust-bar`，高 48px、背景 `panel`、上边框 `border`）左侧为两个页签按钮 `曝光`（id `adjust-tab-exposure`）与 `白平衡`（id `adjust-tab-white-balance`），按钮样式同工具条按钮（高 28px、圆角、`surface` 背景、`border` 边框），选中项用 `accent` 背景（文字反色）高亮。App 状态 `adjust_tab: AdjustTab`（`Exposure` / `WhiteBalance`，默认 `Exposure`）；点击页签切换并 `cx.notify()`；打开新图片时回到 `Exposure` 页签。`曝光` 页签内容与 §4.2 完全一致（曝光滑块/数值/重置的 id 不变）
- **白平衡页签控件**（从左到右，紧凑几何以保证最小窗口 1024px 下不溢出）：`色温` 标签（text_sm, text_muted）+ 滑块（id/group `wb-temperature-slider`，轨道宽 100px，样式同曝光滑块）+ 数值（固定 56px 宽、tabular、`format_temperature`）+ `色调` 标签 + 滑块（id/group `wb-tint-slider`，轨道宽 72px）+ 数值（固定 48px 宽、tabular、`format_tint`）+ `自动` 按钮（id `wb-auto`）+ `重置` 按钮（id `wb-reset`）。页签按钮、白平衡的「自动」「重置」按钮水平内边距用 8px（`px_2`），白平衡页签内容间距 4px（`gap_1`），页签组间距 4px，页签与内容间距 12px（`gap_3`）
- **宽度预算**：最小窗口宽 1024px = 对话面板 380px + 预览列 644px；调整栏左右内边距各 16px → 可用 612px。白平衡页签估算：页签组 `曝光`≈46 + `白平衡`≈60 + 间距 4 = 110；内容 `色温`≈28 + 滑块 100 + 数值 56 + `色调`≈28 + 滑块 72 + 数值 48 + `自动`≈46 + `重置`≈46 + 间距 7×4 = 452；合计 110 + 12 + 452 = 574px ≤ 612px（留有余量）。曝光页签合计 ≈ 32 + 110 + 12 + 442 = 596px ≤ 644px。控件均 `flex_shrink_0`，不允许溢出到对话面板
- **映射纯函数**（`src/ui/white_balance_bar.rs`，测试可见）：
  - 常量：`pub const TEMPERATURE_MIN_K: f32 = 2000.0; pub const TEMPERATURE_MAX_K: f32 = 50000.0; pub const TEMPERATURE_NEUTRAL_K: f32 = 6500.0; pub const TEMPERATURE_STEP_K: f32 = 50.0; pub const TINT_MIN: f32 = -1.0; pub const TINT_MAX: f32 = 1.0; pub const TINT_STEP: f32 = 0.01;`
  - `pub fn fraction_from_temperature(kelvin: f32) -> f32`：输入钳制到 `[2000, 50000]`；分段线性以 6500 为正中：`k <= 6500` 时 `0.5 * (k - 2000) / (6500 - 2000)`，否则 `0.5 + 0.5 * (k - 6500) / (50000 - 6500)`。结果 2000→0.0、4250→0.25、6500→0.5、28250→0.75、50000→1.0
  - `pub fn temperature_from_fraction(fraction: f32) -> f32`：`fraction` 钳制 `0.0..=1.0`；`f <= 0.5` 时 `2000 + (f / 0.5) * 4500`，否则 `6500 + ((f - 0.5) / 0.5) * 43500`；量化到 50 的倍数 `((t / 50.0).round() * 50.0)` 并钳制到 `[2000, 50000]`
  - `pub fn format_temperature(kelvin: f32) -> String`：`format!("{} K", kelvin.round() as i64)`（如 `6500 K`）
  - `pub fn fraction_from_tint(tint: f32) -> f32`：`((tint - TINT_MIN) / (TINT_MAX - TINT_MIN)).clamp(0.0, 1.0)`（-1→0.0、0→0.5、1→1.0）
  - `pub fn tint_from_fraction(fraction: f32) -> f32`：`fraction` 钳制，`t = -1.0 + f * 2.0`，量化到 0.01 步进 `((t / 0.01).round() * 0.01).clamp(-1.0, 1.0)`
  - `pub fn format_tint(tint: f32) -> String`：`|tint| < 0.005` → `"0.00"`，否则 `format!("{:+.2}", tint)`（如 `+0.25`、`-0.30`）
- **滑块交互**：在轨道上按下鼠标跳到对应值（`temperature_from_fraction` / `tint_from_fraction`），按住拖动实时更新预览与数值，松开结束；双击色温滑块恢复 6500K、双击色调滑块恢复 0.00（非拖动时）
- **数据流**：色温/色调变化 → `session.set_white_balance(新温度, 新色调)` → `render()` → 替换共享文档 → `document_revision += 1` → `cx.notify()`（白平衡不改变尺寸，不重置视图；`set_*` 失败时状态栏显示错误且不改文档）
- **自动按钮**：`session.auto_white_balance()` → 成功：`render()` → 替换共享文档 → `document_revision += 1` → 状态栏提示「已自动校正白平衡」→ `cx.notify()`；失败：状态栏提示「无法自动校正白平衡：图像过暗」且不改参数/文档
- **重置按钮**：`set_white_balance(6500.0, 0.0)`（若当前已是 6500/0 则无需重渲染）→ 刷新数值与画布
- **页签状态与参数**：切换页签不修改任何参数；打开新图片时 `EditSession` 重建（白平衡恢复 6500/0）、`adjust_tab = Exposure`

---

### 4.5 对话面板与 AI 设置交互（v0.0.7）

- **对话面板**：位于预览列右侧，宽 380px，背景 `panel`，左边框 `border`。顶部标题「AI 助手」（text_lg）；中部消息列表（`flex_1`，`overflow_hidden` 或可滚动）；底部输入区：输入框（`chat-input`）+「发送」按钮（`chat-send`）。消息块：角色标签（text_xs：`你` 前缀 `accent`、`AI` 前缀 `text_muted`、`系统` 前缀 `danger`）+ 正文（text_sm，`text`）；AI 消息若有步骤，则在其下方逐行列出 `ExecutedStep::summary()`（text_xs，`text_muted`，失败行 `danger`）。`is_busy` 时消息列表末尾显示「思考中…」，发送按钮显示「发送中…」且不可点击。空对话引导语「描述你想怎么修图，例如“把照片调亮一点”」。
- **输入与发送**：输入框获得焦点时键入文字（含输入法组合），`Enter` 或点击「发送」触发发送；发送后输入框清空并保持焦点；`is_busy` 时不响应发送。未打开图片时允许发送（由模型根据 `get_image_state` 的 `open:false` 自行处理）。
- **后台执行与回填**：见 §3.6。成功后 AI 消息正文取 `send` 返回文本，步骤取 `ChatController::steps` 的克隆；失败时追加 `系统` 消息（错误文本），不追加 AI 消息。
- **预览刷新规则**：对话结束（成功或失败）后，App 取共享会话最新 `render()` 结果与 `params`：
  - 若共享文档为 `None` 而会话已有图片（AI 调用了 `open_image`）：放入渲染结果、重置视图、退出裁剪模式、`document_revision += 1`；
  - 若渲染结果尺寸与原共享文档不同：替换文档、`preview.reset_view()`、退出裁剪模式、`document_revision += 1`；
  - 尺寸相同但参数或像素已变（与上次记录比较 `params` 或直接比较修订）：替换文档、`document_revision += 1`（不重置视图）；
  - 无变化则不替换。
  所有手动控件（调整栏数值、工具条角度、白平衡页签）在 `render()` 中从共享会话参数读取，保证与 AI 修改同步。
- **AI 设置页**：左侧分类按钮「外观」「AI」（选中项 `accent` 边框/背景高亮，样式同主题选项卡片）；右侧 AI 页从上到下为 `Base URL` 标签 + 输入框、`模型` 标签 + 输入框、`API Key` 标签 + 输入框（密文显示）、环境变量提示（若适用，text_xs `text_muted`）、「保存」按钮（样式同「重置」按钮，id `ai-settings-save`）与保存状态文本（成功「已保存」，失败 `danger` 色显示校验错误）。

### 4.6 模型选择与模型列表交互（v0.0.9）

- **对话面板标题行**：左侧「AI 助手」，右侧模型按钮（id `chat-model-button`，text_xs，`panel` 背景 + `border` 边框，文本「{active.summary()} ▾」，如「默认 · gpt-4o-mini ▾」）。点击按钮切换 `App.model_menu_open`；菜单展开时在标题行下方纵向列出全部档案（每项 id `chat-model-option-<档案id>`，文本为 `profile.summary()`，`cursor_pointer`，hover/选中用 `surface`/`accent` 区分）；点击某项调用 `select_model_profile(id)`，菜单收起。档案列表为空时不显示菜单。
- **设置「AI」页**：在「Base URL」上方新增「档案名称」标签 + 输入框（id `ai-profile-name-input`）；其下为档案列表（每项 id `ai-profile-option-<档案id>`，文本 `profile.summary()`，当前选中项高亮，点击即切换档案并重载输入框）与「新建档案」（id `ai-profile-new`）、「删除档案」（id `ai-profile-delete`）两个按钮。仅剩一个档案时点击删除不删除，把 `ai_save_status` 置为 `Err("至少保留一个模型档案")`。
- **获取模型列表**：在「模型」输入框下方放「获取模型列表」按钮（id `ai-models-fetch`）；点击时用三个输入框当前值构建 `AiSettingsDraft` 并 `validate()`，再经 `resolve_llm_config` 应用环境变量后后台调用 `list_models`。加载中按钮显示「加载中…」且不可点击；失败时在下方以 `danger` 色显示错误文本；成功后纵向列出模型 id（每项 id `ai-model-option-<序号>`，text_xs，可点击），点击某项把该 id 填入模型输入框（`set_value`）。切换档案或重新点击「获取模型列表」时清空/刷新列表与错误。
- **保存**：「保存」（id `ai-settings-save`）校验 `AiSettingsDraft`（三字段）与 `validate_profile_name`（档案名称），把结果写回当前选中档案（`name`/`base_url`/`model`/`api_key`），`save_model_settings` 持久化并同步 `llm`，再用 `effective_model_config` 更新控制器配置、把三个输入框回填为保存后的值（trim 后）并显示「已保存」。
- **持久化范围**：切换、新建、删除档案同样会保存 `models`（并同步 `llm`）与更新对话控制器配置；设置弹窗高度调整为 520px，右侧内容超出时纵向滚动。

### 4.7 流式显示与停止按钮交互（v0.0.10）

- **流式文本**：`is_busy` 且 `streaming` 非空时，在消息列表末尾显示 AI 块：角色标签「AI」（text_xs，`text_muted`）+ 流式正文（text_sm，`palette.text`），替代「思考中…」占位；`streaming` 为空时仍显示「思考中…」。
- **底部按钮**：`is_busy` 时底部显示「停止」按钮（id `chat-cancel`，`bg(palette.surface)`、`border_color(palette.danger)`、`text_color(palette.danger)`、`cursor_pointer`，点击调用 `App::cancel_chat`），不再渲染「发送中…」；非 busy 时恢复「发送」按钮（id `chat-send`）。
- **结束状态**：成功后清除流式文本并追加 AI 消息（正文为最终文本、步骤为 `ChatController::steps`）；失败或取消后清除流式文本并追加「系统」消息（错误文本或「已取消生成」）；输入框重新启用并获得焦点。


### 4.8 会话菜单交互（v0.0.11，v0.1.2 起移除）

> v0.1.2 起对话面板不再渲染会话按钮与菜单，见 §4.15。

- **标题栏**：对话面板顶部左侧为会话标题按钮（id `chat-session-button`），文本「{当前会话标题} ▾」（text_sm，`palette.text_muted`，`hover` 时 `palette.hover_bg`），点击 `App::toggle_session_menu`；右侧保留模型按钮（v0.0.9）。
- **展开菜单**：会话标题下方依次显示：会话列表（每项 id `chat-session-option-<id>`，当前项 `palette.active_bg`，显示标题，点击 `select_session`）、操作行：「新建会话」（id `chat-session-new`）、「重命名」（id `chat-session-rename`）、「删除会话」（id `chat-session-delete`）；点击「重命名」进入编辑态：`chat-session-rename-input`（预填当前标题，Enter 提交）+「确定」（id `chat-session-rename-confirm`）。
- **禁用规则**：`is_busy` 时上述会话操作均不生效（点击忽略），菜单项不改变当前会话。


### 4.9 长期记忆输入（v0.0.12）

- AI 设置页在原有 Base URL / 模型 / API Key / 获取模型列表之后新增「长期记忆」标签与单行输入框（id `ai-memory-input`，placeholder「每行一条偏好，例如：喜欢明亮通透的风格」）；输入框内容在保存 AI 设置时 trim 后保存到 `memory.json` 并立即注入控制器系统提示。

### 3.12 撤销与重做（v0.0.13）

- **历史模块**（`src/engine/history.rs`，纯逻辑、无 GPUI 依赖）：
  - `pub const DEFAULT_HISTORY_LIMIT: usize = 50`
  - `pub struct EditHistory { undo_stack: Vec<EditParams>, redo_stack: Vec<EditParams>, limit: usize }`
  - `EditHistory::new(limit: usize) -> Self`（limit 为 0 时按 1 处理）、`with_default_limit()`（= new(DEFAULT_HISTORY_LIMIT)）
  - `record(&mut self, before: EditParams, after: EditParams) -> bool`：`before == after` 返回 false 不记录；否则把 `before` 压入撤销栈并清空重做栈，加有序后若 `undo_stack.len() > limit` 丢弃最旧（`remove(0)` 或 `drain`），返回 true
  - `undo(&mut self, current: EditParams) -> Option<EditParams>`：弹出撤销栈顶 `prev`，把 `current` 压入重做栈，返回 `Some(prev)`；空栈返回 `None`
  - `redo(&mut self, current: EditParams) -> Option<EditParams>`：对称
  - `can_undo(&self) -> bool`、`can_redo(&self) -> bool`、`undo_len(&self) -> usize`、`redo_len(&self) -> usize`、`clear(&mut self)`
- **会话集成**（`src/engine/session.rs`）：
  - `EditSession` 新增 `history: EditHistory`、`interaction_before: Option<EditParams>`（交互前快照；`Option` 本身表示是否处于交互中）
  - `pub fn begin_interaction(&mut self)`：若尚未在交互中，记录 `interaction_before = Some(self.params)`
  - `pub fn end_interaction(&mut self)`：若在交互中，取出 `interaction_before`，与当前 `params` 不同则 `history.record(before, self.params)`
  - 现有所有写入参数的 setter（`set_exposure`、`set_rotation`、`set_crop`、`set_white_balance`，以及经由 `set_white_balance` 的 `auto_white_balance`）在参数确实改变时：若不在交互中（`interaction_before.is_none()`）调用 `history.record(before, after)`（`before` 为写入前 `params` 克隆）；在交互中只更新参数不记录，由 `end_interaction` 统一记录
  - `pub fn undo(&mut self) -> bool`：`history.undo(self.params)` 为 `Some(prev)` 时设置 `self.params = prev` 返回 true，否则 false；`redo` 同理
  - `pub fn can_undo(&self) -> bool`、`pub fn can_redo(&self) -> bool`、`pub fn history(&self) -> &EditHistory`
  - `set_rotation` 在角度变化时才清空 crop；角度未变不记录（既有行为保持）
  - 新建 `EditSession`（打开新图片）历史为空；不跨图片保留
- **界面集成**（`src/app.rs`）：
  - 拖拽回调：`on_exposure_slider_mouse_down`、`on_angle_slider_mouse_down`、`on_temperature_slider_mouse_down`、`on_tint_slider_mouse_down` 在已有锁内调用 `session.begin_interaction()`；对应 `*_mouse_up` 回调在已有锁内调用 `session.end_interaction()`（结束交互后参数已确定，无需重新渲染）
  - `pub(crate) fn undo(&mut self, cx: &mut Context<Self>)` / `pub(crate) fn redo(...)`：`self.chat.is_busy` 时直接返回；锁会话调用 `session.undo()`/`session.redo()`；false 时返回且不改状态；true 时 `session.render()`，写共享 `image`、`document_revision++`；若新渲染尺寸与旧文档尺寸不同则 `self.preview.reset_view()` 并 `self.exit_crop_mode()`；`status_message` 设为 `Some("已撤销")` / `Some("已重做")`；`cx.notify()`
  - 渲染失败（理论上不会）时 `status_message = Some(format!("撤销失败：{error}"))` 即可，不修改图像
  - 快捷键：`src/main.rs` 的 `cx.bind_keys` 增加 `KeyBinding::new("ctrl-z", Undo, None)`、`KeyBinding::new("cmd-z", Undo, None)`、`KeyBinding::new("ctrl-shift-z", Redo, None)`、`KeyBinding::new("cmd-shift-z", Redo, None)`、`KeyBinding::new("ctrl-y", Redo, None)`、`KeyBinding::new("cmd-y", Redo, None)`；`src/app.rs` 新增动作 `Undo`、`Redo`（`gpui::actions!` 同现有 `OpenImage` 的写法）并实现 `on_undo`/`on_redo` 处理器；`on_key_down` 中若 `self.chat_input` 获得焦点（文本框编辑中）不处理（既有 escape 逻辑保持不变，不拦截文本输入内的 Ctrl+Z）
  - 若焦点在任一文本输入框（对话输入框、会话重命名、AI 设置输入框、记忆输入框）内，快捷键交给输入框自身处理：在 `on_undo`/`on_redo` 中先判断当前焦点窗口的 focused 是否为 `self.chat_input` 或设置相关输入框，若是则不执行撤销（返回且不 `stop_propagation`）；实现方式可用 `App` 记录 `focus_handle()` 所属输入框，或由各 `TextInput` 在 `on_undo` 等动作前捕获按键（推荐：在 `TextInput` 的 `on_key_down` 中处理 `ctrl-z`/`ctrl-y` 撤销重做自身文本并 `cx.stop_propagation()`，使全局 Undo/Redo 动作不触发；`TextInput` 已有按键处理逻辑，仅需补充 undo/redo 文本栈——若实现成本高，至少保证焦点在输入框时全局动作不执行：可在 App 的 action 处理里检查 `cx.focused()` 是否等于任一输入框的 focus handle）
- **工具栏**（`src/ui/toolbar.rs`）：
  - `render` 签名增加 `can_undo: bool, can_redo: bool`（或从 `App` 读取 `session.can_undo()`/`can_redo()`；由 `src/app.rs` 传入）
  - 工具栏左侧新增 `undo-button`（文本「撤销」，点击调用 `App::undo`）与 `redo-button`（文本「重做」，点击调用 `App::redo`），在可撤销/可重做时正常显示，否则 `.opacity(0.4)` 且不绑定 `on_click`
  - 工具栏与裁剪按钮间距保持不变，最小窗口 1024px 下不溢出（新增两个按钮约 90px；当前工具栏在最小窗口有 644px 可用，请核对布局）

### 3.13 滤镜预设（v0.0.14）

- **引擎模块**（`src/engine/filter.rs`，纯函数、无 GPUI 依赖）：
  - `pub enum FilterPreset { None, BlackWhite, Sepia, Warm, Cool, Vivid }`，derive `Debug, Clone, Copy, PartialEq, Eq, Default`（`#[default] None`）
  - `pub const ALL: [FilterPreset; 6]`（顺序：原图 → 黑白 → 怀旧 → 暖调 → 冷调 → 鲜艳）
  - `pub fn id(&self) -> &'static str`：`"none" | "black_white" | "sepia" | "warm" | "cool" | "vivid"`
  - `pub fn display_name(&self) -> &'static str`：「原图」「黑白」「怀旧」「暖调」「冷调」「鲜艳」
  - `pub fn from_id(id: &str) -> Option<FilterPreset>`（接受小写 id；测试只用小写）
  - `pub fn apply_filter(image: &RgbaImage, preset: FilterPreset) -> RgbaImage`：按 §2.15 公式逐像素计算，`None` 返回逐字节相同的副本；尺寸与 alpha 不变
- **参数与会话**：`EditParams` 增加 `filter: FilterPreset`（默认 `None`）；`EditSession::set_filter(&mut self, preset: FilterPreset) -> Result<()>`（值相同直接 Ok 不记历史；通过既有 `record_change` 记录历史，因此可撤销/重做）；`render()` 在 WhiteBalance 之后调用 `apply_filter`；`params_json` 增加 `"filter": params.filter.id()`。
- **MCP 工具**：`src/mcp/tools.rs` 增加 `TOOL_APPLY_FILTER = "apply_filter"` 与 `ApplyFilterParams { preset: String }`（schemars schema），`TOOL_NAMES` 扩为 8 个；`tool_definitions()` 增加定义（描述说明可用预设 id）；`execute_tool` 分发 `execute_apply_filter`：`parse_params` 失败沿用「参数解析失败：…」格式，`FilterPreset::from_id` 失败返回 `{"ok": false, "error": "应用滤镜失败：未知滤镜 {preset}"}`，未打开图片返回既有 NO_IMAGE 错误，成功返回 `{"ok": true, "before": …, "after": …}`。
- **系统提示**：`SYSTEM_PROMPT` 工具说明补充 `apply_filter` 用途。
- **界面**（`src/ui/filter_bar.rs` + `src/ui/adjust_bar.rs`）：`AdjustTab` 增加 `Filter` 变体；新增 `adjust-tab-filter` 页签按钮（文案「滤镜」）；新增 `filter_bar::render(preset: FilterPreset, palette: &'static Theme, cx: &mut Context<App>) -> impl IntoElement`，横向 6 个按钮 id `filter-<id>`，样式与宽度预算见 §4.10；`App` 新增 `pub(crate) fn set_filter(&mut self, preset: FilterPreset, cx: &mut Context<Self>)`：锁会话调 `session.set_filter(preset)`，成功后 `session.render()` 替换共享文档、`document_revision++`、`cx.notify()`，失败写 `status_message`。
- **测试更新（由 lead 完成）**：既有测试对工具数量 7 的断言已改为与 `TOOL_NAMES.len()`/`EXPECTED_TOOLS.len()` 比较，并在 `EXPECTED_TOOLS` 加入 `apply_filter`；CC 不得修改既有测试文件。

### 4.10 滤镜页签交互（v0.0.14）

- 页签顺序：曝光、白平衡、滤镜；页签按钮 id：`adjust-tab-exposure`、`adjust-tab-white-balance`、`adjust-tab-filter`。
- 滤镜内容：`div` 横向 `gap_1`，6 个预设按钮，id 分别为 `filter-none`、`filter-black_white`、`filter-sepia`、`filter-warm`、`filter-cool`、`filter-vivid`；文字用 `display_name()`。
- 按钮样式：高度 28px、`px_2`、`rounded_md`、`border_1`、`text_sm`；未选中：边框 `palette.border`、背景 `palette.surface`、文字 `palette.text_muted`；选中：边框与文字 `palette.accent`、背景 `palette.panel`；未选中 hover：边框 `palette.accent`、文字 `palette.text`。
- 宽度预算：最小窗口 1024px 时预览列约 644px，扣内边距 32px 为 612px；页签组 3 项约 120px + 间距 12px；6 个按钮每个约 46px（2 字文本 + `px_2` + 边框）合计约 296px；总计约 430px ≤ 612px。
- 点击行为：点击预设按钮调用 `App::set_filter(preset, cx)`，立即渲染并刷新预览；重复点击当前预设不产生新历史记录。

### 3.14 色阶（v0.0.15）

- **引擎模块**（`src/engine/levels.rs`，纯函数、无 GPUI 依赖）：
  - 常量：`MIN_BLACK_POINT: f32 = 0.0`、`MAX_BLACK_POINT: f32 = 254.0`、`MIN_WHITE_POINT: f32 = 1.0`、`MAX_WHITE_POINT: f32 = 255.0`、`MIN_GAMMA: f32 = 0.1`、`MAX_GAMMA: f32 = 10.0`
  - `pub struct Levels { pub black_point: f32, pub white_point: f32, pub gamma: f32 }`（derive `Debug, Clone, Copy, PartialEq`），`Default` 为 `(0.0, 255.0, 1.0)`
  - `Levels::new(black_point, white_point, gamma) -> Result<Self>`（调用 `validate_levels`）；`Levels::is_identity(&self) -> bool`（等于默认值）；`Levels::auto_from(image: &ImageDocument) -> Result<Self>`（取原图全部像素 RGB 通道最小/最大值作为黑场/白场，gamma=1.0；`max - min < 1.0` 返回 `Err`「无法自动计算色阶：图像对比度过低」）
  - `pub fn validate_levels(black_point: f32, white_point: f32, gamma: f32) -> Result<()>`：非有限数 → 「色阶参数必须是有限数值」；黑场越界 → 「黑场 {v} 超出允许范围 [0, 254]」；白场越界 → 「白场 {v} 超出允许范围 [1, 255]」；伽马越界 → 「伽马 {v} 超出允许范围 [0.1, 10]」；`white_point - black_point < 1.0` → 「白场必须大于黑场」
  - `pub fn apply_levels(image: &RgbaImage, levels: &Levels) -> RgbaImage`：按 §2.16 公式逐像素计算；默认值时逐字节相同；尺寸与 alpha 不变
- **参数与会话**：`EditParams` 增加 `levels: Levels`（默认）；`EditSession::set_levels(&mut self, levels: Levels) -> Result<()>`（先 `validate_levels`；值相同直接 `Ok(())` 不记历史；否则经既有 `record_change` 记录历史后写入）；`EditSession::auto_levels(&mut self) -> Result<()>`（`Levels::auto_from(&self.original)?` 后 `set_levels`）；`render()` 顺序为 旋转 → 裁剪 → 曝光 → 白平衡 → **色阶** → **滤镜**；`params_json` 增加 `"levels": {"black_point": ..., "white_point": ..., "gamma": ...}`。
- **MCP 工具**：`src/mcp/tools.rs` 增加 `TOOL_ADJUST_LEVELS = "adjust_levels"` 与 `AdjustLevelsParams { black_point: f32, white_point: f32, gamma: f32 }`，`TOOL_NAMES` 扩为 9 个；`execute_tool` 分发 `execute_adjust_levels`：`parse_params` 失败沿用「参数解析失败：…」，校验/设置失败返回 `{"ok": false, "error": "色阶调整失败：{error}"}`，未打开图片返回既有 NO_IMAGE 错误，成功返回 `{"ok": true, "before": …, "after": …}`。
- **系统提示**：`SYSTEM_PROMPT` 工具说明补充 `adjust_levels`。
- **界面**（`src/ui/levels_bar.rs` + `src/ui/adjust_bar.rs`）：
  - `AdjustTab` 增加 `Levels` 变体；`adjust_bar.rs` 增加 `pub const LEVELS_BAR_HEIGHT: f32 = 84.0`；页签高度按 `if tab == AdjustTab::Levels { LEVELS_BAR_HEIGHT } else { ADJUST_BAR_HEIGHT }` 选择，页签按钮 id `adjust-tab-levels`（文案「色阶」，排在滤镜之后）。
  - `levels_bar.rs` 常量：`LEVEL_TRACK_WIDTH: f32 = 64.0`、`LEVEL_VALUE_WIDTH: f32 = 44.0`；纯映射函数 `fraction_from_black`/`black_from_fraction`（0..=254 量化到整数）、`fraction_from_white`/`white_from_fraction`（1..=255）、`fraction_from_gamma`/`gamma_from_fraction`（0.1..=10，量化到 0.05）。
  - `levels_bar::render(levels: Levels, palette, black_bounds, white_bounds, gamma_bounds, cx) -> impl IntoElement`：两行布局（`flex_col` `gap_1`），第一行黑场与白场滑块，第二行伽马滑块 +「自动」（`levels-auto`）+「重置」（`levels-reset`）；滑块元素 id `levels-black-slider`、`levels-white-slider`、`levels-gamma-slider`，数值文本 id 对应 `levels-black-value` 等（可选）。
  - `App` 新增字段：`levels_black_slider_bounds`、`levels_black_dragging`、`levels_white_slider_bounds`、`levels_white_dragging`、`levels_gamma_slider_bounds`、`levels_gamma_dragging`；回调 `on_levels_black_slider_mouse_down`/`on_levels_black_mouse_up`、`on_levels_white_slider_mouse_down`/`on_levels_white_mouse_up`、`on_levels_gamma_slider_mouse_down`/`on_levels_gamma_mouse_up`（与曝光滑块同模式：按下 `begin_interaction`、拖动实时写参数并渲染、松开 `end_interaction`）；`reset_levels`（重置为默认并渲染）；`auto_levels`（调用 `session.auto_levels()`，失败写 `status_message`，成功渲染）；渲染失败写 `status_message`。
- **测试更新（由 lead 完成）**：`EXPECTED_TOOLS` 加入 `adjust_levels`（9 个），`tests/mcp_stdio_test.rs` 的期望工具名循环加入 `adjust_levels`；CC 不得修改既有测试文件。

### 4.11 色阶页签交互（v0.0.15）

- 页签顺序：曝光、白平衡、滤镜、色阶；色阶页签 id `adjust-tab-levels`。
- 色阶页签内容为两行（总高 `LEVELS_BAR_HEIGHT = 84.0`）：
  - 第一行：`黑场` 标签 + 滑块（轨道 `LEVEL_TRACK_WIDTH = 64.0`）+ 数值（宽 `LEVEL_VALUE_WIDTH = 44.0`，显示整数）+ `白场` 标签 + 滑块 + 数值；组间距 `gap_3`(12px)。
  - 第二行：`伽马` 标签 + 滑块 + 数值（两位小数）+「自动」按钮 +「重置」按钮。
- 按钮样式同现有「重置」按钮（高 28px、`px_2`、`rounded_md`、`border_1`）。
- 宽度预算（最小窗口 1024px，预览列 644px）：页签组 4 项约 46+60+46+46+3×4 = 210px；左内边距 32px；页签与内容间距 12px；内容第一行约 `28+64+44+12+28+64+44 = 284px`（或按实现实际 gap 计）≤ 390px 可用；实现后请用测试 `levels_tab_fits_minimum_window` 断言总宽 ≤ 644px。
- 拖动行为：与曝光滑块一致（按下记录交互起点、拖动量化后写入 `EditLevels`、松开结束交互合并为一条历史）。

### 3.15 细节（降噪与锐化）（v0.0.16）

- **引擎模块**（`src/engine/detail.rs`，纯函数、无 GPUI 依赖）：
  - 常量：`pub const MAX_SHARPEN_AMOUNT: f32 = 3.0`、`pub const MAX_DENOISE_STRENGTH: f32 = 1.0`
  - `pub struct Detail { pub sharpen_amount: f32, pub denoise_strength: f32 }`（derive `Debug, Clone, Copy, PartialEq`），`Default` 为 `(0.0, 0.0)`
  - `Detail::new(sharpen_amount, denoise_strength) -> Result<Self, String>`（调用 `validate_detail`）；`Detail::is_identity(&self) -> bool`（等于默认值）
  - `pub fn validate_detail(sharpen_amount: f32, denoise_strength: f32) -> Result<(), String>`：非有限 → 「细节参数必须是有限数值」；`sharpen_amount` 不在 [0, 3] → 「锐化强度 {v} 超出允许范围 [0, 3]」；`denoise_strength` 不在 [0, 1] → 「降噪强度 {v} 超出允许范围 [0, 1]」
  - `pub fn apply_detail(image: &RgbaImage, detail: &Detail) -> RgbaImage`：按 §2.17 公式；默认值逐字节不变；尺寸与 alpha 不变。3×3 邻域均值用坐标钳制（边缘复制）实现：`for dy in -1..=1 { for dx in -1..=1 { x.clamp(0,w-1), y.clamp(0,h-1) } }`，均值 = 9 个采样之和 / 9（用 f32 计算）；降噪阶段用输入图均值，锐化阶段对降噪后的图像重新计算均值。
- **参数与会话**：`EditParams` 增加 `detail: Detail`（默认）；`EditSession::set_detail(&mut self, detail: Detail) -> Result<(), String>`（先 `validate_detail`；值相同直接 `Ok(())` 不记历史；否则经既有 `record_change` 记录历史后写入）；`render()` 顺序为 旋转 → 裁剪 → 曝光 → 白平衡 → 色阶 → 滤镜 → **降噪 → 锐化**（滤镜之后调用 `apply_detail`）；`params_json` 增加 `"detail": {"sharpen_amount": f32, "denoise_strength": f32}`。
- **MCP 工具**：`src/mcp/tools.rs` 增加 `TOOL_ADJUST_DETAIL = "adjust_detail"` 与 `AdjustDetailParams { sharpen_amount: f32, denoise_strength: f32 }`（两个字段必填），`TOOL_NAMES` 扩为 10 个；`execute_tool` 分发 `execute_adjust_detail`：未打开图片沿用既有 NO_IMAGE 错误，`parse_params` 失败沿用「参数解析失败：…」，校验/设置失败返回 `{"ok": false, "error": "细节调整失败：{error}"}`，成功返回 `{"ok": true, "before": …, "after": …}`。
- **系统提示**：`SYSTEM_PROMPT` 工具说明补充 `adjust_detail`（含范围）。
- **界面**（`src/ui/detail_bar.rs` + `src/ui/adjust_bar.rs`）：
  - `AdjustTab` 增加 `Detail` 变体；页签按钮 id `adjust-tab-detail`（文案「细节」，排在「色阶」之后）；高度沿用 `ADJUST_BAR_HEIGHT`（48）。
  - `detail_bar.rs` 常量：`pub const DETAIL_TRACK_WIDTH: f32 = 56.0`、`pub const DETAIL_VALUE_WIDTH: f32 = 44.0`；纯映射函数 `fraction_from_sharpen(amount: f32) -> f32`（`amount / MAX_SHARPEN_AMOUNT` 钳制 0..1）、`sharpen_from_fraction(fraction: f32) -> f32`（`(fraction.clamp(0,1) * MAX_SHARPEN_AMOUNT / 0.05).round() * 0.05`，钳制到 [0, 3]）、`fraction_from_denoise(strength: f32) -> f32`（钳制 0..1）、`denoise_from_fraction(fraction: f32) -> f32`（`(fraction.clamp(0,1) / 0.01).round() * 0.01`，钳制到 [0, 1]）。
  - `detail_bar::render(detail: Detail, palette: &'static Theme, sharpen_bounds: Rc<Cell<Bounds<Pixels>>>, denoise_bounds: Rc<Cell<Bounds<Pixels>>>, cx: &mut Context<App>) -> impl IntoElement + use<>`：单行：`锐化` 标签 + 滑块 `detail-sharpen-slider` + 数值（`{:.2}`）+ `降噪` 标签 + 滑块 `detail-denoise-slider` + 数值（`{:.2}`）+「重置」按钮 `detail-reset`（调用 `App::reset_detail`）。滑块与按钮样式复用既有页签样式。
  - `App` 新增字段：`detail_sharpen_slider_bounds`、`detail_sharpen_dragging`、`detail_denoise_slider_bounds`、`detail_denoise_dragging`；回调 `on_detail_sharpen_slider_mouse_down`/`on_detail_sharpen_mouse_up`、`on_detail_denoise_slider_mouse_down`/`on_detail_denoise_mouse_up`（与曝光/色阶滑块同模式：按下 `begin_interaction`、拖动实时写参数并渲染、松开 `end_interaction`）；`set_detail(detail, cx)`（写入会话并渲染，失败写 `status_message` 如 `细节设置失败：{error}`）；`reset_detail(cx)`（恢复默认并渲染）；`render` 中调整栏调用传参并在 `on_mouse_up` 注册新回调。
- **测试更新（由 lead 完成）**：`EXPECTED_TOOLS` 加入 `adjust_detail`（10 个），`tests/mcp_stdio_test.rs` 的期望工具名循环加入 `adjust_detail` 且 `names.len() >= 10`；CC 不得修改既有测试文件。

### 4.12 细节页签交互（v0.0.16）

- 页签顺序：曝光、白平衡、滤镜、色阶、细节；页签 id `adjust-tab-detail`。
- 内容单行（高 48px）：「锐化」标签 + 滑块（`DETAIL_TRACK_WIDTH = 56.0`）+ 数值（`DETAIL_VALUE_WIDTH = 44.0`，两位小数）+「降噪」标签 + 滑块 + 数值（两位小数）+「重置」按钮。
- 宽度预算（最小窗口 1024px，预览列 644px）：页签 5 项 = 46+60+46+46+46 + 4×4 = 260px；左内边距 32px；页签与内容间距 12px；内容 = 28+56+44+12+28+56+44+12+46 = 326px；合计 630px ≤ 644px（测试 `detail_tab_fits_minimum_window` 断言）。
- 拖动行为：与曝光/色阶滑块一致（按下记录交互起点、拖动写入并刷新、松开结束交互合并一条历史）。

### 3.16 曲线（v0.0.17）

- **引擎模块**（`src/engine/curve.rs`，纯函数、无 GPUI 依赖）：
  - 常量：`pub const DEFAULT_SHADOWS: f32 = 64.0`、`pub const DEFAULT_MIDTONES: f32 = 128.0`、`pub const DEFAULT_HIGHLIGHTS: f32 = 192.0`、`pub const MIN_CURVE_VALUE: f32 = 0.0`、`pub const MAX_CURVE_VALUE: f32 = 255.0`
  - `pub struct Curve { pub shadows: f32, pub midtones: f32, pub highlights: f32 }`（derive `Debug, Clone, Copy, PartialEq`），`Default` 为 `(64.0, 128.0, 192.0)`
  - `Curve::new(shadows, midtones, highlights) -> Result<Self, String>`（调用 `validate_curve`）；`Curve::is_identity(&self) -> bool`（等于默认值）
  - `pub fn validate_curve(shadows: f32, midtones: f32, highlights: f32) -> Result<(), String>`：非有限 → 「曲线参数必须是有限数值」；`shadows` 越界 → 「暗部点 {v} 超出允许范围 [0, 255]」；`midtones` 越界 → 「中间调点 {v} 超出允许范围 [0, 255]」；`highlights` 越界 → 「高光点 {v} 超出允许范围 [0, 255]」
  - `pub fn build_curve_lut(curve: &Curve) -> [u8; 256]`：锚点 `[(0,0), (64,shadows), (128,midtones), (192,highlights), (255,255)]`；对每个输入 `x ∈ 0..=255` 找到所在区间 `[x0,x1]`，`y = y0 + (y1 - y0) * (x - x0) as f32 / (x1 - x0) as f32`，`round` 后钳制到 0..=255 即 `lut[x]`；默认曲线得到恒等 LUT（`lut[x] == x`）
  - `pub fn apply_curve(image: &RgbaImage, curve: &Curve) -> RgbaImage`：对每个像素的 R/G/B 通道应用 `lut[v]`，alpha 原样，尺寸不变；`is_identity()` 时逐字节相同副本
- **参数与会话**：`EditParams` 增加 `curve: Curve`（默认）；`EditSession::set_curve(&mut self, curve: Curve) -> Result<(), String>`（先 `validate_curve`；值相同直接 `Ok(())` 不记历史；否则经既有 `record_change` 记录历史后写入）；`render()` 顺序为 旋转 → 裁剪 → 曝光 → 白平衡 → 色阶 → **曲线** → 滤镜 → 降噪 → 锐化（即色阶之后、滤镜之前调用 `apply_curve`）；`params_json` 增加 `"curve": {"shadows": f32, "midtones": f32, "highlights": f32}`。
- **MCP 工具**：`src/mcp/tools.rs` 增加 `TOOL_ADJUST_CURVE = "adjust_curve"` 与 `AdjustCurveParams { shadows: f32, midtones: f32, highlights: f32 }`（三个字段必填），`TOOL_NAMES` 扩为 11 个（追加在 `adjust_detail` 之后）；`execute_tool` 分发 `execute_adjust_curve`：未打开图片沿用既有 NO_IMAGE 错误，`parse_params` 失败沿用「参数解析失败：…」，校验/设置失败返回 `{"ok": false, "error": "曲线调整失败：{error}"}`，成功返回 `{"ok": true, "before": …, "after": …}`。
- **系统提示**：`SYSTEM_PROMPT` 工具说明补充 `adjust_curve`（含范围 0–255）。
- **界面**（`src/ui/curve_bar.rs` + `src/ui/adjust_bar.rs`）：
  - `AdjustTab` 增加 `Curve` 变体；页签按钮 id `adjust-tab-curve`（文案「曲线」，排在「色阶」之后、「细节」之前）；`adjust_bar.rs` 增加 `pub const CURVE_BAR_HEIGHT: f32 = 84.0`；高度按 `if matches!(tab, AdjustTab::Levels | AdjustTab::Curve) { 84.0 } else { ADJUST_BAR_HEIGHT }` 选择（或等价）。
  - `curve_bar.rs` 常量：`pub const CURVE_TRACK_WIDTH: f32 = 64.0`、`pub const CURVE_VALUE_WIDTH: f32 = 44.0`；纯映射函数 `fraction_from_curve_value(value: f32) -> f32`（`value / 255.0` 钳制 0..1）、`curve_value_from_fraction(fraction: f32) -> f32`（`(fraction.clamp(0,1) * 255.0).round()`）。
  - `curve_bar::render(curve: Curve, palette: &'static Theme, shadows_bounds: Rc<Cell<Bounds<Pixels>>>, midtones_bounds: Rc<Cell<Bounds<Pixels>>>, highlights_bounds: Rc<Cell<Bounds<Pixels>>>, cx: &mut Context<App>) -> impl IntoElement + use<>`：两行（`flex_col` `gap_1`）——第一行「暗部」滑块 `curve-shadows-slider` + 数值（整数 `{:.0}`）+「中间调」滑块 `curve-midtones-slider` + 数值；第二行「高光」滑块 `curve-highlights-slider` + 数值 +「重置」按钮 `curve-reset`（调用 `App::reset_curve`）。滑块与按钮样式复用既有页签样式（轨道宽 `CURVE_TRACK_WIDTH`、数值宽 `CURVE_VALUE_WIDTH`）。
  - `App` 新增字段：`curve_shadows_slider_bounds`、`curve_shadows_dragging`、`curve_midtones_slider_bounds`、`curve_midtones_dragging`、`curve_highlights_slider_bounds`、`curve_highlights_dragging`；回调 `on_curve_shadows_slider_mouse_down`/`on_curve_shadows_mouse_up`、`on_curve_midtones_slider_mouse_down`/`on_curve_midtones_mouse_up`、`on_curve_highlights_slider_mouse_down`/`on_curve_highlights_mouse_up`（与色阶滑块同模式：按下 `begin_interaction`、拖动实时写参数并渲染、松开 `end_interaction`）；`set_curve(curve, cx)`（写入会话并渲染，失败写 `status_message` 如 `曲线设置失败：{error}`）；`reset_curve(cx)`（恢复默认并渲染）；`render` 中调整栏调用传参并在 `on_mouse_up` 注册新回调。
- **测试更新（由 lead 完成）**：`EXPECTED_TOOLS` 加入 `adjust_curve`（11 个），`tests/mcp_stdio_test.rs` 的期望工具名循环加入 `adjust_curve` 且 `names.len() >= 11`；CC 不得修改既有测试文件。

### 4.13 曲线页签交互（v0.0.17）

- 页签顺序：曝光、白平衡、滤镜、色阶、曲线、细节；页签 id `adjust-tab-curve`。
- 内容两行（高 `CURVE_BAR_HEIGHT = 84.0`）：
  - 第一行：「暗部」标签 + 滑块（`CURVE_TRACK_WIDTH = 64.0`）+ 数值（`CURVE_VALUE_WIDTH = 44.0`，整数）+「中间调」标签 + 滑块 + 数值。
  - 第二行：「高光」标签 + 滑块 + 数值 +「重置」按钮。
- 宽度预算（最小窗口 1024px，预览列 644px）：页签 6 项 = 46+60+46+46+46+46 + 5×4 = 310px；左内边距 32px；页签与内容间距 12px；内容第一行 = 28+64+44+12+28+64+44 = 284px；合计 638px ≤ 644px（测试 `curve_tab_fits_minimum_window` 断言）。
- 拖动行为：与色阶滑块一致（按下记录交互起点、拖动写入并刷新、松开结束交互合并一条历史）。


### 3.17 历史条目、标签与跳转（v0.1.1）

- **纯逻辑**（`src/engine/history.rs`）：
  - `#[derive(Debug, Clone, PartialEq)] pub struct HistoryEntry { pub label: String, pub params: EditParams, pub is_current: bool }`
  - `pub fn describe_change(before: &EditParams, after: &EditParams) -> String`：按 §2.19 标签规则比较 9 个字段生成标签，按固定顺序（曝光、旋转、裁剪、色温、色调、滤镜、色阶、曲线、细节）用「、」连接，无变化返回空串。比较直接用 `EditParams` 派生 `PartialEq`（f32 精确相等）。
  - `EditHistory::entries(&self, current: EditParams) -> Vec<HistoryEntry>`：状态序列 = `undo_stack` + `current` + `redo_stack` 逆序；最早条目 `label` 为「原始」（参数等于 `EditParams::default()`）或「更早状态」；其余 `label = describe_change(前一状态, 该状态)`；仅当前状态 `is_current = true`。
  - 既有 `record`/`undo`/`redo`/`can_undo`/`can_redo`/`undo_len`/`redo_len`/`clear` 行为不变（标签不落盘、不单独存储，完全由导出视图时推导）。
- **会话**（`src/engine/session.rs`）：
  - `pub fn history_entries(&self) -> Vec<HistoryEntry>`（委托 `history.entries(self.params)`）。
  - `pub fn history_index(&self) -> usize`（= `history.undo_len()`）。
  - `pub fn jump_to(&mut self, index: usize) -> bool`：索引等于当前或 `index > undo_len + redo_len` 时返回 `false` 且不改状态；否则循环 `undo()`/`redo()` 到目标并返回 `true`；跳转不产生新历史记录。
- **界面**（新增 `src/ui/history_panel.rs`）：
  - 常量 `pub const HISTORY_PANEL_WIDTH: f32 = 380.0;`、`pub const HISTORY_PANEL_MAX_HEIGHT: f32 = 460.0;`、`pub const HISTORY_PANEL_TITLE: &str = "编辑历史";`；`pub fn entry_id(index: usize) -> String`（`"history-entry-{index}"`）。
  - `pub fn render(entries: &[HistoryEntry], palette: &'static Theme, cx: &mut Context<App>) -> impl IntoElement + use<>`：居中遮罩 + 弹窗，标题 + 关闭按钮（id `history-close`，调用 `App::close_history`），列表按条目顺序渲染按钮（id `entry_id(i)`，点击调用 `App::jump_to_history(i, cx)`），当前条目高亮（`accent` 文字与边框）；空列表显示「暂无编辑记录」；底部提示「点击条目可跳转到该状态」。
- **App 集成**（`src/app.rs`）：
  - 字段 `history_open: bool`（默认 false）。
  - `pub(crate) fn toggle_history(&mut self, cx: &mut Context<Self>)`、`pub(crate) fn close_history(&mut self, cx: &mut Context<Self>)`、`pub(crate) fn jump_to_history(&mut self, index: usize, cx: &mut Context<Self>)`：`jump_to_history` 在 `chat.is_busy` 时忽略；锁会话取 `history_entries()` 取得目标标签、`jump_to(index)` 成功则 `render()` 并 `finish_history_step(rendered, format!("已跳转到「{label}」").as_str(), cx)`。
  - `render`：从会话读取 `history_entries()` 用于渲染面板；当 `history_open` 且设置弹窗未打开时叠加渲染 `history_panel::render`；`on_key_down` 的 Esc 处理顺序：设置弹窗 → 历史面板 → 裁剪模式。
  - `on_key_down` 以外不改动既有快捷键行为；对话生成中 `jump_to_history`/`toggle_history` 里的跳转仍遵循 `is_busy` 忽略跳转（但允许打开/关闭面板）。
- **工具栏**（`src/ui/toolbar.rs`）：`render` 普通模式（`ToolbarMode::Normal`）在 `redo-button` 之后新增按钮 `history-button`（文案「历史」，样式复用 `toolbar_button`，回调 `|this, cx| this.toggle_history(cx)`）；裁剪模式不显示。

### 4.14 历史面板交互（v0.1.1）

- 打开：点击工具条「历史」按钮 → `history_open = true`。
- 面板内容：标题「编辑历史」、关闭按钮 `history-close`、按从旧到新排列的历史条目按钮 `history-entry-0`、`history-entry-1`…，当前条目高亮。
- 点击条目：调用 `jump_to_history(index)`，成功后预览与控件同步刷新，状态栏显示「已跳转到「{label}」」；点击当前条目无变化；历史面板保持打开以便继续切换。
- 关闭：点击 `history-close` 或按 Esc（设置弹窗打开时 Esc 优先关闭设置弹窗）。


### 3.18 按图片单会话与图片上下文（v0.1.2）

- **会话存储**（重写 `src/chat_sessions.rs`）：
  - `pub struct ChatSession { pub image_path: String, pub title: String, pub messages: Vec<SessionMessage> }`；`pub struct ChatSessions { pub sessions: Vec<ChatSession> }`，`Default` 为空列表（任意字段均 `#[serde(default)]` 容错）。
  - 方法：`session_for(&self, image_path: &str) -> Option<&ChatSession>`；`session_for_mut(&mut self, image_path: &str) -> Option<&mut ChatSession>`；`ensure_session(&mut self, image_path: &str) -> &mut ChatSession`（不存在时追加 `{image_path, title: "新会话", messages: vec![]}`）；`upsert(&mut self, session: ChatSession)`（同 `image_path` 替换，否则追加）；`remove(&mut self, image_path: &str) -> bool`；`normalize(&mut self)`（按 `image_path` 去重保留第一条、空标题改「新会话」）；`auto_title(text) -> String` 保留。不再提供 `active`/`active_id`/`set_active`/`new_session`/`rename`。
  - 迁移：`load_chat_sessions_from` 解析 JSON；若顶层含 `active_id` 字段或 `sessions` 数组中任一项含 `id` 而不含 `image_path`，按旧格式处理：取 `active_id` 对应会话（找不到取第一条）转为 `image_path: ""` 的会话，丢弃其余；否则按新格式解析；缺失/非法/空文件返回 `ChatSessions::default()`（空列表）。
  - 持久化与转换函数名不变：`sessions_path_for`、`load_chat_sessions_from`、`load_chat_sessions`、`save_chat_sessions_to`、`save_chat_sessions`、`session_messages_from_chat`、`chat_messages_from_session`、`llm_history_from_session`。
- **App 集成**（`src/app.rs`）：
  - 字段 `chat_session_key: String`（默认空串）；删除 `session_menu_open`、`renaming_session`、`session_name_input` 字段与 `toggle_session_menu`/`select_session`/`new_chat_session`/`delete_chat_session`/`begin_rename_session`/`confirm_rename_session` 及 `chat-session-rename-input` 实体创建。
  - 启动：`load_chat_sessions()` 后按键 `""` 装载会话消息与控制器历史。
  - `finish_open` 成功分支：先 `write_chat_to_current_session()` 并保存（旧键）→ 取打开文档的 `path` 字符串作为新键（无则 `""`）→ `load_session_into_chat(&key)`（面板消息 + `set_history`）→ 保存。
  - `send_chat`：若当前键 `session_for(key)` 不存在或消息原为空，则 `ensure_session(key).title = ChatSessions::auto_title(&text)`；写回会话并保存；其余流程（后台 `send_stream_with_image`、取消、30ms 轮询）不变。
  - `finish_chat`：写回会话（仅当 `chat.messages` 非空才创建）并保存；同步预览不变。
  - 辅助：`write_chat_to_current_session`、`load_session_into_chat(key)`、`save_chat_sessions_best_effort`。
- **模型档案**（`src/settings.rs`）：`ModelProfile` 新增 `#[serde(default = "default_supports_vision")] pub supports_vision: bool`（缺失 → `true`；`default_supports_vision() -> bool { true }`）；`ModelProfile::from_llm_config` 设 `supports_vision: true`。`App` 新增 `ai_vision_enabled: bool`：`App::new`/`reload_ai_inputs`/`select_model_profile` 取当前档案值，`save_ai_settings` 写回 `profile.supports_vision`，`new_model_profile` 继承当前值，`toggle_vision(cx)` 翻转并 `cx.notify()`。
- **视觉模块**（新 `src/llm/vision.rs`，`src/llm/mod.rs` 导出）：
  - `pub const PREVIEW_MAX_EDGE: u32 = 768;`、`pub const PREVIEW_JPEG_QUALITY: u8 = 80;`、`pub const PREVIEW_MEDIA_TYPE: &str = "image/jpeg";`
  - `pub fn preview_jpeg(document: &ImageDocument) -> Result<(Vec<u8>, u32, u32), String>`：若 `max(w,h) > 768` 按比例缩到最长边 768，另一维 `round(原尺寸 * 768 / 最长边).max(1)`；否则保持原尺寸；转 RGB8（丢弃 alpha）后以质量 80 编码 JPEG；错误映射为 `format!("生成预览图失败：{error}")`。
  - `pub fn preview_base64(document: &ImageDocument) -> Result<(String, u32, u32), String>`：返回标准 base64（STANDARD，无换行）与宽高。
  - `pub fn preview_data_url(document: &ImageDocument) -> Result<String, String>`：`data:image/jpeg;base64,{b64}`。
  - `Cargo.toml` 增加 `base64 = "0.22"`（`Cargo.lock` 已有 0.22.1）。
- **消息与预算**（`src/llm/client.rs`、`src/llm/context.rs`）：`ChatMessage::UserWithImage { content: String, image_url: String }`，`ChatMessage::user_with_image(content, image_url)`；`to_json` 生成 `{"role":"user","content":[{"type":"text","text":...},{"type":"image_url","image_url":{"url":...}}]}`；`estimate_message_chars` 对该变体按 content 字符数 + 64 + 8；`trim_history` 的 User 边界包含 `UserWithImage`。
- **控制器**（`src/llm/controller.rs`）：`send_stream_with_image(&mut self, user_text: &str, image_url: Option<&str>, on_delta, should_cancel)`；`send_stream` 委托 `None`。所有返回路径返回前调用 `dehydrate_images()`（把 `UserWithImage` 替换为 `ChatMessage::user(content)`；取消路径先回滚再脱水）。工具结果处理：若工具为 `get_image_preview`、结果 `ok == true` 且有字符串 `image_base64`，则工具结果 JSON 删除 `image_base64` 后再 `compact_tool_result` 入历史，并追加 `ChatMessage::user_with_image(format!("当前图片预览（{w}x{h}）"), format!("data:{media_type};base64,{b64}"))`。
- **MCP**（`src/mcp/tools.rs`、`executor.rs`、`server.rs`）：新增 `TOOL_GET_IMAGE_PREVIEW = "get_image_preview"`，`TOOL_NAMES` 12 项、`tool_definitions()`/`llm_tools()` 同步；`execute_tool` 分派 `get_image_preview`：无图 `{"ok":false,"error":"尚未打开图片"}`，成功 `{"ok":true,"media_type":"image/jpeg","width":W,"height":H,"image_base64":"..."}`，失败 `{"ok":false,"error":"生成预览图失败：..."}`；`response_from_result` 对工具结果含 `image_base64` 且 `ok` 时：文本为移除该字段后的 JSON 字符串，内容块为 `[Text, Image(ImageContent::new(base64, media_type))]`。
- **对话面板**（`src/ui/chat.rs`）：`render` 签名移除 `chat_sessions`/`session_menu_open`/`renaming_session`/`session_name_input`，只保留 `chat`、`chat_input`、`model_settings`、`model_menu_open`、`palette`、`cx`；删除全部 `chat-session-*` 元素；保留模型按钮/菜单。

### 4.15 视觉开关与对话面板调整（v0.1.2）

- **对话面板头部**：只显示「AI 助手」标题（text_lg）与右侧模型按钮 `chat-model-button`（v0.0.9）；不再渲染会话标题按钮、会话菜单及重命名输入框。
- **AI 设置页**：在模型选择/输入区之后、长期记忆输入之前新增一行 `ai-vision-toggle`（文字「支持图片输入（视觉）」，右侧显示「开」/「关」，样式与其他设置行一致，点击调用 `App::toggle_vision`）。该开关的值随当前档案保存，切换档案/重新载入表单时同步。
- **发送时的图片上下文**：档案开启视觉且当前有图时，后台线程克隆共享文档生成缩略图 data URL 并随用户消息发送；关闭视觉或无图时发送纯文本消息。预览生成失败不影响发送（退回纯文本）。

### 3.19 摘要式上下文压缩（v0.1.3）

- **模块**（`src/llm/context.rs`）：在 `estimate_message_chars`、`estimate_history_chars`、`compact_tool_result`、`trim_history` 基础上新增摘要压缩函数：
  - `pub const COMPACT_TARGET_CHARS: usize = 14_000;`（保留最近消息的目标预算，约为 `MAX_HISTORY_CHARS` 的 58%，给摘要留出空间）
  - `pub const SUMMARY_MAX_CHARS: usize = 4_000;`
  - `pub const SUMMARY_PREFIX: &str = "[较早对话的自动摘要]";`
  - `pub const COMPACT_SYSTEM_PROMPT: &str = "你负责把较早的对话历史压缩成简洁的中文摘要。请保留：用户的要求与偏好、已执行的修图操作及其参数、尚未完成的请求。不要编造，不要调用工具，只输出摘要正文。";`
  - `pub fn leading_system_count(history: &[ChatMessage]) -> usize`：开头连续 `System` 数量。
  - `pub fn serialize_messages_for_summary(messages: &[ChatMessage]) -> String`：逐条转为文本行（`系统：…`、`用户：…`、`用户（含图片）：…`、`助手：…`、`助手调用工具：{name}({arguments})`、`工具结果：…`），按 `\n` 拼接。
  - `pub fn compaction_request(dropped: &[ChatMessage]) -> Vec<ChatMessage>`：`[System(COMPACT_SYSTEM_PROMPT), User("请把以下对话历史压缩成摘要：\n\n" + 序列化文本)]`。
  - `pub fn clamp_summary(summary: &str) -> String`：trim，超 `SUMMARY_MAX_CHARS` 截到前 `SUMMARY_MAX_CHARS - 1` 字符并追加 `…`。
  - `pub fn summary_message(summary: &str) -> ChatMessage`：`System { content: format!("{SUMMARY_PREFIX}\n{}", clamp_summary(summary)) }`。
  - `pub fn compaction_cut_index(history: &[ChatMessage], target_chars: usize) -> Option<usize>`：`head = leading_system_count`；`len <= head + 1` 返回 `None`；从尾部累加估算字符，超过 `target_chars` 时停止得 `start`；`start <= head` 返回 `None`；从 `start` 起找第一条 `User`/`UserWithImage`，存在则返回下标，否则 `None`。保留后缀以用户消息开头，保证工具调用对完整。
  - `trim_history` 中系统消息保护从「仅首条」推广为 `leading_system_count`（开头连续系统消息全部保留）。
- **控制器**（`src/llm/controller.rs`）：
  - `pub fn compact_context(&mut self) -> Result<bool, String>`：预算内返回 `Ok(false)`；`cut = compaction_cut_index(&self.history, COMPACT_TARGET_CHARS)` 为 `None` 返回 `Ok(false)`；`head = leading_system_count(&self.history)`；`request = compaction_request(&self.history[head..cut])`；`self.model.complete(&self.config, &request, &[])`；`Err(error)` 原样返回；摘要 trim 为空返回 `Ok(false)`；否则 `self.history.splice(head..cut, [summary_message(&summary)])`、`self.trim_context()`、返回 `Ok(true)`。
  - `send_stream_with_image` 每轮请求前：若 `estimate_history_chars(&self.history) > MAX_HISTORY_CHARS` → 若 `should_cancel()` 则 `rollback_turn(user_text)` + `dehydrate_images()` + `Err(CANCELED_MESSAGE)`；调用 `compact_context()`，若返回 `Err(CANCELED_MESSAGE)` 同样回滚并返回，其它错误忽略（回退到 `trim_context()` 直接裁剪）；之后仍执行 `self.trim_context()` 兜底，并再检查一次 `should_cancel()`。摘要消息不持久化到 `sessions.json`（仅控制器内存中的当前上下文）。
- **测试**：`tests/context_compaction_test.rs`（函数行为）与 `tests/controller_compaction_test.rs`（控制器集成、假模型区分摘要请求与正式请求）。
- **既有测试适配**：`tests/session_context_test.rs::controller_trims_history_before_model_request` 原本断言超预算历史只发 1 个请求；v0.1.3 起超预算先发摘要请求，该测试最小适配为 2 个请求（先 `COMPACT_SYSTEM_PROMPT` 摘要请求、后正式请求），正式请求断言系统提示、`SUMMARY_PREFIX` 摘要消息、保留后缀以 User 开头、最新用户消息保留与预算上限。

### 3.20 智能抠图（背景移除）（v0.1.4）

- **引擎模块**（`src/engine/cutout.rs`，纯函数、无 GPUI 依赖）：
  - 常量：`pub const DEFAULT_TOLERANCE: f32 = 30.0`、`pub const MAX_TOLERANCE: f32 = 100.0`、`pub const MAX_FEATHER: f32 = 10.0`
  - `pub struct Cutout { pub enabled: bool, pub tolerance: f32, pub feather: f32 }`（derive `Debug, Clone, Copy, PartialEq`），`Default` 为 `{ enabled: false, tolerance: 30.0, feather: 0.0 }`
  - `Cutout::new(enabled: bool, tolerance: f32, feather: f32) -> Result<Self, String>`（调用 `validate_cutout`）；`Cutout::is_identity(&self) -> bool`（`!self.enabled`）
  - `pub fn validate_cutout(tolerance: f32, feather: f32) -> Result<(), String>`：非有限 → 「抠图参数必须是有限数值」；`tolerance` 不在 [0, 100] → 「抠图容差 {v} 超出允许范围 [0, 100]」；`feather` 不在 [0, 10] → 「抠图羽化 {v} 超出允许范围 [0, 10]」
  - `pub fn border_reference_color(image: &RgbaImage) -> [f32; 3]`：1 像素边框全部像素（角只计一次）RGB 均值
  - `pub fn background_mask(image: &RgbaImage, tolerance: f32) -> Vec<bool>`：按 §2.22 规则从边框种子做 4 邻域 BFS；返回长度 `w*h` 的掩码（true = 背景）
  - `pub fn feather_alpha(alpha: &[u8], width: u32, height: u32, radius: usize) -> Vec<u8>`：对前景 alpha 平面（背景 0/前景 255）做可分离盒式模糊——先水平后垂直，窗口 `[x-r, x+r]` 按边界裁剪取均值，结果四舍五入回 u8（用滑动和实现 O(w*h)）
  - `pub fn apply_cutout(image: &RgbaImage, cutout: &Cutout) -> RgbaImage`：按 §2.22 流程：未启用直接 `clone`；否则算掩码 → 置背景 alpha 0 → 若 `feather.round() as usize > 0` 用 `feather_alpha` 生成平滑 alpha 并与原 alpha 相乘 `round(blurred * original_alpha / 255)` → 写回 alpha，RGB 不变
- **参数与会话**：`EditParams` 增加 `cutout: Cutout`（默认）；`EditSession::set_cutout(&mut self, cutout: Cutout) -> Result<(), String>`（先 `validate_cutout`；值相同直接 `Ok(())` 不记历史；否则经 `record_change` 记录历史后写入）；`render()` 在细节之后调用 `apply_cutout`（`if !cutout.is_identity()`）；`history::describe_change` 增加「抠图」/「关闭抠图」标签；`params_json` 增加 `"cutout": {"enabled": bool, "tolerance": f32, "feather": f32}`。
- **MCP 工具**：`src/mcp/tools.rs` 增加 `TOOL_ADJUST_CUTOUT = "adjust_cutout"` 与 `AdjustCutoutParams { enabled: bool, tolerance: f32, feather: f32 }`（三个字段必填），`TOOL_NAMES` 扩为 13 个（追加在 `adjust_curve` 之后）；`execute_tool` 分发 `execute_adjust_cutout`：未打开图片沿用既有 NO_IMAGE 错误，`parse_params` 失败沿用「参数解析失败：…」，校验失败返回 `{"ok": false, "error": "抠图调整失败：{error}"}`，成功返回 `{"ok": true, "before": …, "after": …}`。
- **系统提示**：`SYSTEM_PROMPT` 工具说明补充 `adjust_cutout`（启用、容差 0–100、羽化 0–10，透明背景）。
- **界面**（`src/ui/cutout_bar.rs` + `src/ui/adjust_bar.rs`）：
  - `AdjustTab` 增加 `Cutout` 变体；页签按钮 id `adjust-tab-cutout`（文案「抠图」，排在「细节」之后）；`adjust_bar.rs` 增加 `pub const CUTOUT_BAR_HEIGHT: f32 = 84.0`；高度选择为 `Levels | Curve | Cutout => 84.0`。
  - `cutout_bar.rs` 常量：`CUTOUT_TRACK_WIDTH: f32 = 48.0`、`CUTOUT_VALUE_WIDTH: f32 = 36.0`；纯映射函数 `fraction_from_tolerance`/`tolerance_from_fraction`（0..=100 量化到整数）、`fraction_from_feather`/`feather_from_fraction`（0..=10 量化到整数）、`cutout_toggle_label(enabled: bool) -> &'static str`（未启用「启用抠图」，启用「关闭抠图」）。
  - `cutout_bar::render(cutout: Cutout, palette: &'static Theme, tolerance_bounds: Rc<Cell<Bounds<Pixels>>>, feather_bounds: Rc<Cell<Bounds<Pixels>>>, cx: &mut Context<App>) -> impl IntoElement + use<>`：两行（`flex_col` `gap_1`）：第一行切换按钮 `cutout-toggle`（`cutout_toggle_label`）+「重置」按钮 `cutout-reset`；第二行「容差」+ 滑块 `cutout-tolerance-slider` + 数值（整数）+「羽化」+ 滑块 `cutout-feather-slider` + 数值（整数）。
  - `App` 新增字段：`cutout_tolerance_slider_bounds`、`cutout_tolerance_dragging`、`cutout_feather_slider_bounds`、`cutout_feather_dragging`；回调 `toggle_cutout(cx)`（取当前参数翻转 `enabled` 后写入）、`reset_cutout(cx)`（恢复 `Cutout::default()`）、`set_cutout(cutout, cx)`（写入并渲染，失败写 `status_message` 如 `抠图设置失败：{error}`）；滑块回调 `on_cutout_tolerance_slider_mouse_down`/`on_cutout_tolerance_mouse_move`/`on_cutout_tolerance_mouse_up` 与羽化同组（按下 `begin_session_interaction`、拖动实时写参数并渲染、松开 `end_session_interaction`）。
- **测试更新（由 lead 完成）**：`tests/mcp_tools_test.rs` 的 `EXPECTED_TOOLS` 加入 `adjust_cutout`（13 个）；`tests/mcp_preview_test.rs` 两处 `12` 改为 `13` 并加 `assert!(TOOL_NAMES.contains(&"adjust_cutout"))`；CC 不得修改既有测试文件。

### 4.16 抠图页签交互（v0.1.4）

- 页签顺序：曝光、白平衡、滤镜、色阶、曲线、细节、抠图；抠图页签 id `adjust-tab-cutout`。
- 内容两行（高 `CUTOUT_BAR_HEIGHT = 84.0`）：
  - 第一行：切换按钮（`cutout-toggle`，文案「启用抠图」/「关闭抠图」）+「重置」按钮（`cutout-reset`）。
  - 第二行：「容差」标签 + 滑块（`CUTOUT_TRACK_WIDTH = 48.0`）+ 数值（`CUTOUT_VALUE_WIDTH = 36.0`，整数）+「羽化」标签 + 滑块 + 数值（整数）。
- 宽度预算（最小窗口 1024px，预览列 644px）：页签 7 项 = 46+60+46+46+46+46+46 + 6×4 = 360px；左内边距 32px；页签与内容间距 12px；内容第二行 = 28+48+36+8+28+48+36 = 232px；合计 636px ≤ 644px（测试 `cutout_tab_fits_minimum_window` 断言）。
- 拖动行为：与色阶/细节滑块一致（按下记录交互起点、拖动写入并刷新、松开结束交互合并一条历史）；未启用时拖动仍写入参数（启用后生效）。

### 3.21 AI 擦除/修复（v0.1.5）

- **引擎模块**（`src/engine/erase.rs`，纯函数、无 GPUI 依赖）：
  - `pub struct EraseRegion { pub x: u32, pub y: u32, pub width: u32, pub height: u32 }`（derive `Debug, Clone, Copy, PartialEq, Eq`），`EraseRegion::new(x, y, width, height) -> Self`
  - `pub fn validate_erase_region(region: EraseRegion, width: u32, height: u32) -> Result<(), String>`：`width == 0 || height == 0` → 「擦除区域宽高必须大于 0」；`x as u64 + width as u64 > width as u64 || y as u64 + height as u64 > height as u64` → 「擦除区域超出图像范围」
  - `pub fn erase_region(image: &RgbaImage, region: EraseRegion) -> RgbaImage`：按 §2.23 分层扩散算法；区域越界/零宽高/覆盖全图时返回 `image.clone()`；尺寸不变、区域外逐字节不变
- **参数与会话**：`EditParams` 增加 `erase: Option<EraseRegion>`（默认 `None`）；`EditSession::set_erase(&mut self, region: Option<EraseRegion>) -> Result<(), String>`（`Some` 先按当前渲染尺寸校验：旋转后尺寸，若有裁剪取裁剪宽高；值相同直接 `Ok(())` 不记历史；变化经 `record_change` 记历史）；`set_rotation` 角度变化时同时清空 `crop` 与 `erase`；`set_crop` 变化时清空 `erase`；`render()` 在裁剪之后、曝光之前调用 `erase_region`；`history::describe_change` 在裁剪之后增加擦除标签「擦除 {w}×{h}」/「清除擦除」。
- **MCP 工具**：`src/mcp/tools.rs` 增加 `TOOL_ERASE_REGION = "erase_region"` 与 `EraseRegionParams { x: u32, y: u32, width: u32, height: u32 }`（四个字段必填），`TOOL_NAMES` 扩为 14 个（追加在末尾，即 `get_image_preview` 之后；既有测试 `tests/mcp_cutout_test.rs` 断言 `adjust_cutout` 之后紧跟 `get_image_preview`，故不改其相邻关系）；`execute_tool` 分发 `execute_erase_region`：未打开图片沿用 NO_IMAGE 错误，`parse_params` 失败沿用「参数解析失败：…」，校验失败返回 `{"ok": false, "error": "擦除失败：{error}"}`，成功返回 `{"ok": true, "before": …, "after": …}`；`params_json` 增加 `"erase": {"x":…,"y":…,"width":…,"height":…}|null`。
- **系统提示**：`SYSTEM_PROMPT` 的工具说明补充 `erase_region`（擦除并修复指定矩形区域，用周围像素扩散填充，坐标相对当前渲染结果）。
- **界面**（`src/ui/toolbar.rs`、`src/app.rs`）：
  - `ToolbarMode` 增加 `Erase` 变体；普通模式在「裁剪」按钮之后新增按钮 `toolbar-erase`（文案「修复」），点击 `App::enter_erase_mode(cx)`；擦除模式工具条：`undo-button`、`redo-button`、「确认擦除」按钮 `toolbar-erase-confirm`、「取消」按钮 `toolbar-erase-cancel`、提示「在画布上拖拽选择要擦除的区域」。
  - `App` 新增状态：`erase_mode: bool`、`erase_selection: Option<Crop>`、`erase_anchor: Option<(f32, f32)>`、`erase_dragging: bool`；`enter_erase_mode`（需要已打开图片；置 `erase_mode = true`、`crop_mode = false`、清空 `crop_selection`/`crop_anchor`/`crop_dragging` 与 `erase_selection`/`erase_anchor`/`erase_dragging`、`angle_dragging = false`、`preview.end_drag()`）、`cancel_erase(cx)`、`confirm_erase(cx)`；`exit_crop_mode` 同时退出擦除模式并清空擦除选区。
  - 画布鼠标处理（`on_canvas_mouse_down`/`on_canvas_mouse_move`/`on_canvas_mouse_up`/`on_canvas_mouse_exit`）：`erase_mode` 时复用 `crop_tool::screen_to_image` 与 `crop_tool::selection_from_drag(anchor, cursor, size, None)`，写入 `erase_selection`，不调用 `preview.start_drag`/`drag_to`；`render()` 中 `erase_mode` 且存在选区时叠加 `crop_tool::selection_overlay`（与裁剪模式相同的遮罩）。
  - `confirm_erase`：无选区 → `status_message = Some("请先在画布上拖拽选择擦除区域")`；有选区 → 锁会话 `set_erase(Some(EraseRegion::new(sel.x, sel.y, sel.width, sel.height)))` → 成功取 `session.render()` 替换共享文档、`document_revision +1`、退出擦除模式并清空选区、`status_message = Some("擦除修复已应用")`；失败 `status_message = Some(format!("擦除失败：{error}"))`；不调用 `preview.reset_view()`。
  - Esc 处理：`on_key_down` 依次设置弹窗 → 历史面板 → 裁剪模式 → 擦除模式（`cancel_erase`）。
  - 打开图片（`finish_open` 内重置状态处）同时把 `erase_mode`、`erase_selection`、`erase_anchor`、`erase_dragging` 复位。
- **测试更新（由 lead 完成）**：`tests/mcp_tools_test.rs` 的 `EXPECTED_TOOLS` 加入 `erase_region`（14 个）；`tests/mcp_preview_test.rs` 两处 `13` 改为 `14` 并加 `assert!(TOOL_NAMES.contains(&"erase_region"))`；CC 不得修改既有测试文件。

### 4.17 擦除模式交互（v0.1.5）

- 工具条普通模式新增「修复」按钮（id `toolbar-erase`，位于「裁剪」之后）：点击进入擦除模式。
- 擦除模式工具条：撤销（`undo-button`）、重做（`redo-button`）、确认按钮（`toolbar-erase-confirm`，文案「确认擦除」）、取消按钮（`toolbar-erase-cancel`，文案「取消」）、提示文字「在画布上拖拽选择要擦除的区域」。
- 画布：按住左键拖拽出自由矩形选区（坐标换算与自由裁剪相同，钳制在图像范围内），选区遮罩复用 `crop_tool::selection_overlay`；拖拽期间不平移、不缩放画布。
- 确认：无选区 → 状态栏「请先在画布上拖拽选择擦除区域」；有选区 → 写入擦除区域并重渲染，退出擦除模式，状态栏「擦除修复已应用」，不重置视图；失败 → 状态栏「擦除失败：{错误}」。
- 取消：退出擦除模式并清空选区，不改参数。
- Esc 优先级：设置弹窗 → 历史面板 → 裁剪模式 → 擦除模式。

### 3.22 色调映射（阴影/高光）（v0.2.0）

- **引擎模块**（`src/engine/tone.rs`，纯函数）：
  - `pub const TONE_MIN: f32 = -1.0;`、`pub const TONE_MAX: f32 = 1.0;`、`pub const TONE_STEP: f32 = 0.05;`
  - `pub struct ToneMapping { pub shadows: f32, pub highlights: f32 }`（derive `Debug, Clone, Copy, PartialEq, Default`）
  - `impl ToneMapping { pub fn new(shadows: f32, highlights: f32) -> Result<Self, String>; pub fn is_identity(&self) -> bool }`（`is_identity` = 两者均为 0.0）
  - `pub fn validate_tone(shadows: f32, highlights: f32) -> Result<(), String>`（消息见 §2.24）
  - `pub fn apply_tone_mapping(image: &RgbaImage, tone: &ToneMapping) -> RgbaImage`（§2.24 公式；`is_identity` 时返回 `image.clone()`）
- **参数与会话**：`EditParams.tone: ToneMapping`（默认）；`EditSession::set_tone_mapping(&mut self, tone: ToneMapping) -> Result<(), String>`（先 `validate_tone`，值相同返回 `Ok(())` 不记历史，否则 `record_change` 后写入）；`render()` 在 `apply_white_balance` 之后、`apply_levels` 之前调用 `apply_tone_mapping`；`history::describe_change` 增加「影调」标签（`before.tone != after.tone`）。
- **MCP 工具**：`tools.rs` 增加 `TOOL_ADJUST_TONE_MAPPING = "adjust_tone_mapping"` 与 `AdjustToneMappingParams { shadows: f32, highlights: f32 }`（两字段必填），`TOOL_NAMES` 扩为 15 个（追加在末尾 `erase_region` 之后）；`execute_tool` 分发 `execute_adjust_tone_mapping`（未打开图片沿用 NO_IMAGE 错误；`parse_params` 失败沿用「参数解析失败：…」；校验失败 `{"ok": false, "error": "影调调整失败：{error}"}`；成功 `before_after`）；`params_json` 增加 `"tone": {"shadows":…,"highlights":…}`。
- **系统提示**：`SYSTEM_PROMPT` 工具说明补充 `adjust_tone_mapping 设置影调映射（阴影与高光均为 -1–1，0 为不变）`。
- **界面**（`src/ui/tone_bar.rs`、`src/ui/adjust_bar.rs`、`src/app.rs`）：
  - 常量：`TONE_TRACK_WIDTH: f32 = 48.0`、`TONE_VALUE_WIDTH: f32 = 36.0`；`TONE_BAR_HEIGHT: f32 = 84.0`（`adjust_bar.rs`）。
  - 纯函数：`fraction_from_tone(value: f32) -> f32`（`((value + 1.0) / 2.0).clamp(0.0, 1.0)`）；`tone_from_fraction(fraction: f32) -> f32`（`raw = fraction.clamp(0.0, 1.0) * 2.0 - 1.0`，`(raw * 20.0).round() / 20.0`，即步进 0.05）；`format_tone(value: f32) -> String`（`abs < 0.005` → `"0.00"`，否则 `{value:+.2}`）。
  - `tone_bar::render(tone: ToneMapping, palette, shadows_bounds, highlights_bounds, cx) -> impl IntoElement + use<>`：`flex_col gap_1`，第一行「阴影」标签 + slider（id `tone-shadows-slider`）+ 数值（id `tone-shadows-value`）；第二行「高光」标签 + slider（id `tone-highlights-slider`）+ 数值（id `tone-highlights-value`）+「重置」按钮（id `tone-reset`）。
  - `AdjustTab::Tone`；页签按钮 id `adjust-tab-tone` 文案「影调」，排在「抠图」之后；`bar_height` 匹配 `Levels | Curve | Cutout | Tone => 84.0`；`adjust_bar::render` 签名增加 `tone: ToneMapping`（在 `cutout: Cutout` 之后）与 `tone_shadows_slider_bounds`/`tone_highlights_slider_bounds`（在 `cutout_feather_slider_bounds` 之后）。
  - `App` 新增字段：`tone_shadows_slider_bounds`、`tone_shadows_dragging`、`tone_highlights_slider_bounds`、`tone_highlights_dragging`；方法 `set_tone_mapping(&mut self, tone: ToneMapping, cx)`（锁 session `set_tone_mapping` → 成功 `render` 写共享文档 + `document_revision +1`，失败 `status_message = Some(format!("影调调整失败：{error}"))`）、`reset_tone_mapping(cx)`（`set_tone_mapping(ToneMapping::default(), cx)`）；滑块回调 `on_tone_shadows_slider_mouse_down`、`on_tone_highlights_slider_mouse_down`（`begin_session_interaction`）、`on_tone_shadows_mouse_up`、`on_tone_highlights_mouse_up`（`end_session_interaction`）；`render` 中向 `adjust_bar::render` 传参与 `on_mouse_up` 注册松开回调；`src/ui/mod.rs` 加 `pub mod tone_bar;`。
- **测试更新（由 lead 完成）**：`tests/mcp_tools_test.rs` `EXPECTED_TOOLS` 加入 `adjust_tone_mapping`（15 个）；`tests/mcp_preview_test.rs` 两处 `14` → `15`；`tests/mcp_erase_test.rs` `TOOL_NAMES.len()` `14` → `15`。

### 4.18 影调页签交互（v0.2.0）

- 页签「影调」（id `adjust-tab-tone`）排在「抠图」之后，共 8 个页签；页签下两行，栏高 84px。
- 第一行：标签「阴影」、滑块 `tone-shadows-slider`、数值 `tone-shadows-value`；第二行：标签「高光」、滑块 `tone-highlights-slider`、数值 `tone-highlights-value`、「重置」按钮 `tone-reset`。
- 滑块范围 -1..1、步进 0.05，数值两位小数带符号（0 显示 `0.00`）；拖动实时刷新预览，按下/松开合并为一条历史；重置恢复 0/0。
- 宽度预算：页签 8 个合计 46×7 + 60 + 7×4 = 410px；内容（第二行）28 + 48 + 36 + 4 + 44 = 160px；总宽 32 + 410 + 12 + 160 = 614px ≤ 644px。

### 3.23 文本输入选区与剪贴板（v0.2.0）

- **`src/ui/text_input.rs` 状态**：`TextInputState` 新增 `pub anchor: usize`（默认 0，字节下标，始终在字符边界）；既有公开字段 `value`、`cursor` 保留。
- **`TextInputState` 新增方法**：
  - `pub fn selection(&self) -> Option<Range<usize>>`：`anchor != cursor` 时返回升序区间，否则 `None`
  - `pub fn selected_text(&self) -> Option<&str>`
  - `pub fn select_all(&mut self)`：`anchor = 0`、`cursor = value.len()`
  - `pub fn set_cursor(&mut self, offset: usize)`：clamp 到字符边界，`anchor = cursor = offset`
  - `pub fn extend_selection_to(&mut self, offset: usize)`：只改 `cursor`（clamp 到字符边界），保持 `anchor`
  - `pub fn extend_left(&mut self)` / `pub fn extend_right(&mut self)`：按字符前后移动 `cursor`，保持 `anchor`
  - `pub fn cut_selection(&mut self) -> Option<String>`：有选区时 `push_undo` 后删除选区并返回文本，`cursor`/`anchor` 收到选区起点；无选区返回 `None` 不改动
  - `move_left`/`move_right`/`home`/`end`：有选区时折叠到选区首（左/Home）或尾（右/End）并收拢 `anchor`；无选区保持原行为
  - `insert`：有选区时先删除选区再插入（只 `push_undo` 一次）；`backspace`/`delete`：有选区时删除选区并收拢 `anchor`（只 `push_undo` 一次）
  - `text_range()`：返回当前选区（无选区时 `cursor..cursor`）
  - `set_value`/`clear`/`replace_range`/`undo`/`redo` 后 `anchor` 同步到新光标
- **粘贴清洗**：`pub fn sanitize_pasted_text(text: &str) -> String`（模块内自由函数，供粘贴与测试使用）：`\r\n`、`\r`、`\n` 各替换为一个空格，其余 `char::is_control` 字符移除。
- **`TextInput::on_key_down`**：`primary_modifier`（`control || platform`）且非 `alt` 时：`a` 全选；`c` 用 `cx.write_to_clipboard(ClipboardItem::new_string(text))`；`x` 剪切并写剪贴板；`v` 用 `cx.read_from_clipboard().and_then(|item| item.text())` 读取，`sanitize_pasted_text` 非空则 `insert`；以上均 `cx.stop_propagation()`。`Shift+Left/Right/Home/End` 扩展选区。文本变化走 `notify_changed`，纯光标/选区变化走 `notify_cursor`。
- **鼠标**：`on_mouse_down` 用 `state.set_cursor(offset)` 并置 `dragging = true`；新增 `on_mouse_move`（左键按住且 `dragging` 时 `extend_selection_to(index_for_point)`）；`on_mouse_up` 置 `dragging = false`；root 绑定 `.on_mouse_move` 与 `.on_mouse_up`。
- **渲染**：`build_text_runs` 增加选区范围参数，选中范围为带 `background_color = Some(palette.accent.opacity(0.25))`（或主题等价高亮色）的 `TextRun`；遮罩输入框用 `display_offset` 换算圆点位置范围。
- **`impl EntityInputHandler`**：`selected_text_range` 返回选区（升序，`reversed` 表示 anchor 在 cursor 之后）；`replace_text_in_range` 默认范围使用选区；`set_selected_text_range` 写入 `anchor` 与 `cursor`；`selected_text_range` 需与 `marked_range` 组合协调（IME 优先）。

### 3.24 应用图标（v0.2.0）

- **资源文件**：`assets/icon.svg`（矢量源）、`assets/icon.png`（256×256 RGBA）、`assets/icon.ico`（16/24/32/48/64/128/256 多尺寸，256 条目录用 PNG 数据）、`assets/app.rc`（`IDI_APP_ICON ICON "icon.ico"`）、`tools/gen_icon.py`（仅标准库的生成脚本，可重复运行并产出上述位图）。
- **`src/ui/app_icon.rs`**（`src/ui/mod.rs` 加 `pub mod app_icon;`）：
  - `pub const APP_ICON_PNG: &[u8] = include_bytes!("../../assets/icon.png");`
  - `pub fn app_icon_rgba() -> image::RgbaImage`（用 `image::load_from_memory` 解码内嵌 PNG 并转 RGBA8）
  - `pub fn window_icon() -> std::sync::Arc<image::RgbaImage>`
  - `pub fn render(size: f32) -> impl IntoElement`（用 gpui `img` + `Image::from_bytes(ImageFormat::Png, APP_ICON_PNG.to_vec())`，`size(px(size))`，圆角）
- **`src/ui/title_bar.rs`**：标题文字左侧渲染 18px 图标（`app_icon::render(18.0)`），不拦截点击，不改既有按钮 id/顺序/标题栏高 40px。
- **`src/main.rs`**：`WindowOptions.icon: Some(app_icon::window_icon())`。
- **`build.rs`**：若 `CARGO_CFG_TARGET_OS == "windows"`：按 `WINDRES` 环境变量 → `x86_64-w64-mingw32-windres` → `windres` 查找工具，以 `windres --include-dir assets -i assets/app.rc -o $OUT_DIR/app_icon.o --target=pe-x86-64` 编译（失败仅 `cargo:warning` 跳过），成功则 `println!("cargo:rustc-link-arg-bins={}", obj_path)`；`rerun-if-changed=assets/icon.ico` 与 `assets/app.rc`。

### 3.25 区域蒙版与分层（v0.2.1）

- **引擎模块**（`src/engine/region.rs`，纯函数、无 GPUI 依赖）：
  - 常量：`pub const MAX_REGION_LAYERS: usize = 4`、`pub const MAX_REGION_FEATHER: f32 = 50.0`、`pub const REGION_EXPOSURE_MIN: f32 = -5.0`、`pub const REGION_EXPOSURE_MAX: f32 = 5.0`、`pub const REGION_TEMPERATURE_MIN_K: f32 = 2000.0`、`pub const REGION_TEMPERATURE_MAX_K: f32 = 50000.0`、`pub const REGION_TEMPERATURE_NEUTRAL_K: f32 = 6500.0`、`pub const REGION_TINT_MIN: f32 = -1.0`、`pub const REGION_TINT_MAX: f32 = 1.0`
  - `pub enum RegionShape { Rect, Ellipse }`（derive `Debug, Clone, Copy, PartialEq, Eq, Default`，Default 为 `Rect`）；`pub const ALL: [RegionShape; 2]`；`pub fn id(self) -> &'static str`（`rect`/`ellipse`）；`pub fn display_name(self) -> &'static str`（「矩形」/「椭圆」）；`pub fn from_id(id: &str) -> Option<Self>`
  - `pub struct RegionLayer { pub enabled: bool, pub shape: RegionShape, pub x: u32, pub y: u32, pub width: u32, pub height: u32, pub feather: f32, pub exposure_ev: f32, pub temperature_k: f32, pub tint: f32, pub invert: bool }`（derive `Debug, Clone, Copy, PartialEq`，手写 `Default`：`enabled=false, Rect, 0,0,0,0, 0.0, 0.0, 6500.0, 0.0, false`）；`RegionLayer::is_identity(&self) -> bool`（`!enabled || (exposure_ev == 0.0 && temperature_k == 6500.0 && tint == 0.0)`）
  - `pub fn validate_region_layer(layer: RegionLayer, width: u32, height: u32) -> Result<(), String>`：按 §2.27 规则校验；`enabled = false` 时只校验数值有限性与取值范围，不校验几何；`enabled = true` 时再校验宽高与越界
  - `pub fn region_alpha(layer: &RegionLayer, width: u32, height: u32) -> Vec<f32>`：按 §2.27 蒙版算法返回长度 `width * height` 的 alpha（0.0..=1.0），索引 `y * width + x`
  - `pub fn apply_region_layers(image: &RgbaImage, layers: &[RegionLayer; MAX_REGION_LAYERS]) -> RgbaImage`：防御跳过后按层 0→3 叠加；每层对当前像素副本复用 `Exposure::new(exposure_ev).apply`（`exposure_ev != 0` 时）与 `WhiteBalance::new(temperature_k, tint).apply`（非中性时）整体调整副本，再按 alpha 混合；返回尺寸不变的新图像
- **参数与会话**：`EditParams.regions: [RegionLayer; MAX_REGION_LAYERS]`（保持 `EditParams: Copy`）；`EditSession::set_region_layer(&mut self, index: usize, layer: RegionLayer) -> Result<(), String>`（索引检查「区域层索引超出范围」→ 校验 → 同值不记历史 → `record_change` 写入）；`EditSession::clear_regions(&mut self)`（全默认不记历史，否则记一条并清零）；`set_rotation` 角度变化与 `set_crop` 变化时同时清空 `regions`；`render()` 在 `apply_filter` 之后、`apply_detail` 之前调用 `apply_region_layers`（所有层 `is_identity` 时跳过）；`history::describe_change` 在滤镜标签之后：`before.regions != after.regions` 时全部为默认 → 「清除区域」否则 → 「区域调整」。
- **MCP 工具**：`tools.rs` 增加 `TOOL_ADJUST_REGION = "adjust_region"` 与 `AdjustRegionParams { index: u32（#[serde(default)]）, enabled: bool（#[serde(default = "default_region_enabled")] 默认 true）, shape: Option<String>, x: u32, y: u32, width: u32, height: u32, feather: f32（#[serde(default)]）, exposure_ev: f32（#[serde(default)]）, temperature_k: f32（#[serde(default = "default_region_temperature")] 默认 6500.0）, tint: f32（#[serde(default)]）, invert: bool（#[serde(default)]） }`（derive `Debug, Clone, Deserialize, JsonSchema`），`TOOL_NAMES` 扩为 16 个（追加在末尾，即 `adjust_tone_mapping` 之后）；`execute_tool` 分发 `execute_adjust_region`：先 `parse_params::<AdjustRegionParams>`，再查会话（未打开沿用 `NO_IMAGE_ERROR`），`shape` 按 `RegionShape::from_id` 解析（未知 → `{"ok": false, "error": "区域调整失败：未知区域形状 {值}"}`，默认 `rect`），调用 `set_region_layer(index as usize, layer)`，失败 `{"ok": false, "error": "区域调整失败：{error}"}`，成功 `before_after(before, params_json(after))`；`params_json` 增加 `"regions": [{"enabled":…, "shape": "rect"|"ellipse", "x":…, "y":…, "width":…, "height":…, "feather":…, "exposure_ev":…, "temperature_k":…, "tint":…, "invert":…}, …]`（4 个元素）；`SYSTEM_PROMPT` 增加 `adjust_region` 一行说明；`tool_definitions` 增加含必填字段说明的描述（中文）。
- **界面**：
  - `src/ui/adjust_bar.rs`：`AdjustTab` 增 `Region`；`tab_button` 内边距由 `px_2()` 改为 `px_1()`；新增 `pub const REGION_BAR_HEIGHT: f32 = 112.0`，`bar_height` 的 84/112 选择包含 `Region`；`render` 参数增加 `regions: [RegionLayer; MAX_REGION_LAYERS]`、`region_index: usize`、`region_exposure_slider_bounds`、`region_feather_slider_bounds`（以及既有参数顺序保持，新增参数放在 `tone` 之后、`cx` 之前或末尾均可，但调用点同步）；页签顺序「曝光 / 白平衡 / 滤镜 / 色阶 / 曲线 / 细节 / 抠图 / 影调 / 区域」。
  - 新增 `src/ui/region_bar.rs`：常量 `REGION_TRACK_WIDTH: f32 = 30.0`、`REGION_VALUE_WIDTH: f32 = 36.0`；纯函数 `fraction_from_region_exposure(f32) -> f32`、`region_exposure_from_fraction(f32) -> f32`（量化 0.05、钳制 [-5,5]）、`format_region_exposure(f32) -> String`（`0.00`/`+0.50`/`-0.25`，|v|<0.005 视为 0）、`fraction_from_region_feather(f32) -> f32`、`region_feather_from_fraction(f32) -> f32`（取整、钳制 [0,50]）、`format_region_feather(f32) -> String`（`{:.0}`）、`region_exposure_at_position(bounds, mouse_x) -> f32`、`region_feather_at_position(bounds, mouse_x) -> f32`；`render(layer: RegionLayer, index: usize, palette, exposure_bounds, feather_bounds, cx)` 三行布局（见 §4.19），按钮 id 与文案见 §2.27。
  - `src/ui/toolbar.rs`：`ToolbarMode` 增 `Region`；Normal 模式在「修复」之后增加「区域」按钮（id `toolbar-region` → `enter_region_mode`）；`Region` 模式渲染确认按钮（`toolbar-region-confirm`「确认区域」→ `confirm_region`）、取消按钮（`toolbar-region-cancel`「取消」→ `cancel_region`）与提示「在画布上拖拽选择区域」。
  - `src/app.rs`：新增字段 `region_mode: bool`、`region_selection: Option<Crop>`、`region_anchor: Option<(f32, f32)>`、`region_dragging: bool`、`region_index: usize`、`region_exposure_slider_bounds: Rc<Cell<Bounds<Pixels>>>`、`region_feather_slider_bounds: Rc<Cell<Bounds<Pixels>>>`、`region_exposure_dragging: bool`、`region_feather_dragging: bool`；方法 `enter_region_mode`、`cancel_region`、`confirm_region`、`exit_region_mode`（清模式标志与选区/拖动，保留当前图层索引）、`set_region_index`（仅改界面状态，不改参数）、`set_region_layer(layer, cx)`（锁会话读取当前索引 → 取 params → 调 `set_region_layer` → 渲染写回共享图像 → `document_revision++` → notify；错误状态「区域设置失败：{error}」）、`toggle_region_enabled`、`toggle_region_invert`、`clear_regions`、`set_region_shape`、`on_region_exposure_slider_mouse_down/mouse_move/mouse_up`、`on_region_feather_slider_mouse_down/mouse_move/mouse_up`（滑块拖动 `begin_session_interaction`/`end_session_interaction` 合并历史，模式同影调滑块）；画布事件在擦除分支之后增加区域分支（down 记录 anchor 并清选区、move 用 `crop_tool::selection_from_drag(anchor, cursor, image_size, None)`、up/exit 清 dragging）；画布渲染在区域模式下叠加 `crop_tool::selection_overlay`；`finish_open` 复位区域状态（`region_index = 0`、退出区域模式）；Esc 顺序按 §2.27；`exit_crop_mode` 同处调用时保持既有行为（裁剪/擦除/区域互斥进入：进入任一模式先退出其它模式）。
- **测试更新（由 lead 完成）**：`tests/mcp_tools_test.rs` 的 `EXPECTED_TOOLS` 加入 `adjust_region`（16 个）；`tests/mcp_preview_test.rs` 两处 `15` 改为 `16`；`tests/mcp_erase_test.rs:85` 与 `tests/mcp_tone_test.rs:89` 的 `TOOL_NAMES.len(), 15` 改为 `16`；CC 不得修改既有测试文件。

### 4.19 区域页签与选区模式交互（v0.2.1）

- **页签**：「区域」位于第 9 位（id `adjust-tab-region`），三行布局、高 112px；页签按钮内边距收紧到 `px_1()`。
- **第 1 行**：图层按钮「1」「2」「3」「4」（`region-layer-0`..`region-layer-3`），当前编辑层强调色高亮；形状按钮「矩」（`region-shape-rect`）与「椭」（`region-shape-ellipse`），当前形状高亮。宽度：6 × 32 + 5 × 4 = 212px。
- **第 2 行**：启停按钮（`region-toggle`，按当前层 enabled 显示「启用」/「停用」）、反选（`region-invert`，按当前层 invert 高亮）、清除（`region-clear`）；宽度 ≤ 212px。
- **第 3 行**：曝光滑块组（标签「曝光」+ 轨道 30px + 数值 36px）与羽化滑块组（标签「羽化」+ 轨道 30px + 数值 36px），两组间距 8px，总宽 212px。最小窗口宽度预算：`32 + 388 + 12 + 212 = 644 ≤ 644`。
- **拖动**：曝光滑块拖动实时预览并 `begin_session_interaction`/`end_session_interaction` 合并历史；羽化同理；按钮点击各自记录一条历史；图层切换仅界面状态。
- **选区模式**：工具条「区域」进入；画布拖拽显示半透明选区（复用 `crop_tool::selection_from_drag`/`selection_overlay`）；确认把选区写入当前层并启用（`shape` 保留当前层、其它调整值保留），失败显示「区域设置失败：{error}」，成功「区域已应用」；取消或 Esc 退出模式并清选区；打开新图片、旋转、裁剪后清空区域层并重置选区。

### 3.26 人脸定位与美颜基础设施（v0.2.2）

- **依赖与模型**：`Cargo.toml` 增加 `tract-onnx = "0.22"`（纯 Rust，无 C 依赖）；新增 `assets/models/face_detection_yunet_2023mar.onnx`、`assets/models/selfie_segmentation.onnx`、`assets/models/README.md`（来源、SHA-256、许可证）；引擎用 `include_bytes!` 内嵌模型字节，进程内缓存已加载的推理计划（`OnceLock` 或等价缓存），运行时不联网、不 panic。
- **`src/engine/face.rs`**（纯函数，无 GPUI 依赖）：
  - 常量：`pub const YUNET_INPUT_SIZE: u32 = 640`、`pub const FACE_SCORE_THRESHOLD: f32 = 0.9`、`pub const FACE_NMS_THRESHOLD: f32 = 0.3`
  - `pub struct Face { pub x: f32, pub y: f32, pub width: f32, pub height: f32, pub confidence: f32, pub landmarks: [[f32; 2]; 5] }`（derive `Debug, Clone, Copy, PartialEq`）
  - `pub fn preprocess_yunet(image: &RgbaImage) -> Vec<f32>`：双线性缩放到 640×640，输出 NCHW BGR f32（0..255），长度 `3 * 640 * 640`
  - `pub fn decode_yunet_stride(cls: &[f32], obj: &[f32], bbox: &[f32], kps: &[f32], cols: usize, rows: usize, stride: u32, score_threshold: f32) -> Vec<Face>`：按 §2.28 公式解码一个 stride 的候选，坐标为模型输入 640×640 像素空间（f32 不舍入）；数组长度不足时返回空
  - `pub fn nms_faces(faces: &[Face], iou_threshold: f32) -> Vec<Face>`：置信度降序贪心保留，IoU > 阈值则抑制，返回置信度降序
  - `pub fn scale_faces(faces: &[Face], scale_x: f32, scale_y: f32, width: u32, height: u32) -> Vec<Face>`：缩放后把框钳制到 `[0, width] × [0, height]`（重算宽高）、关键点钳制到 `[0, width]`/`[0, height]`，保持输入顺序
  - `pub fn detect_faces(image: &RgbaImage) -> Result<Vec<Face>, String>`：预处理 → 运行 YuNet → 三 stride 各调用 `decode_yunet_stride`（cols = rows = 80/40/20，stride = 8/16/32，阈值 0.9）→ `nms_faces(.., 0.3)` → `scale_faces(.., 宽 / 640.0, 高 / 640.0, 宽, 高)` → 置信度降序；模型加载/推理失败返回 `Err("人脸检测失败：{原因}".into())`
- **`src/engine/portrait.rs`**（纯函数，无 GPUI 依赖）：
  - `pub fn upsample_mask(mask: &[f32], src_width: u32, src_height: u32, dst_width: u32, dst_height: u32) -> Vec<f32>`：按 §2.28 中心对齐双线性上采样公式，空源或零尺寸返回空，结果钳制 0..1
  - `pub fn person_mask(image: &RgbaImage) -> Result<Vec<f32>, String>`：RGBA 双线性缩放到 256×256 → RGB NCHW f32（值 / 255）→ 运行 selfie_segmentation 模型 → 取 `alphas` → `upsample_mask` 回原尺寸；失败返回 `Err("人像分割失败：{原因}".into())`
  - `pub fn person_mask_coverage(mask: &[f32]) -> f32`：均值（空掩码 0.0）
  - `pub fn skin_mask(image: &RgbaImage) -> Vec<u8>`：按 §2.28 YCbCr 规则输出 0/255，长度 `宽 * 高`
- **引擎导出**：`src/engine/mod.rs` 增加 `pub mod face; pub mod portrait;` 并重导出 `Face, FACE_NMS_THRESHOLD, FACE_SCORE_THRESHOLD, YUNET_INPUT_SIZE, decode_yunet_stride, detect_faces, nms_faces, preprocess_yunet, scale_faces` 与 `person_mask, person_mask_coverage, skin_mask, upsample_mask`。
- **MCP 工具**：`src/mcp/tools.rs` 增加 `TOOL_DETECT_FACES = "detect_faces"`，`TOOL_NAMES` 扩为 17 个（追加在末尾，即 `adjust_region` 之后）；`tool_definitions` 增加 `detect_faces`（无参数，schema 用 `empty_object_schema()`；中文描述说明返回人脸框、置信度与 5 个关键点及坐标原点）。`src/mcp/executor.rs`：`execute_tool` 分发 `TOOL_DETECT_FACES => execute_detect_faces`；`execute_detect_faces(session, _arguments)` 不解析参数：无会话返回 `error_result(NO_IMAGE_ERROR)`；取 `session.render()` 的像素调用 `detect_faces`，失败 `error_result(error)`，成功返回 `{"ok": true, "faces": [{"x": f.x.round() as i64, "y": f.y.round() as i64, "width": f.width.round() as i64, "height": f.height.round() as i64, "confidence": (f.confidence * 10000.0).round() / 10000.0, "landmarks": [[f.landmarks[0][0].round() as i64, f.landmarks[0][1].round() as i64], ...]}]}`（5 对关键点）；不修改参数、不记历史；`params_json` 不变。
- **系统提示**：`src/llm/controller.rs` 的 `SYSTEM_PROMPT` 增加 `detect_faces` 一句说明（检测当前图片人脸，返回人脸框与 5 个关键点：右眼、左眼、鼻尖、右嘴角、左嘴角）。
- **测试更新（由 lead 完成）**：`tests/mcp_tools_test.rs` 的 `EXPECTED_TOOLS` 加入 `detect_faces`（17 个）；`tests/mcp_preview_test.rs` 两处 `16` 改为 `17`；`tests/mcp_erase_test.rs:85`、`tests/mcp_tone_test.rs:89`、`tests/mcp_region_test.rs:90` 的 `TOOL_NAMES.len(), 16` 改为 `17`；CC 不得修改既有测试文件。
- **无界面变化**：本版不改调整栏、画布、工具条；不新增 §4 交互条目。

### 3.27 肤质美颜（v0.2.3）

- **引擎模块**（`src/engine/beauty.rs`，纯函数、无 GPUI 依赖）：
  - `pub struct SkinBeauty { pub smooth: f32, pub whiten: f32, pub tone: f32, pub blemish: f32 }`（derive `Debug, Clone, Copy, PartialEq, Default`）
  - `impl SkinBeauty { pub fn is_identity(&self) -> bool; pub fn preset() -> Self }`：`is_identity` 四值全 0；`preset()` 返回 `{ smooth: 0.50, whiten: 0.30, tone: 0.10, blemish: 0.40 }`
  - `pub fn validate_beauty(beauty: &SkinBeauty) -> Result<(), String>`：消息见 §2.29（非有限→「美颜参数必须是有限数值」；磨皮/美白/祛斑越界→「磨皮强度 {v} 超出允许范围 [0, 1]」等；肤色→「肤色 {v} 超出允许范围 [-1, 1]」）
  - `pub fn apply_beauty(image: &RgbaImage, beauty: &SkinBeauty) -> RgbaImage`：恒等返回 `image.clone()`；`skin_mask(image)`（`crate::engine::portrait::skin_mask`）得到 mask；按 §2.29 四个 pass 顺序处理并写回，每个 pass 用一帧新副本、只改 `mask == 255` 的像素；窗口均值用重复计算（小图像足够）或卷积辅助均可，但必须按图像边界裁剪、只统计 mask==255 的邻居
- **参数与会话**：`EditParams` 增加 `beauty: SkinBeauty`（默认全 0）；`EditSession::set_beauty(&mut self, beauty: SkinBeauty) -> Result<(), String>`：`validate_beauty` → 与当前值相同返回 `Ok(())` 不记历史 → 变化时 `record_change(before)` 后写入；`render()` 在 `apply_detail` 之后、`apply_cutout` 之前调用 `apply_beauty`（仅非恒等时）；`history::describe_change` 在 `detail` 之后增加「美颜」标签（`before.beauty != after.beauty`）。
- **MCP 工具**：`src/mcp/tools.rs` 增加 `TOOL_ADJUST_BEAUTY = "adjust_beauty"` 与 `AdjustBeautyParams { smooth: f32, whiten: f32, tone: f32, blemish: f32 }`（均必填），`TOOL_NAMES` 扩为 18 个（追加在末尾，即 `detect_faces` 之后）；`tool_definitions` 增加 `adjust_beauty` 中文描述（磨皮/美白/祛斑 0–1、肤色 -1–1）；`src/mcp/executor.rs`：`execute_tool` 分发 `TOOL_ADJUST_BEAUTY => execute_adjust_beauty`（parse_params → 取会话 → `set_beauty` → 失败 `error_result(format!("美颜调整失败：{error}"))` → 成功 `before_after`）；`params_json` 增加 `"beauty": {"smooth":…,"whiten":…,"tone":…,"blemish":…}`；`src/llm/controller.rs` 的 `SYSTEM_PROMPT` 增加 `adjust_beauty` 一句（含一键美颜参考值 0.50/0.30/0.10/0.40）。
- **界面**（`src/ui/beauty_bar.rs`，新文件）：
  - 常量：`pub const BEAUTY_TRACK_WIDTH: f32 = 28.0`、`pub const BEAUTY_VALUE_WIDTH: f32 = 36.0`
  - 纯函数：`fraction_from_beauty(value: f32) -> f32`（`value.clamp(0,1)`）、`beauty_from_fraction(fraction: f32) -> f32`（clamp 后 `(fraction * 20.0).round() / 20.0`）、`fraction_from_tone(value: f32) -> f32`（`((value + 1.0) / 2.0).clamp(0,1)`）、`tone_from_fraction(fraction: f32) -> f32`（`raw = fraction.clamp(0,1) * 2.0 - 1.0`，`(raw * 20.0).round() / 20.0`）、`format_beauty(value: f32) -> String`（`{:.2}`）、`format_tone(value: f32) -> String`（同 `tone_bar::format_tone`：`0.00`/`+0.50`/`-0.25`）、`beauty_at_position(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32`、`tone_at_position(...) -> f32`
  - `render(beauty: SkinBeauty, palette, smooth_bounds, whiten_bounds, tone_bounds, blemish_bounds, cx) -> impl IntoElement`：三行；行 1 磨皮、美白；行 2 肤色、祛斑；行 3 「一键美颜」（`beauty-preset` → `App::apply_beauty_preset`）与「重置」（`beauty-reset` → `App::reset_beauty`）；滑块仅 `.on_mouse_down(MouseButton::Left, ...)`，move/up 由 App 根元素注册；滑块 id `beauty-<name>-slider`、数值 id `beauty-<name>-value`（name ∈ smooth/whiten/tone/blemish）
- **调整栏**：`src/ui/adjust_bar.rs`：`AdjustTab` 增加 `Beauty`；`tab_button` 内边距由 `px_1()` 改为 `px_0p5()`；`bar_height` 对 `Beauty` 返回 `BEAUTY_BAR_HEIGHT`（在 `beauty_bar.rs` 中导出 `pub const BEAUTY_BAR_HEIGHT: f32 = 112.0`；`adjust_bar` 可在 `BAR_HEIGHT` 匹配里直接写 112.0 或引用该常量，但 `Beauty` 高度必须为 112）；页签「美颜」id `adjust-tab-beauty`、位于第 10 位；`render` 签名追加 `beauty: SkinBeauty` 与 `beauty_smooth_slider_bounds`、`beauty_whiten_slider_bounds`、`beauty_tone_slider_bounds`、`beauty_blemish_slider_bounds` 四个 `Rc<Cell<Bounds<Pixels>>>`（顺序放在 region 参数之后、palette 之前，须与 `app.rs` 调用一致）。
- **App**（`src/app.rs`）：新增字段 `beauty_smooth_slider_bounds`、`beauty_smooth_dragging`、`beauty_whiten_slider_bounds`、`beauty_whiten_dragging`、`beauty_tone_slider_bounds`、`beauty_tone_dragging`、`beauty_blemish_slider_bounds`、`beauty_blemish_dragging`（`Rc<Cell<Bounds<Pixels>>>` 初始 `Rc::new(Cell::new(Bounds::default()))`，bool 初始 false）；`finish_open` 及其它重置拖动标志处补齐；新增 `set_beauty(beauty, cx)`（锁会话→值相同 return→`session.set_beauty`→render 写回共享 image、`document_revision+1`、notify；Err → 状态「美颜设置失败：{error}」）、`reset_beauty(cx)`（归零，成功后状态「已重置美颜」）、`apply_beauty_preset(cx)`（套用 `SkinBeauty::preset()`，成功后状态「已套用一键美颜」）、`on_beauty_{smooth,whiten,tone,blemish}_slider_mouse_down/mouse_move/mouse_up`；根元素 `on_mouse_move`/`on_mouse_up` 注册八个新 handler；`adjust_bar::render` 调用传入 `params.beauty` 与四个新 bounds。
- **测试更新（由 lead 完成）**：`tests/mcp_tools_test.rs` 的 `EXPECTED_TOOLS` 加入 `adjust_beauty`（18 个）；`tests/mcp_preview_test.rs` 两处 `17` 改为 `18` 并加 `assert!(TOOL_NAMES.contains(&"adjust_beauty"))`；`tests/mcp_erase_test.rs:85`、`tests/mcp_tone_test.rs:89`、`tests/mcp_region_test.rs:90` 的 `TOOL_NAMES.len(), 17` 改为 `18`；`tests/mcp_face_test.rs` 的 `TOOL_NAMES.len(), 17` 改为 `18` 且 `TOOL_NAMES[TOOL_NAMES.len() - 1] == "detect_faces"` 改为 `TOOL_NAMES[TOOL_NAMES.len() - 2] == "detect_faces"`；CC 不得修改既有测试文件。

### 4.20 美颜页签交互（v0.2.3）

- **页签**：位于第 10 位（id `adjust-tab-beauty`），页签按钮内边距 `px_0p5()`（2px）；最小窗口宽度预算：页签 `9×34 + 48 + 9×4 = 390`，内容 `2×(28 + 4 + 28 + 4 + 36) + 8 = 208`，总宽 `32 + 390 + 12 + 208 = 642 ≤ 644`。
- **三行布局（112px）**：第 1 行磨皮（`beauty-smooth-slider`/`beauty-smooth-value`）与美白（`beauty-whiten-slider`/`beauty-whiten-value`）；第 2 行肤色（`beauty-tone-slider`/`beauty-tone-value`）与祛斑（`beauty-blemish-slider`/`beauty-blemish-value`）；第 3 行「一键美颜」（`beauty-preset`）与「重置」（`beauty-reset`）。滑块轨道 28px、数值宽 36px，每组「标签 + 滑块 + 数值」宽 100px，两列间距 8px。
- **拖动**：四个滑块按下设置 dragging 并 `begin_session_interaction`，移动更新对应参数（`..current.beauty` 保留其它字段），松开或 `!event.dragging()` 时 `end_session_interaction`；历史合并规则同其它滑块。
- **按钮**：一键美颜把四参数设为预设值并记一条历史，状态提示「已套用一键美颜」；重置归零并记一条历史，状态提示「已重置美颜」。

### 3.28 流式健壮性与任务栏图标修复（v0.2.4）

- **图标资源**（`assets/app.rc`）：内容改为单行 `1 ICON "icon.ico"`（图标组以数字 ID 1 命名）。依据：`gpui_platform_windows` 在创建窗口时调用 `load_icon()` → `LoadImageW(模块, MAKEINTRESOURCE(1), IMAGE_ICON, LR_DEFAULTSIZE | LR_SHARED)`，把结果写入窗口类 `WNDCLASS::hIcon`；字符串命名（`IDI_APP_ICON`）无法被该调用取到，`unwrap_or_default()` 后任务栏/标题栏回退系统默认图标。`build.rs`、`assets/icon.ico`、`tools/gen_icon.py`、`src/ui/app_icon.rs` 与 `src/main.rs` 的 `WindowOptions.icon` 不改。
- **SSE 帧分类**（`src/llm/client.rs` 的 `SseAccumulator::push_line`）：解析出 `value: Value` 后按下列顺序处理，注释用简体中文说明每类帧的来源。
  1. `value` 为对象且 `value.get("error").is_some()` → `Err(format!("LLM 流式响应错误：{summary}"))`；`summary` 依次尝试 `error.message`（字符串）、`error` 本身为字符串、否则整个载荷，截断到 200 字符（按 `chars()` 截断，超出补 `…`）。
  2. `value.get("choices")` 为 `null`，或为数组且长度 0 → `return Ok(())`（控制帧：usage-only 或网关保活帧），不置 `saw_choice`、不调用 `on_delta`。
  3. `value` 不含 `choices` 键，或 `choices` 为非空数组但首项不是对象 → `Err("SSE 响应缺少 choices[0]")`。
  4. 其余逻辑（`finish_reason`、`delta.content`、`delta.tool_calls` 按 `index` 合并、`saw_choice = true`）保持不变；`[DONE]`、非法 JSON、`finish()` 的「流式响应为空」亦不变。
  5. 非流式的 `parse_chat_response` 保持原有严格校验（响应缺 `choices[0]` 仍报「LLM 响应缺少 choices[0]」），只放宽流式路径。
- **图片失败提示**（`src/llm/vision.rs`）：新增 `pub fn failure_hint(error: &str, sent_image: bool) -> Option<String>`（纯函数、无 IO）：
  - `!sent_image` → `None`；
  - 错误以「LLM 网络请求失败」或「读取 LLM 响应失败」开头 → `None`；
  - 错误以「LLM 请求失败」「LLM 流式响应错误」开头，或包含「SSE」「流式响应」 → `Some("（本轮包含图片上下文；若该模型不支持图片输入，请在模型档案中关闭「支持视觉」后重试）")`；
  - 其它错误 → `None`。
  在 `src/llm/mod.rs` 的 `pub use vision::{…}` 列表里导出该函数。`src/app.rs` 在后台任务里记录 `let sent_image = image_url.is_some();`，对 `send_stream_with_image` 的 `Err(error)` 做 `map_err`：提示存在时返回 `format!("{error}{hint}")`，否则原样返回（`finish_chat` 与 UI 不改语义）。
- **测试更新（由 lead 完成）**：`tests/llm_stream_test.rs::sse_accumulator_reports_malformed_chunk` 中 `data: {"choices":[]}` 的 `expect_err("空 choices 应报错")` 改为断言该帧被忽略（`expect` 成功、回调未收到增量、随后 `finish()` 仍报「流式响应为空」）；其余断言不变。CC 不得修改既有测试文件。

### 3.29 脸型五官（v0.2.5）

- **引擎模块**（`src/engine/face_shape.rs`，纯函数、无 GPUI 依赖）：
  - 常量（可选，命名可自定）：`pub const MAX_FACE_SHAPE: f32 = 1.0`
  - `pub struct FaceShape { pub slim_face: f32, pub big_eyes: f32, pub slim_nose: f32, pub chin: f32 }`（derive `Debug, Clone, Copy, PartialEq, Default`），`FaceShape::is_identity(&self) -> bool`（四参数均为 0.0）
  - `pub fn validate_face_shape(shape: &FaceShape) -> Result<(), String>`：非有限 →「脸型参数必须是有限数值」；`slim_face`/`big_eyes`/`slim_nose` 不在 [0, 1] →「瘦脸强度/大眼强度/瘦鼻强度 {v} 超出允许范围 [0, 1]」；`chin` 不在 [-1, 1] →「下巴 {v} 超出允许范围 [-1, 1]」
  - `pub fn apply_face_shape(image: &RgbaImage, shape: &FaceShape, faces: &[Face]) -> RgbaImage`：按 §2.31 位移场公式实现（可拆私有辅助函数）；恒等、无人脸、零尺寸时返回 `image.clone()`；RGBA 四通道双线性重采样、坐标钳制、四舍五入回 u8；尺寸不变
  - `src/engine/mod.rs` 注册 `pub mod face_shape;` 并 `pub use face_shape::{FaceShape, apply_face_shape, validate_face_shape};`
- **参数与会话**：`EditParams` 增加 `face_shape: FaceShape`（默认）；`EditSession::set_face_shape(&mut self, shape: FaceShape) -> Result<(), String>`（先 `validate_face_shape`，值相同返回 `Ok(())` 不记历史，变化时 `record_change` 后写入）；`render()` 在 `apply_beauty` 之后、`apply_cutout` 之前：若 `!self.params.face_shape.is_identity()`，调用 `crate::engine::face::detect_faces(&rendered.pixels)`，成功且 `faces` 非空时 `rendered.pixels = apply_face_shape(&rendered.pixels, &self.params.face_shape, &faces)`；检测返回 `Err` 或空列表时保持原样（不报错）；`history::describe_change` 在「美颜」之后增加 `if before.face_shape != after.face_shape { parts.push("脸型".to_string()); }`。
- **MCP 工具**：`src/mcp/tools.rs` 增加 `TOOL_ADJUST_FACE_SHAPE = "adjust_face_shape"` 与 `AdjustFaceShapeParams { slim_face: f32, big_eyes: f32, slim_nose: f32, chin: f32 }`（四字段必填），`TOOL_NAMES` 扩为 19 个（追加在末尾，即 `adjust_beauty` 之后）；`tool_definitions` 增加 `adjust_face_shape` 中文描述（瘦脸/大眼/瘦鼻 0–1、下巴 -1–1）；`src/mcp/executor.rs`：`execute_tool` 分发 `TOOL_ADJUST_FACE_SHAPE => execute_adjust_face_shape`（`parse_params(TOOL_ADJUST_FACE_SHAPE, …)` → 未打开图片返回 NO_IMAGE_ERROR → `set_face_shape` 失败返回 `error_result(format!("脸型调整失败：{error}"))` → 成功返回 `before_after(before, after)`）；`params_json` 增加 `"face_shape": {"slim_face":…,"big_eyes":…,"slim_nose":…,"chin":…}`。
- **系统提示**：`src/llm/controller.rs` 的 `SYSTEM_PROMPT` 在 `adjust_beauty` 一句之后追加 `adjust_face_shape` 一句（瘦脸/大眼/瘦鼻 0–1、下巴 -1–1）。
- **界面**（`src/ui/face_shape_bar.rs`，新文件）：
  - 常量：`pub const FACE_TRACK_WIDTH: f32 = 28.0`、`pub const FACE_VALUE_WIDTH: f32 = 36.0`、`pub const FACE_BAR_HEIGHT: f32 = 112.0`；私有 `GROUP_LABEL_WIDTH = 28.0`、滑块几何同上。
  - 纯函数：`fraction_from_unit(f32) -> f32`（clamp 0..1）、`unit_from_fraction(f32) -> f32`（`(clamp*20).round()/20`）、`fraction_from_chin(f32) -> f32`（`((v+1)/2).clamp`）、`chin_from_fraction(f32) -> f32`（`((clamp*2-1)*20).round()/20`）、`format_unit(f32) -> String`（`{:.2}`）、`format_chin(f32) -> String`（`0.00` / `{:+.2}`，`abs < 0.005` 视为 0.00）、`unit_at_position(Bounds<Pixels>, Pixels) -> f32`、`chin_at_position(Bounds<Pixels>, Pixels) -> f32`。
  - `pub fn render(shape: FaceShape, palette: &'static Theme, slim_bounds: Rc<Cell<Bounds<Pixels>>>, eyes_bounds: Rc<Cell<Bounds<Pixels>>>, nose_bounds: Rc<Cell<Bounds<Pixels>>>, chin_bounds: Rc<Cell<Bounds<Pixels>>>, cx: &mut Context<App>) -> impl IntoElement + use<>`：三行（第 1 行瘦脸/大眼，第 2 行瘦鼻/下巴，第 3 行重置），ids `face-slim-slider`/`face-slim-value`、`face-eyes-slider`/`face-eyes-value`、`face-nose-slider`/`face-nose-value`、`face-chin-slider`/`face-chin-value`、`face-reset`；滑块只注册 `on_mouse_down`（`App::on_face_slim_slider_mouse_down` 等），点击语义 `cx.listener` 与美颜栏一致。
- **调整栏**（`src/ui/adjust_bar.rs`）：`AdjustTab` 增加 `Face`；页签在第 10 个「美颜」后追加 `tab_button("adjust-tab-face", "脸型", …)`；`tab_button` 内边距由 `px_0p5()` 改为 `px_0()`；`bar_height` 匹配 `AdjustTab::Face => face_shape_bar::FACE_BAR_HEIGHT`；`render` 签名追加 `face_shape: FaceShape` 与 `face_slim_slider_bounds`、`face_eyes_slider_bounds`、`face_nose_slider_bounds`、`face_chin_slider_bounds` 四个 `Rc<Cell<Bounds<Pixels>>>`（放在 `beauty` 参数组之后、`palette` 之前，须与 `app.rs` 调用顺序一致）；`AdjustTab::Face` 分支调用 `face_shape_bar::render`。
- **App**（`src/app.rs`）：字段 `face_slim_slider_bounds`/`face_slim_dragging`、`face_eyes_slider_bounds`/`face_eyes_dragging`、`face_nose_slider_bounds`/`face_nose_dragging`、`face_chin_slider_bounds`/`face_chin_dragging`；初始化 `Rc::new(Cell::new(Bounds::default()))` 与 `false`；`finish_open` 与另一处重置 dragging 的代码块中复位这四个 dragging；方法 `set_face_shape(FaceShape, cx)`（锁会话→值相同 return→`set_face_shape`→render 写共享 image、`document_revision+1`、`cx.notify`；失败 status「脸型设置失败：{error}」）、`reset_face_shape(cx)`（四滑块 dragging 置 false；参数非默认时 `set_face_shape(FaceShape::default())`；成功 status「已重置脸型」）、`on_face_{slim,eyes,nose,chin}_slider_mouse_down/mouse_move/mouse_up`（参考 `on_beauty_*`：按下置 dragging 与 `begin_session_interaction`，移动 `!event.dragging()` 时置 false 并 `end_session_interaction`，松开同理；更新参数时 `..current.face_shape` 保留其它字段）；根元素注册这四个 mouse_move 与 mouse_up；`adjust_bar::render` 调用追加 `params.face_shape` 与四个 bounds。
- **测试更新（由 lead 完成）**：`tests/mcp_tools_test.rs` 的 `EXPECTED_TOOLS` 扩为 19 个并在末尾加 `"adjust_face_shape"`；`tests/mcp_preview_test.rs` 两处 `18` 改为 `19` 并加 `assert!(TOOL_NAMES.contains(&"adjust_face_shape"))`；`tests/mcp_erase_test.rs:85`、`tests/mcp_tone_test.rs:89`、`tests/mcp_region_test.rs:90` 的 `TOOL_NAMES.len(), 18` 改为 `19`；`tests/mcp_face_test.rs:72` 的 `18` 改为 `19`、`:73` 的 `TOOL_NAMES.len() - 2` 改为 `TOOL_NAMES.len() - 3`；`tests/mcp_beauty_test.rs:89-91` 改为 `len 19`、`len()-1 == "adjust_face_shape"`、`len()-2 == "adjust_beauty"`、`len()-3 == "detect_faces"`；CC 不得修改既有测试文件。

### 4.21 脸型页签交互（v0.2.5）

- **页签**：位于第 11 位（id `adjust-tab-face`，文案「脸型」），所有页签按钮内边距 `px_0()`（0px）；最小窗口宽度预算：页签 `10×30 + 44 + 10×4 = 384`，内容 `2×(28 + 4 + 28 + 4 + 36) + 8 = 208`，总宽 `32 + 384 + 12 + 208 = 636 ≤ 644`。
- **三行布局（112px）**：第 1 行瘦脸与大眼；第 2 行瘦鼻与下巴；第 3 行「重置」按钮（`face-reset`，文案「重置」）。每组「标签 + 滑块 + 数值」宽 100px，两列间距 8px；滑块轨道 28px、数值宽 36px。
- **拖动**：四个滑块按下设置 dragging 并 `begin_session_interaction`，移动更新对应参数（`..current.face_shape` 保留其它字段）；松开或 `!event.dragging()` 时 `end_session_interaction`；历史合并规则同其它滑块。
- **按钮**：重置归零并记一条历史，状态提示「已重置脸型」。

### 3.30 界面与交互梳理（v0.2.6）

- **保存辅助模块**（`src/ui/save.rs`，新文件，纯函数）：
  - `pub fn suggested_save_name(original_name: &str) -> String`：按 §2.32 规则取主干并返回 `{stem}-edited.png`（`photo.jpg` → `photo-edited.png`、`photo` → `photo-edited.png`、`a.b.png` → `a.b-edited.png`、`.hidden` → `.hidden-edited.png`）
  - `pub fn save_dialog_defaults(original_path: Option<&std::path::Path>, fallback_dir: &std::path::Path) -> (std::path::PathBuf, String)`：目录 = 原图父目录（非空）否则 `fallback_dir`；名称 = `suggested_save_name(原图文件名或 "image")`
- **引擎保存函数**（`src/engine/image.rs`）：新增 `pub fn save_rgba(image: &image::RgbaImage, path: &std::path::Path) -> Result<(), String>`：扩展名 `jpg`/`jpeg`（忽略大小写）时转 `to_rgb8()` 保存，其它扩展名按 RGBA 保存；错误消息「保存图片失败：{error}」；`src/engine/mod.rs` 导出 `save_rgba`；`src/mcp/executor.rs` 的 `save_rendered_image` 改调 `crate::engine::save_rgba`（保持既有 MCP 保存行为与错误文案）。
- **左侧分类栏模块**（`src/ui/sidebar.rs`，新文件）：
  - 常量：`pub const SIDEBAR_RAIL_WIDTH: f32 = 68.0`、`pub const SIDEBAR_PANEL_WIDTH: f32 = 340.0`
  - `pub enum SidebarCategory { Basic, Color, Detail, Portrait, Region, Repair, Crop }`（derive `Debug, Clone, Copy, PartialEq, Eq`）；`SidebarCategory::ALL: [SidebarCategory; 7]`
  - `id(&self) -> &'static str`（basic/color/detail/portrait/region/repair/crop）、`label(&self) -> &'static str`（基础/调色/细节/人像/区域/修复/裁剪）、`tabs(self) -> &'static [AdjustTab]`（Basic → `[AdjustTab::Exposure, AdjustTab::WhiteBalance, AdjustTab::Tone]`；Color → `[Filter, Levels, Curve]`；Detail → `[Detail]`；Portrait → `[Cutout, Beauty, Face]`；Region/Repair/Crop → `&[]`）、`default_tab(self) -> Option<AdjustTab>`
  - `pub fn category_for_tab(tab: AdjustTab) -> SidebarCategory`（Exposure/WhiteBalance/Tone→Basic；Filter/Levels/Curve→Color；Detail→Detail；Cutout/Beauty/Face→Portrait；Region→Region）
  - `pub fn category_button_id(category: SidebarCategory) -> String`：`sidebar-cat-{id}`
  - `pub fn render_rail(active: SidebarCategory, palette: &'static Theme, cx: &mut Context<App>) -> impl IntoElement`：垂直 7 个类别按钮（宽 68、高 60、图标 20px 内联 SVG + 文字 `text_xs`），选中项 `surface` 背景、`accent` 图标/文字与左侧 2px 指示条；点击调 `App::select_sidebar_category(category, cx)`
  - `pub fn panel(content: impl IntoElement, palette: &'static Theme) -> impl IntoElement`：宽 340、全高、`bg(palette.panel)`、`border_r_1`、`p_3`、`flex_col`、`gap_2`、`overflow_hidden`
- **标题栏**（`src/ui/title_bar.rs`）：`pub fn render(title: &str, palette: &'static Theme, is_maximized: bool, has_image: bool, can_undo: bool, can_redo: bool, cx: &mut Context<App>) -> impl IntoElement`；左组 = `app_icon::render(18)` + 标题（`min_w(0)` 截断）+ `titlebar-undo`（历史按钮样式 32×32 图标按钮，内联 SVG 左弯箭头，`can_undo=false` 时 opacity 0.4 不绑点击）+ `titlebar-redo`（右弯箭头，`can_redo` 同理）；中间 drag 区；右组 = `titlebar-open`（图标按钮）、`titlebar-save`（图标按钮，仅 `has_image` 时渲染，点击 `App::save_image_dialog(cx)`）、`titlebar-settings`（图标按钮）、窗口三按钮保持不变（`window-minimize`/`window-maximize`/`window-close`）。按钮 32×32、`rounded_md`、hover `surface`（或 `accent`）。
- **App 状态与行为**（`src/app.rs`）：
  - 删除 `history_open` 字段与 `toggle_history`/`close_history`/`jump_to_history`、history 面板渲染与 Esc 里的 history 分支；删除顶部 `toolbar::render` 调用与 `history_panel` 导入；`src/ui/history_panel.rs` 删除（`src/ui/mod.rs` 移除 `pub mod history_panel;`）；引擎 `EditSession::history_entries/history_index/jump_to` 保留。
  - 新增字段 `sidebar_category: SidebarCategory`（默认 `SidebarCategory::Basic`）；方法 `select_sidebar_category(category, cx)`：`Crop` → `enter_crop_mode`（并把 `sidebar_category = Crop`）；`Repair` → `enter_erase_mode`；`Region` → `enter_region_mode`；其它 → 退出三种模式（`exit_crop_mode`/`cancel_erase`/`exit_region_mode`）并设置 `sidebar_category = category`，若当前 `adjust_tab` 不在 `category.tabs()` 则设为 `category.default_tab()`（若有）。
  - 退出裁剪/擦除/区域模式时把 `sidebar_category` 复位到 `Basic`（或保持上次普通类别；约束：退出模式后左栏不得停留在 Crop/Repair/Region 高亮且面板有内容——复位到 `Basic` 最简单，且 `adjust_tab` 保持/设为该类别默认）。进入模式时 `sidebar_category` 同步为对应类别。
  - `save_image_dialog(cx)` 与 `on_save_image(cx)`：无图置状态「尚未打开图片」并返回（不弹框）；有图调用 `save_dialog_defaults` 得到 (dir, name)，`window.prompt_for_new_path(&dir, Some(&name))`，取消静默；后台线程 `session.render()` + `save_rgba`；成功状态栏「已保存到 {path}」，失败「保存失败：{error}」；不改变原图与文档 path/name；完成后 `cx.notify()`。
  - `src/main.rs`：`bind_keys` 增加 `KeyBinding::new("ctrl-s", SaveImage, None)` 与 `KeyBinding::new("cmd-s", SaveImage, None)`；`actions!(rustps, [OpenImage, SaveImage, Undo, Redo])`；根元素 `.on_action(cx.listener(Self::on_save_image))`。
  - 布局（render）：`root = div().flex().flex_col().child(title_bar)`（若 document 有图 → body 行：`sidebar::render_rail` + `sidebar::panel(panel_content, palette)` + 预览列（画布；不再渲染 adjust_bar）+ 聊天面板）→ status_bar →（覆盖层 settings）；无图时 body 仅预览列占位 + 聊天面板（无左栏）。
- **面板内容**（`src/ui/adjust_bar.rs` 复用 + `src/ui/toolbar.rs` 改造）：
  - `adjust_bar`：保留 `AdjustTab` 与全部纯函数/常量、各页签控件；`render` 改为供左栏面板使用的竖向布局函数（例如 `pub fn render_panel(category: SidebarCategory, tab: AdjustTab, …同现有参数…, palette, 各 bounds, cx) -> impl IntoElement`）：顶部渲染 `category.tabs()` 中的子页签按钮（沿用 id `adjust-tab-*`、点击 `App::set_adjust_tab`），下方渲染 `tab` 对应控件；控件在 340 宽内完整显示（曝光行 `SLIDER_WIDTH`/`TRACK_WIDTH` 可缩小到适配面板，如滑块宽 180、数值宽 60）。`ADJUST_BAR_HEIGHT`/`LEVELS_BAR_HEIGHT` 等常量保持不变（既有测试依赖）。
  - `toolbar`：保留 `angle_from_fraction`/`fraction_from_angle`/`format_angle` 三个纯函数（既有 `tests/ui_toolbar_test.rs`）；`ToolbarMode` 合并为 `pub enum ToolbarMode { Normal, Crop { ratio: CropRatio }, Erase, Region }` 或等价；新增/改造出 `pub fn render_panel(mode: ToolbarMode, rotation_degrees: f32, palette: &'static Theme, angle_slider_bounds: Rc<Cell<Bounds<Pixels>>>, cx: &mut Context<App>) -> impl IntoElement`（或拆为 crop_panel/erase_panel/region_panel）在左栏面板内渲染：裁剪 = 旋转按钮+角度滑块+数值+比例按钮+确认/取消+提示；Erase = 提示+确认擦除+取消；Region = 提示+确认区域+取消；按钮 ids 与行为保持不变（`toolbar-rotate-ccw/cw/180`、`toolbar-angle-slider`、`toolbar-ratio-*`、`toolbar-crop-confirm`、`toolbar-crop-cancel`、`toolbar-erase-confirm`、`toolbar-erase-cancel`、`toolbar-region-confirm`、`toolbar-region-cancel`）。App 在左栏面板按 `crop_mode/erase_mode/region_mode` 分支调用；普通类别时调用 `adjust_bar::render_panel`。
  - 区域类别面板：`region_bar::render(layer, index, palette, exposure_bounds, feather_bounds, cx)` + 提示 + 确认区域/取消 + （切换图层等原有控件）；当 `region_mode` 为 false 但 `sidebar_category == Region` 时也必须正常显示（进入 Region 类别即进入区域模式，因此两者一致）。
- **测试**：新增 `tests/ui_sidebar_test.rs`（5 个）与 `tests/save_helpers_test.rs`（3 个）；lead 预删 `tests/ui_history_panel_test.rs`（2 个，历史面板移除）。CC 不得修改其它既有测试。

### 4.22 左侧分类栏与面板交互（v0.2.6）

- **总体布局**：窗口自上而下 = 标题栏（40px）→ body 行（左栏 + 预览列 + 聊天面板 380px）→ 状态栏；不再有顶部工具条与底部调整栏。左栏 = 图标轨道（68px）+ 类别面板（340px），仅打开图片后显示；最小窗口 1024 下预览列 `1024 - 68 - 340 - 380 = 236px`。
- **标题栏**：左组：应用图标（18px）、标题、撤销图标按钮（`titlebar-undo`）、重做图标按钮（`titlebar-redo`）；右组：打开（`titlebar-open`）、保存（`titlebar-save`，有图时）、设置（`titlebar-settings`）、窗口控制三按钮；按钮 32×32、圆角、hover 高亮；不可用的撤销/重做灰显（opacity 0.4）且不响应点击。
- **分类栏轨道**：7 个类别自上而下 = 基础 / 调色 / 细节 / 人像 / 区域 / 修复 / 裁剪，每项 68×60，内联 SVG 图标 20px + 中文标签 `text_xs`，选中项 accent 高亮 + 左侧指示条；点击类型进入对应面板（裁剪/修复/区域同时进入画布模式，其它类别退出模式）。
- **类别面板**：
  - 基础：子页签 曝光 / 白平衡 / 影调（默认曝光）；调色：滤镜 / 色阶 / 曲线（默认滤镜）；细节：细节（无子页签）；人像：抠图 / 美颜 / 脸型（默认抠图）。子页签保留原 id `adjust-tab-*`。
  - 裁剪：旋转区间（↺ 90°、↻ 90°、180°）、角度滑块与数值、5 个比例按钮（自由/1:1/4:3/16:9/3:2）、确认裁剪/取消、提示「在画布上拖拽选择裁剪区域」。
  - 修复：提示「在画布上拖拽选择要擦除的区域」、确认擦除/取消。
  - 区域：区域图层/形状/曝光/羽化控件、提示「在画布上拖拽选择区域」、确认区域/取消。
  - 控件允许在面板宽度内换行/紧凑排布，但不得溢出 340px；面板内部可滚动或恰好容纳（推荐恰好容纳）。
- **保存**：标题栏保存按钮或 Ctrl/Cmd+S → 另存为对话框（默认目录 = 原图目录、默认名 `{原名主干}-edited.png`）；取消不提示；保存成功状态栏「已保存到 {path}」，失败「保存失败：{error}」；不自动保存、不覆盖原图除非用户选择原路径。
- **撤销/重做**：标题栏撤销/重做图标按钮可点击，不可用时灰显无响应；Ctrl/Cmd+Z、Ctrl/Cmd+Shift+Z、Ctrl/Cmd+Y 保持；历史面板与历史按钮移除，Esc 顺序为 设置 → 裁剪 → 擦除 → 区域。

### 3.31 界面与交互完善（v0.2.7）

- **悬浮提示（`src/ui/tooltip.rs`）**：
  - `pub fn tooltip_label(label: &str, shortcut: Option<&str>) -> String`：`Some` → `{label} ({shortcut})`，`None` → `{label}`。
  - `pub fn shortcut_text(canonical: &str) -> String`：`#[cfg(target_os = "macos")]` 分支把前缀 `Ctrl+` 换成 `⌘`，其它平台原样返回（纯函数，平台由编译期决定）。
  - `pub struct AppTooltip { text: SharedString, palette: &'static Theme }` 实现 `gpui::Render`（`div().absolute().px_2().py_1().rounded_md().bg(palette.panel).border_1().border_color(palette.border).text_xs().text_color(palette.text).child(text)` + 阴影）；`pub fn build_tooltip(text: impl Into<SharedString>, palette: &'static Theme) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static`（内部 `cx.new(|_| AppTooltip { .. }).into()`）。
  - 使用方式：`div().id(...).tooltip(build_tooltip(tooltip_label("撤销", Some(shortcut_text("Ctrl+Z"))), palette))`；`title_bar::icon_button`/`control_button` 增加 `tooltip: &str` 参数（或 `Option<&str>`），`sidebar::category_button` 同样挂 tooltip；快捷键文案常量集中在 tooltip.rs：`pub const SHORTCUT_UNDO/REDO/OPEN/SAVE: &str = "Ctrl+Z"/"Ctrl+Y"/"Ctrl+O"/"Ctrl+S"`。
- **布局列宽（`src/ui/layout.rs`，脚手架已建并注册）**：
  - 常量 `MIN_WINDOW_WIDTH: f32 = 1024.0`、`CHAT_PANEL_WIDTH: f32 = 380.0`、`CHAT_PANEL_REEXPAND_WIDTH: f32 = 300.0`、`CHAT_PANEL_MIN_WIDTH: f32 = 260.0`；侧栏两个宽度继续由 `sidebar.rs` 导出（`SIDEBAR_RAIL_WIDTH = 68.0`、`SIDEBAR_PANEL_WIDTH = 340.0` 不变，保证 `tests/ui_sidebar_test.rs` 的 `remaining == 236` 断言继续成立），`chat::render` 的面板宽度改用 `layout::CHAT_PANEL_WIDTH`。
  - 纯函数 `sidebar_rail_width(sidebar_collapsed: bool) -> f32`、`sidebar_panel_width(sidebar_collapsed: bool) -> f32`、`left_column_width(sidebar_collapsed: bool) -> f32`、`chat_panel_width(chat_collapsed: bool) -> f32`、`total_width(sidebar_collapsed: bool, chat_collapsed: bool) -> f32`、`min_preview_width(sidebar_collapsed: bool, chat_collapsed: bool) -> f32`（`.max(0.0)`）、`clamp_chat_width(width: f32) -> f32`（非有限 → `CHAT_PANEL_MIN_WIDTH`，否则 `.max(CHAT_PANEL_MIN_WIDTH)`）。
  - App 字段 `sidebar_collapsed`/`chat_collapsed`（默认 `false`），方法 `toggle_sidebar(cx)`/`toggle_chat(cx)`（`toggle_chat` 收折时先提交/丢弃数值编辑态）；`render` 中按状态跳过 `sidebar::render_rail` + `panel_content` 与 `chat::render`（收折列宽度归零、整列不渲染）；标题栏左组新增 `titlebar-toggle-sidebar`、`titlebar-toggle-chat` 两个 `icon_button`（内联 SVG：面板左列/右列图标；无快捷键，tooltip 文案随状态在「收起工具栏 / 展开工具栏」「收起 AI 助手 / 展开 AI 助手」之间切换）。
- **单列面板行（`src/ui/control_row.rs`）**：
  - 常量：`PANEL_INNER_WIDTH: f32 = 316.0`、`ROW_LABEL_WIDTH: f32 = 56.0`、`ROW_VALUE_WIDTH: f32 = 56.0`、`ROW_GAP: f32 = 8.0`、`ROW_TRACK_WIDTH: f32 = PANEL_INNER_WIDTH - ROW_LABEL_WIDTH - ROW_VALUE_WIDTH - 2.0 * ROW_GAP`（=188.0）、`ROW_HEIGHT: f32 = 32.0`、`BUTTON_ROW_HEIGHT: f32 = 30.0`。
  - `pub fn row_total_width() -> f32`（= `PANEL_INNER_WIDTH`）、`pub fn panel_height(rows: usize) -> f32`（`rows * ROW_HEIGHT + (rows-1) * ROW_GAP`，`rows=0` → `0.0`）。
  - `pub fn fraction_in_bounds(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32`：`width <= 0` → `0.0`，否则 `((mouse_x - origin.x) / width).clamp(0.0, 1.0)`。
  - `pub fn parse_number(text: &str, min: f32, max: f32, step: f32) -> Option<f32>`：`trim` → `text.parse::<f32>()`（拒绝空、`NaN`、`is_infinite`）→ `clamp(min, max)` → `step > 0` 且有限时 `(v / step).round() * step` 并再次 `clamp`。
  - `pub enum ValueField { Exposure, Temperature, Tint, LevelsBlack, LevelsWhite, LevelsGamma, CurveShadows, CurveMidtones, CurveHighlights, DetailSharpen, DetailDenoise, CutoutTolerance, CutoutFeather, ToneShadows, ToneHighlights, RegionExposure, RegionFeather, BeautySmooth, BeautyWhiten, BeautyTone, BeautyBlemish, FaceSlim, FaceEyes, FaceNose, FaceChin }`（derive Debug, Clone, Copy, PartialEq, Eq）+ `pub fn id(self) -> &'static str`（kebab-case）+ `pub fn label(self) -> &'static str`（中文标签）+ `pub fn value_range(self) -> (f32, f32, f32)`（min, max, step，取自各引擎常量）。
  - `pub fn number_input_text(field: ValueField, value: f32) -> String`：按 `value_range(field)` 的步进决定小数位（`step >= 1.0` → 0 位、`step >= 0.1` → 1 位、否则 2 位），非有限值返回空串；供输入框预填（单位与正号剥离）。
  - `pub const VALUE_INPUT_ID: &str = "value-edit-input"`、`pub fn parse_number(text: &str, min: f32, max: f32, step: f32) -> Option<f32>`（`min > max` 或界值非有限 → `None`；量化后再次 `clamp(min, max)`）。
  - 组件：`pub fn slider_row(id: &'static str, field: ValueField, label: &str, fraction: f32, display: String, editing: bool, palette, bounds: Rc<Cell<Bounds<Pixels>>>, cx, on_mouse_down, on_begin_edit) -> impl IntoElement`（一行 = 标签 + 轨道（`w_FULL flex_1 min_w_0`，铺满 bounds，不再固定轨道宽居中）+ 数值/输入框）与 `pub fn button_row(children) -> impl IntoElement`（独立整行 `flex_row gap_2`）。
  - 各 bar（`adjust_bar` 曝光、`white_balance_bar`、`levels_bar`、`curve_bar`、`detail_bar`、`cutout_bar`、`tone_bar`、`region_bar`、`beauty_bar`、`face_shape_bar`）改为返回**纵向多行**容器：每行一个参数（`slider_row`），按钮独立行；删除 `*_TRACK_WIDTH`/`*_VALUE_WIDTH`/`*_BAR_HEIGHT` 常量与私有 `SLIDER_WIDTH`/`TRACK_WIDTH`/`PANEL_VALUE_WIDTH`；命中换算统一 `control_row::fraction_in_bounds`；映射/格式化纯函数（`fraction_from_*`/`*_from_fraction`/`format_*`）签名与行为保持不变。
  - `adjust_bar::render_panel` 的 `scrollable_row` 容器与 `ADJUST_BAR_HEIGHT`/`LEVELS_BAR_HEIGHT`/`CURVE_BAR_HEIGHT`/`CUTOUT_BAR_HEIGHT`/`TONE_BAR_HEIGHT`/`REGION_BAR_HEIGHT` 常量移除，面板高度由内容决定（`flex_1 + overflow_y_scroll`，id `adjust-panel-scroll`）。
- **数值编辑态（`src/app.rs`）**：字段 `value_edit_field: Option<ValueField>`、`value_edit_input: Entity<TextInput>`（id `value-edit-input`，`on_enter` → `commit_value_edit`）；方法 `begin_value_edit(field, cx)`（先提交上一个编辑态，预填 `number_input_text(当前值)` 并全选聚焦）、`commit_value_edit(cx)`（按 `value_edit_field` 分派：`parse_number` 成功 → 对应 `set_*`（与滑块等值一致，进撤销历史）；失败 → `status_message = Some("请输入 {min}–{max} 之间的数值")`，清除编辑态）、`cancel_value_edit(cx)`（清除编辑态不提交）；`set_adjust_tab`/`select_sidebar_category`/`on_key_down` 的 Escape 分支先处理编辑态；根 `on_mouse_down(Left)` 里在输入框外点击时提交。
- **会话检查点（`src/engine/session.rs`）**：
  - `#[derive(Debug, Clone)] pub struct EditCheckpoint { params: EditParams, history: EditHistory, interaction_before: Option<EditParams> }`（`EditHistory` 已 derive Clone）。
  - `pub fn checkpoint(&self) -> EditCheckpoint`、`pub fn restore_checkpoint(&mut self, checkpoint: EditCheckpoint)`（整体替换 params/history/interaction_before，随后 `sync_preview_from_session` 由 App 负责）；`engine/mod.rs` 导出 `EditCheckpoint`。
- **对话撤回（`src/ui/chat.rs` + `src/app.rs`）**：
  - `ChatState::retract_at(&mut self, index: usize) -> Option<String>`：`index` 处必须是 `ChatRole::User`，否则 `None`；否则截断 `messages[..index]` 并返回该条文本。
  - `ChatState::remove_through(&mut self, index: usize) -> Option<ChatMessage>`（供复制/内部使用，可选实现）。
  - App 字段 `turn_checkpoints: Vec<(usize, EditCheckpoint)>`（键为该条用户消息在 `chat.messages` 中的下标）；`send_chat` 在 `push_user` **之前** `let index = self.chat.messages.len();` 并记录 `self.session.lock().checkpoint()`；`open_image`/`load_session_into_chat` 清空 `turn_checkpoints`；`retract_turn(index, cx)`：取出并丢弃 `>= index` 的记录、`restore_checkpoint`、`chat.retract_at(index)`、`write_chat_to_current_session` + 保存、`chat_controller.set_history(llm_history_from_session(...))`（**必须**用截断后的会话记录重建模型历史，不能只按下标删 `controller.history`：那里还混有工具调用/工具结果消息，且摘要压缩可能已改写早期条目）、`sync_preview_from_session()`、状态栏「已撤回该轮对话与相关修改」。
  - `turn_checkpoints` 上限 `MAX_TURN_CHECKPOINTS = 16`（超过时丢弃最旧记录）；无对应快照时只截断对话与历史，不改图片。
- **聊天面板渲染（`src/ui/chat.rs`）**：
  - 新签名 `pub fn render(chat: &ChatState, chat_input: &Entity<TextInput>, model_settings: &ModelSettings, model_menu_open: bool, scroll: &ScrollHandle, steps_open: &HashSet<usize>, palette: &'static Theme, cx: &mut Context<App>) -> impl IntoElement + use<>`（`role_label` 移除，不再显示角色名）。
  - 容器：面板宽度常量 `CHAT_PANEL_WIDTH`（layout.rs）；消息区 `div().id("chat-messages").flex().flex_col().flex_1().min_h(px(0.0)).gap_2().overflow_y_scroll().track_scroll(scroll)`。
  - 用户消息：外层 `flex_row justify_end`，气泡 `max_w(92%) rounded_lg px_3 py_2 bg(accent.opacity(0.18))`；AI 消息：`flex_row`（左对齐）气泡 `bg(surface)`；系统消息：居中 `text_xs`（错误 `danger`）。
  - 复制按钮：每条消息气泡角 `div().id(format!("chat-copy-{index}"))`（hover 可见），点击 `cx.write_to_clipboard(ClipboardItem::new_string(message.content.clone()))` + 状态栏「已复制消息内容」。
  - 步骤折叠：AI 消息正文上方，`steps` 非空时渲染 `div().id(format!("chat-steps-{index}"))` 摘要行 `pub fn steps_summary_line(steps: &[ExecutedStep]) -> String`（`{n} 步 · {第一个 tool}` ，n>1 时后缀 ` 等`）；`steps_open.contains(&index)` 时逐行渲染 `step.summary()`。
  - 推理折叠：`pub fn brief_preview(text: &str, max_chars: usize) -> String`（连续空白（含 `\r\n\t`）压成单个空格后 `trim`，`chars().count() > max_chars` 时取前 `max_chars` 个字符 + `…`；`max_chars == 0` 返回空串）；AI 消息有 `reasoning` 时在正文上方渲染 `chat-reasoning-{index}` 行（未展开显示 `brief_preview(reasoning, 40)` 前缀「思考：」，展开显示全文）。
  - 撤回按钮：`ChatRole::User` 消息右侧 `div().id(format!("chat-retract-{index}"))`，`chat.is_busy` 时不渲染；点击 `App::retract_turn(index, cx)`。
  - 输入区不变（`chat-input` + `chat-send`/`chat-cancel` + 头部 `chat-model-button`）。
- **模型请求上限（`src/settings.rs` + `src/llm/controller.rs`）**：
  - `src/settings.rs`：`pub const DEFAULT_MAX_MODEL_REQUESTS: usize = 8`、`pub const MIN_MAX_MODEL_REQUESTS: usize = 1`、`pub const MAX_MAX_MODEL_REQUESTS: usize = 100`；`pub fn clamp_max_model_requests(value: usize) -> usize`（越界钳制，`0` → `MIN`）；`pub fn load_max_model_requests_from(path: &Path) -> usize`（读顶层 `max_model_requests`，非整数/越界/缺失 → `DEFAULT`）、`pub fn load_max_model_requests() -> usize`、`pub fn save_max_model_requests_to(path: &Path, value: usize) -> io::Result<()>`（`read_json_object` + `insert("max_model_requests", json!(clamp))`，保留其它键）、`pub fn save_max_model_requests(value: usize) -> io::Result<()>`。
  - `src/llm/controller.rs`：保留 `pub const MAX_MODEL_REQUESTS: usize = 8`（既有断言）；`ChatController` 新增字段 `max_requests: usize`（`new` 取 `MAX_MODEL_REQUESTS`）、`pub fn set_max_requests(&mut self, value: usize)`（经 `clamp_max_model_requests`）、`pub fn get_max_requests(&self) -> usize`；工具循环与上限判定改用 `self.max_requests`；`LIMIT_MESSAGE` 改为 `pub fn limit_message(limit: usize) -> String` = `达到工具调用上限（每次用户消息最多 {limit} 次模型请求），已停止继续调用工具。`（仍包含子串「达到工具调用上限」）。
  - App：构造控制器后 `set_max_requests(load_max_model_requests())`；`ai_max_requests_input: Entity<TextInput>`（设置页 id `ai-max-requests-input`，标签「单次消息模型请求上限」，说明「范围 1–100，默认 8」）；`save_ai_settings` 解析该输入（`usize`、`1..=100`，非法 → 状态栏「模型请求上限需为 1–100 的整数」并中止保存）→ `save_max_model_requests` + `controller.set_max_requests`。
- **流式推理内容（`src/llm/client.rs` + `src/llm/controller.rs`）**：
  - `ChatResponse` 新增 `pub reasoning: Option<String>`（`Default` 为 `None`；`text()` 保持 `None`，新增 `pub fn with_reasoning(content: impl Into<String>, reasoning: impl Into<String>) -> Self`）。
  - `SseAccumulator` 新增 `reasoning: String`：`push_line` 解析 `choices[0].delta.reasoning_content`（字符串非空则累积并通过新增回调上报）与兼容字段 `delta.reasoning`；`finish()` 时非空则 `Some(reasoning)`。为不破坏既有 `push_line(line, on_delta)` 签名，新增 `pub fn push_line_with_reasoning(&mut self, line: &str, on_delta: &mut dyn FnMut(&str), on_reasoning: &mut dyn FnMut(&str)) -> Result<(), String>`，`push_line` 改为委托它（`on_reasoning` 空实现）。
  - `parse_chat_response(body)` 解析 `choices[0].message.reasoning_content` / `message.reasoning` → `ChatResponse.reasoning`。
  - `ChatModel` 新增带默认实现的方法：`fn complete_stream_with_reasoning(&self, config: &LlmConfig, messages: &[ChatMessage], tools: &[Value], on_delta: &mut dyn FnMut(&str), on_reasoning: &mut dyn FnMut(&str), should_cancel: &dyn Fn() -> bool) -> Result<ChatResponse, String> { self.complete_stream(config, messages, tools, on_delta, should_cancel) }`（既有 `ChatModel` 实现与测试 Fake 不需改动）；`OpenAiClient` 重写该方法走 `chat_completion_stream_with_reasoning`（`chat_completion_stream` 保留并委托）。
  - `ChatController` 新增 `pub fn send_stream_with_image_events(&mut self, user_text: &str, image_url: Option<&str>, on_delta: &mut dyn FnMut(&str), on_reasoning: &mut dyn FnMut(&str), should_cancel: &dyn Fn() -> bool) -> Result<String, String>`（实现原循环，改用 `complete_stream_with_reasoning` 与 `self.max_requests`）；`send_stream_with_image`/`send_stream` 保留原签名并委托（`on_reasoning` 空）；助手消息历史写入时把 `reasoning` 保留在 UI 侧（模型上下文仍只存 content，避免污染后续请求）。
  - `src/ui/chat.rs`：`ChatMessage` 新增 `pub reasoning: Option<String>`；`ChatState` 新增 `pub streaming_reasoning: String`、`pub fn append_reasoning(&mut self, delta: &str)`、`pub fn take_reasoning(&mut self) -> String`、`pub fn push_assistant_with_reasoning(&mut self, text: impl Into<String>, steps: Vec<ExecutedStep>, reasoning: Option<String>)`（`push_assistant` 保留、等价 `reasoning: None`，既有测试不变）；`src/chat_sessions.rs` 的 `session_messages_from_chat`/`chat_messages_from_session` 忽略 reasoning（`SessionMessage` 不可加字段），推理文本不入持久化会话。
  - `src/app.rs`：`ChatStreamEvent` 新增 `Reasoning(String)` 分支；后台线程 `on_reasoning` 发送该事件；前台 `append_reasoning` + `notify`；`finish_chat` 用 `take_reasoning()` 组装 `Some`（非空）/`None`。
- **文本框鼠标（`src/ui/text_input.rs`）**：
  - 新纯函数 `pub fn word_range_at(text: &str, offset: usize) -> Range<usize>`：`offset` 钳制到 `0..=text.len()` 并落到字符边界；词字符判定 `c.is_alphanumeric() || c == '_'`（Unicode）；从光标向左扩展到词首、向右扩展到词尾；若光标恰在词首且前一个字符不是词字符，则选中其后一个词；空串返回 `0..0`。
  - `TextInput` 新增字段 `menu: Option<TextContextMenu>`（`pub struct TextContextMenu { pub position: Point<Pixels>, pub items: Vec<MenuItem> }`、`pub struct MenuItem { pub id: &'static str, pub label: &'static str, pub shortcut: &'static str, pub enabled: bool }`）与 `pub fn menu_items(masked: bool, has_selection: bool) -> Vec<MenuItem>`（纯函数：`ctx-cut` 剪切 `Ctrl+X`、`ctx-copy` 复制 `Ctrl+C`、`ctx-paste` 粘贴 `Ctrl+V`、`ctx-select-all` 全选 `Ctrl+A`；`masked` 或无选区时剪切/复制 `enabled = false`）。
  - `on_mouse_down`：`MouseButton::Left` 时按 `event.click_count`（gpui 0.3 `MouseDownEvent::click_count`）分派 — `1` 定位光标（`shift` 则 `extend_selection_to`）、`2` `word_range_at` 选词（anchor=起、cursor=止）、`>=3` `select_all`；`MouseButton::Right` 时记录菜单位置（先把光标定位到点击处）、`cx.notify()`、`stop_propagation`。
  - 渲染：`.on_mouse_down(Right, ...)`；菜单存在时 `root.child(deferred(anchored().position(pos).snap_to_window_with_margin(px(8.)).child(menu_view)).priority(20))`，菜单容器 `.id("text-input-context-menu").occlude().absolute().rounded_md().border_1().bg(panel).shadow_lg().py_1()`，每项 `.id(item.id).on_click(...)` 调用与键盘等价的内部方法（`cut_selection` + 写剪贴板、写剪贴板、读剪贴板 + `sanitize_pasted_text` + `insert`、`select_all`），点击后 `menu = None`；`.on_mouse_down_out(cx.listener(|this, _, _, cx| { this.menu = None; cx.notify(); }))` 与 Escape 关闭；左键点击输入框内部其它位置也关闭菜单。
- **设置窗口结构（`src/ui/settings.rs`）**：
  - 弹窗 `settings-dialog`（`w 640 h 520 rounded_lg overflow_hidden flex_row bg panel border shadow_lg`）；左导航 `w 170 bg surface border_r_1`：顶部 52 高标题行（应用图标 18 + 「设置」`text_sm` SEMIBOLD）+ 分类项（36 高、`rounded_md`、hover `panel`、选中 `accent` 边框/背景）`settings-category-appearance`/`settings-category-ai`。
  - 右侧列 `flex_1 min_w_0 flex_col`：**固定标题行** `div().flex().items_center().justify_between().h(px(52.)).px_6().border_b_1().child(分类标题 text_sm SEMIBOLD).child(settings-close 28×28 图标按钮)`（关闭按钮在滚动区之外，永不移出）；下面 `div().id("settings-content").flex_1().min_h(px(0.0)).overflow_y_scroll().px_6().py_5().flex().flex_col().gap_4()` 承载分类内容。
  - AI 分类新增 `ai-max-requests-input`（数值输入）与说明文本；其余控件 id 与行为不变（`ai-profile-*`、`ai-models-fetch`、`ai-model-option-*`、`ai-vision-toggle`、`ai-settings-save`）。
  - `render` 签名增加 `max_requests_input: &Entity<TextInput>` 参数（App 调用处同步）。

### 4.23 交互完善布局（v0.2.7）

- 标题栏（左 → 右）：应用图标 → 标题 → `titlebar-undo` → `titlebar-redo` → `titlebar-toggle-sidebar` → `titlebar-toggle-chat` → 拖拽区 → `titlebar-open` → `titlebar-save` → `titlebar-settings` → 窗口最小化/最大化/关闭；全部图标按钮 32×32、`rounded_md`、hover `surface`、带 tooltip（含快捷键）。
- 左侧栏：收折时整列不渲染；展开时 68 图标轨 + 340 面板；面板内容改为纵向单列（`adjust-panel-scroll` 可垂直滚动），每行一个参数（标签 56 + 滑块 188 + 数值 56），按钮独占一行；数值点击变输入框（回车提交、Esc 取消）。
- 右侧 AI 面板：收折时整列不渲染；展开时 380 宽，自上而下为标题行（「AI 助手」+ 模型按钮）→ 可滚动消息区（用户右、AI 左、系统居中，无角色标签；步骤/思考折叠行；hover 复制按钮；用户消息撤回按钮）→ 输入行 + 发送/停止。
- 设置窗口：左导航（固定）+ 右列（固定 52 标题行含关闭按钮 + 可滚动内容）；文本框支持单击定位、拖选、双击选词、三击全选、右键上下文菜单。
- 最小窗口 1024×768 下：两侧都展开时画布宽 236（同 v0.2.6）；收起任一侧后画布相应扩大（收 AI 面板 → 616；收左栏 → 644；都收 → 1024）。收折列宽度归零，入口在标题栏两个切换按钮。

### 3.32 交互修复、草稿与美颜算法（v0.2.8）

- **主内容行列顺序（`src/ui/layout.rs` + `src/app.rs`）**：
  - `pub fn body_columns(sidebar_collapsed: bool, chat_collapsed: bool) -> Vec<&'static str>`：顺序固定 `sidebar → preview → chat`，未收折的列才包含（`preview` 恒在）。
  - `App::render`：`body`（`flex_row`）依次 `.child(sidebar::render_rail(...))` + `.child(panel_content)`（未收折时）、`.child(preview_column)`、`.child(chat_panel)`（未收折时）；`root.child(body)`；不得把 `chat_panel` 直接加到根（`flex_col`）上。
- **撤回按钮图标（`src/ui/chat.rs`）**：新增内联 SVG `ICON_RETRACT`（12px、`stroke="currentColor"`、描边 1.3、逆时针回退箭头造型）；用户消息右侧按钮改为图标按钮（20×20、`rounded_md`、hover `surface`、`text_muted`、带 `.tooltip(build_tooltip(tooltip, palette))`），不再有文字「撤回」；`chat-retract-{index}` id、tooltip 文案与 `retract_turn` 回调不变。
- **草稿（`src/drafts.rs`）**：
  - 类型与方法见 §2.34 F-FIX-03；`drafts_path_for` 与 sessions 路径同规则（`$XDG_CONFIG_HOME/rustps/drafts.json` 或 `~/.config/rustps/drafts.json`；Windows `%APPDATA%/RustPS/drafts.json`）；`load_from` 反序列化失败回落 `DraftStore::default()`；`save_to` 写 pretty JSON 并创建父目录。
  - 引擎 serde：`EditParams` 与全部子类型加 `#[derive(serde::Serialize, serde::Deserialize)]`（保持 `Copy`；结构体 `#[serde(default)]`；`EditParams` 的 `Default` 手写实现不变）。
  - `EditSession::restore_params(&mut self, params: EditParams) -> Result<(), String>`：逐项校验（`validate_ev`、`validate_white_balance`、`validate_levels`、`validate_curve`、`validate_detail`、`validate_cutout`、`validate_tone`、`validate_region_layer` × 对应尺寸、`validate_beauty`、`validate_face_shape`、`validate_erase_region`；`crop` 校验在旋转后尺寸内），任一项失败原样返回错误字符串且不改状态；成功则 `self.params = params; self.history.clear(); self.interaction_before = None;`。
- **App 草稿（`src/app.rs`）**：字段 `draft_store: DraftStore`、`active_draft_id: Option<String>`、`drafts_open: bool`、私有 `draft_snapshot: Option<(EditParams, usize)>`；方法 `autosave_draft`（触发点 `finish_history_step`、`sync_preview_from_session`、对话轮询 tick、`finish_chat`、`retract_turn`）、`open_draft`、`delete_draft`、`toggle_drafts`；`finish_open` 清空对话（不再读 sessions.json）、重置 `active_draft_id`/`draft_snapshot`；`render` 在 `settings_open` 同层末尾 `if self.drafts_open { root.child(drafts_ui::render(&self.draft_store, palette, cx)) }`。
- **草稿面板（`src/ui/drafts_ui.rs`）**：常量 `DRAFTS_PANEL_WIDTH = 420.0`、`DRAFTS_PANEL_MAX_HEIGHT = 480.0`；纯函数 `draft_item_id`/`draft_delete_id`/`draft_summary`；`render(store, palette, cx)` 结构见 §2.34；标题栏 `titlebar-drafts` 按钮（位于 open 与 save 之间，tooltip「草稿」）。
- **文本框选区（`src/ui/text_input.rs`）**：
  - `TextElement::paint`：`line.paint(...)` 之前调用 `let _ = line.paint_background(bounds.origin, px(LINE_HEIGHT), gpui::TextAlign::Left, None, window, cx);`（gpui 的 `paint` 不画 `TextRun.background_color`，选区 run 的 `background_color = palette.accent.opacity(0.25)` 由 `build_text_runs` 提供）。
  - `TextInput::index_for_point`：去掉 `bounds.localize(&position)?` 的纵坐标限制，改为 `line.closest_index_for_x(position.x - bounds.left())`（保留 `line.text != self.display_text()` 守卫与空值判断）。
  - 拖选越界：`TextElement::paint` 中若 `input.dragging`，用 `window.on_mouse_event` 注册 `MouseMoveEvent`（`input.update(cx, |input, cx| { if input.dragging { if let Some(offset) = input.index_for_point(pos) { input.state.extend_selection_to(offset); cx.notify(); } } })`）与 `MouseUpEvent`（`input.dragging = false; cx.notify()`）监听；元素上补 `.on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))`。
- **美颜算法（`src/engine/beauty.rs`）**：
  - 内部函数：`fn soft_skin_weight(r, g, b) -> f32`（按 §2.34 阈值 + 边缘过渡）、`fn feather_mask(mask: &mut [f32], w: u32, h: u32)`（半径 2 盒式平滑）、`fn bilateral_luma(...)`（空间半径 2、值域 σ 18）、`fn ycbcr(r, g, b) -> (f32, f32, f32)`、`fn rgb_from_ycbcr(y, cb, cr) -> [u8; 3]`；`apply_smooth`/`apply_blemish`/`apply_whiten`/`apply_tone` 改为在 YCbCr 上按软蒙版权重混合；`apply_beauty` 顺序不变（smooth → blemish → whiten → tone）。
  - 边界：`width == 0 || height == 0` 直接返回；单像素图不越界访问；`is_identity()` 原样返回原图克隆。
- **测试契约**：新增 `tests/drafts_test.rs`（10 个：draft_store_upsert_and_get / draft_store_remove / draft_store_sorted_by_updated_desc / draft_next_id_increments / draft_store_save_and_load_roundtrip / draft_store_load_corrupt_returns_default / draft_title_uses_file_stem / draft_params_serde_roundtrip / session_restore_params_applies_and_clears_history / session_restore_params_rejects_invalid）、`tests/ui_drafts_test.rs`（4 个：draft_item_ids_format / draft_summary_formats_message_count / drafts_panel_constants_match_design / layout_body_columns_place_chat_after_preview）；`tests/beauty_engine_test.rs` 8 个与 `tests/session_beauty_test.rs` 已由 lead 预改为性质断言。

### 3.33 脸型变形算法（v0.2.9）

- 重写 `src/engine/face_shape.rs` 的位移场（`FaceShape`/`validate_face_shape`/`apply_face_shape` 签名不变），新增公开纯函数 `pub fn face_warp_displacement(px: f32, py: f32, shape: &FaceShape, faces: &[Face]) -> [f32; 2]` 并在 `src/engine/mod.rs` 导出；`apply_face_shape` 改为逐像素调用该函数做逆映射双线性采样（四通道、钳制、四舍五入回 u8 不变）。
- 公开常量：`EYE_RADIUS_X: f32 = 0.28`、`EYE_RADIUS_Y: f32 = 0.24`、`EYE_AMOUNT: f32 = 0.22`、`NOSE_RADIUS: f32 = 0.30`、`NOSE_AMOUNT: f32 = 0.40`、`SLIM_OFFSET: f32 = 0.10`、`SLIM_RADIUS_X: f32 = 0.40`、`SLIM_RADIUS_Y: f32 = 0.60`、`SLIM_AMOUNT: f32 = 0.05`、`CHIN_PEAK: f32 = 0.92`、`CHIN_END: f32 = 1.15`、`CHIN_AMOUNT: f32 = 0.06`、`CHIN_HALF_WIDTH: f32 = 0.42`（含义见 §2.35）。
- 内部辅助：`fn falloff(v: f32) -> f32`、`fn smoothstep(t: f32) -> f32`、`fn face_displacement(px: f32, py: f32, shape: &FaceShape, face: &Face, out: &mut [f32; 2])`（单脸四特征累加）；眼距 `d <= 1e-3` 时跳过大眼与瘦鼻；脸框 `w <= 0 || h <= 0` 时跳过该脸。
- 单调性约束（由测试验证）：极端组合 `slim_face = big_eyes = slim_nose = 1`、`chin = ±1` 下，对样例脸按 0.5 步长扫描行/列，`x − D.x` 与 `y − D.y` 严格递增（相邻采样点间隔 > 0.05），且 `|D| ≤ 0.08 · max(w, h)`。
- 测试契约：`tests/face_shape_engine_test.rs` 的瘦脸阈值由 lead 预改为 `> 0.4`、瘦鼻阈值预改为 `> 0.08`（其余断言不变）；新增 `tests/face_warp_quality_test.rs` 9 个：`face_warp_displacement_is_zero_outside_support`、`face_warp_identity_shape_returns_zero_displacement`、`face_warp_slim_face_leaves_eyes_and_mouth_untouched`、`face_warp_slim_nose_has_no_seam_across_axis`、`face_warp_chin_leaves_mouth_line_untouched`、`face_warp_displacement_is_bounded`、`face_warp_mapping_is_monotone_horizontally`、`face_warp_mapping_is_monotone_vertically`、`face_warp_big_eyes_protects_brow_and_nose_bridge`。

### 3.34 美体塑形（v0.2.10）

- **引擎模块**（新增 `src/engine/body.rs`，纯函数、无 GPUI 依赖；`src/engine/mod.rs` 注册 `pub mod body;` 并 `pub use body::{BodyBounds, BodyShape, apply_body_shape, body_mask_bounds, body_warp_displacement, validate_body_shape};`；常量从 `rustps::engine::body::*` 访问）：
  - 公开常量：`MAX_BODY_SHAPE: f32 = 1.0`、`SLIM_BODY_AMOUNT: f32 = 0.10`、`SLIM_WAIST_AMOUNT: f32 = 0.12`、`SLIM_LEG_AMOUNT: f32 = 0.10`、`LONG_LEG_AMOUNT: f32 = 0.20`、`TORSO_TOP: f32 = 0.18`、`TORSO_BOTTOM: f32 = 0.52`、`TORSO_RAMP: f32 = 0.08`、`WAIST_START: f32 = 0.30`、`WAIST_PEAK_START: f32 = 0.37`、`WAIST_PEAK_END: f32 = 0.45`、`WAIST_END: f32 = 0.54`、`LEG_START: f32 = 0.54`、`LEG_TOP: f32 = 0.62`、`LEG_BOTTOM: f32 = 0.94`、`LEG_END: f32 = 0.99`、`TORSO_RADIUS: f32 = 0.80`、`WAIST_RADIUS: f32 = 0.70`、`LEG_RADIUS: f32 = 0.60`、`LONG_LEG_HIP: f32 = 0.55`、`LONG_LEG_RAMP: f32 = 0.20`、`PERSON_THRESHOLD: f32 = 0.5`。
  - `pub struct BodyShape { pub slim_body: f32, pub slim_waist: f32, pub slim_legs: f32, pub long_legs: f32 }`（derive `Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize`，`#[serde(default)]`）；`BodyShape::is_identity(&self) -> bool`；`validate_body_shape(shape: &BodyShape) -> Result<(), String>`（错误文案见 §2.36）。
  - `pub struct BodyBounds { pub left: f32, pub right: f32, pub top: f32, pub bottom: f32 }`（derive `Debug, Clone, Copy, PartialEq`）；`pub fn body_mask_bounds(mask: &[f32], width: u32, height: u32) -> Option<BodyBounds>`（阈值 `mask[i] >= PERSON_THRESHOLD`，返回首末覆盖像素坐标；长度不符/零尺寸/无覆盖 → `None`）。
  - 内部辅助：`fn falloff(v: f32) -> f32`、`fn smoothstep(t: f32) -> f32`、`fn band_gate(y: f32, start: f32, end: f32, ramp: f32) -> f32`、`fn peak_gate(y: f32, start: f32, peak_start: f32, peak_end: f32, end: f32) -> f32`、`fn leg_gate(y: f32, height: f32) -> f32`、`fn body_displacement(px: f32, py: f32, shape: &BodyShape, bounds: &BodyBounds, out: &mut [f32; 2])`（`w <= 0 || h <= 0` 时直接返回零位移）。
  - `pub fn body_warp_displacement(px: f32, py: f32, shape: &BodyShape, bounds: &BodyBounds) -> [f32; 2]`：按 §2.36 公式累加四特征；`apply_body_shape` 逐像素调用它做逆映射（RGBA 四通道双线性、钳制、四舍五入回 u8）。
- **参数、会话与历史**（`src/engine/session.rs`、`src/engine/history.rs`）：
  - `EditParams` 追加 `pub body: BodyShape`（`#[serde(default)]`、保持 `Copy`），`Default` 中为 `BodyShape::default()`；`restore_params` 增加 `validate_body_shape(&params.body)?`。
  - `EditSession::set_body(&mut self, body: BodyShape) -> Result<(), String>`：`validate_body_shape` → 同值 `Ok(())` → `let before = self.params; self.params.body = body; self.record_change(before); Ok(())`。
  - `render()` 在 `apply_face_shape` 之后、`apply_cutout` 之前：`if !self.params.body.is_identity() { if let Ok(mask) = crate::engine::portrait::person_mask(&rendered.pixels) { rendered.pixels = apply_body_shape(&rendered.pixels, &self.params.body, &mask); } }`（分割失败时跳过不报错）。
  - `describe_change`：在「脸型」之后、抠图之前追加 `if before.body != after.body { parts.push("美体".to_string()); }`。
- **MCP**（`src/mcp/tools.rs`、`src/mcp/executor.rs`）：
  - `pub const TOOL_ADJUST_BODY: &str = "adjust_body";`、`pub const TOOL_NAMES: [&str; 20]`（`TOOL_ADJUST_BODY` 追加末尾）、`AdjustBodyParams { slim_body, slim_waist, slim_legs, long_legs }`（derive `Debug, Clone, Deserialize, JsonSchema`，全必填）、`tool_definitions()` 末尾追加 `adjust_body`（描述含「美体塑形」「瘦身」「瘦腰」「瘦腿」「长腿」「0–1」）。
  - `execute_tool` 新增 `TOOL_ADJUST_BODY => execute_adjust_body(session, arguments)`；`execute_adjust_body` 参照 `execute_adjust_face_shape`（`parse_params` → `NO_IMAGE_ERROR` → `set_body`，错误前缀「美体调整失败：」→ `before_after`）；`params_json` 增加 `"body": { "slim_body", "slim_waist", "slim_legs", "long_legs" }`。
- **界面**（`src/ui/control_row.rs`、新增 `src/ui/body_bar.rs`、`src/ui/adjust_bar.rs`、`src/ui/sidebar.rs`、`src/ui/mod.rs`、`src/app.rs`）：
  - `ValueField` 追加 `BodySlim`、`BodyWaist`、`BodyLegs`、`BodyLongLegs`（`id()`：`body-slim`/`body-waist`/`body-legs`/`body-long-legs`；`label()`：瘦身/瘦腰/瘦腿/长腿；`value_range()`：`(0.0, 1.0, 0.05)`；`ALL` 末尾按此顺序）。
  - 新增 `src/ui/body_bar.rs`：`pub fn fraction_from_unit(value: f32) -> f32`（`value.clamp(0.0, 1.0)`）、`pub fn unit_from_fraction(fraction: f32) -> f32`（`(fraction.clamp(0.0, 1.0) * 20.0).round() / 20.0`）、`pub fn format_unit(value: f32) -> String`（`format!("{value:.2}")`）、`pub fn render(shape: BodyShape, palette: &'static Theme, row: &RowContext, cx: &mut Context<App>) -> impl IntoElement + use<>`（4 个 `slider_row` + `button_row().child(panel_button("body-reset", "重置", palette, cx, App::reset_body))`）；`src/ui/mod.rs` 注册 `pub mod body_bar;`。
  - `AdjustTab::Body`：`tab_id` → `"adjust-tab-body"`、`tab_label` → `"美体"`；`render_panel` 分支 `AdjustTab::Body => body_bar::render(params.body, palette, row, cx).into_any_element()`；`PORTRAIT_TABS` 追加 `AdjustTab::Body`（顺序 `Cutout, Beauty, Face, Body`）；`category_for_tab` 把 `AdjustTab::Body` 归 `SidebarCategory::Portrait`。
  - `App`：`use crate::engine::BodyShape`、`use crate::ui::body_bar`；`field_value` 4 分支读 `params.body.{slim_body,slim_waist,slim_legs,long_legs}`；`value_from_fraction` 4 分支用 `body_bar::unit_from_fraction`；`apply_field` 4 分支 `self.set_body(BodyShape { ..., ..params.body }, cx)`；新增 `pub(crate) fn set_body(&mut self, body: BodyShape, cx: &mut Context<Self>)`（同 `set_face_shape`，错误前缀「美体设置失败：」）与 `pub(crate) fn reset_body(&mut self, cx: &mut Context<Self>)`（同 `reset_face_shape`，状态「已重置美体」）。
- **测试契约**：既有测试由 lead 预改：`tests/mcp_tools_test.rs`（`EXPECTED_TOOLS: [&str; 20]` 追加 `adjust_body`）、`tests/mcp_preview_test.rs`（两处 19→20）、`tests/mcp_beauty_test.rs`（len 19→20；索引改 `len-1 == adjust_body`、`len-2 == adjust_face_shape`、`len-3 == adjust_beauty`、`len-4 == detect_faces`）、`tests/mcp_erase_test.rs`/`tests/mcp_face_test.rs`/`tests/mcp_face_shape_test.rs`/`tests/mcp_region_test.rs`/`tests/mcp_tone_test.rs`（`len()==19`→20）、`tests/ui_sidebar_test.rs`（Portrait tabs 加 Body、cases 加 `(AdjustTab::Body, SidebarCategory::Portrait)`、`cases.len()` 11→12）、`tests/drafts_test.rs`（完整 `EditParams` 字面量加 `body` 与 `BodyShape` 导入）。新增测试文件与函数名：`tests/body_engine_test.rs` 14 个（`body_default_is_identity`、`body_validate_rejects_non_finite`、`body_validate_rejects_out_of_range`、`body_mask_bounds_finds_person_extent`、`body_mask_bounds_returns_none_for_blank_mask`、`body_warp_displacement_is_zero_outside_support`、`body_warp_slim_body_narrows_torso`、`body_warp_slim_waist_is_local_to_waist`、`body_warp_slim_legs_narrows_legs`、`body_warp_long_legs_stretches_lower_body`、`body_warp_leaves_head_untouched`、`body_warp_displacement_is_bounded`、`body_warp_mapping_is_monotone`、`apply_body_shape_preserves_size_alpha_and_background`）；`tests/session_body_test.rs` 6 个（`session_set_body_validates_params`、`session_set_body_records_history`、`session_set_body_same_value_skips_history`、`session_body_undo_redo_restores_params`、`session_restore_params_rejects_invalid_body`、`describe_change_labels_body`）；`tests/mcp_body_test.rs` 5 个（`mcp_tools_list_contains_adjust_body`、`execute_adjust_body_returns_before_after`、`execute_adjust_body_rejects_invalid_params`、`execute_adjust_body_reads_state`、`execute_adjust_body_requires_open_image`）；`tests/ui_body_bar_test.rs` 4 个（`body_bar_fraction_and_value_roundtrip`、`body_bar_formats_unit_values`、`body_value_fields_defined`、`body_panel_height_matches_rows`）。验收基线 597 → **626 passed**。


### 3.35 妆容引擎（v0.2.11）

- **引擎模块**（新增 `src/engine/makeup.rs`，纯函数、无 GPUI 依赖；`src/engine/mod.rs` 注册 `pub mod makeup;` 并 `pub use makeup::{Makeup, apply_makeup, validate_makeup};`；常量从 `rustps::engine::makeup::*` 访问）：
  - 公开常量：`MAX_MAKEUP: f32 = 1.0`、`PRESET_LIPSTICK: f32 = 0.55`、`PRESET_BLUSH: f32 = 0.35`、`PRESET_EYESHADOW: f32 = 0.30`、`PRESET_CONTOUR: f32 = 0.25`、`PRESET_HIGHLIGHT: f32 = 0.30`；颜色/系数常量：`LIPSTICK_COLOR: [u8; 3] = [196, 44, 68]`、`LIPSTICK_FACTOR: f32 = 0.65`、`BLUSH_COLOR: [u8; 3] = [236, 140, 150]`、`BLUSH_FACTOR: f32 = 0.45`、`EYESHADOW_COLOR: [u8; 3] = [140, 100, 120]`、`EYESHADOW_FACTOR: f32 = 0.45`、`CONTOUR_FACTOR: f32 = 0.30`、`HIGHLIGHT_FACTOR: f32 = 0.35`。
  - 几何常量：`LIP_RX: f32 = 0.62`、`LIP_RY: f32 = 0.36`、`BLUSH_OFFSET_X: f32 = 0.10`、`BLUSH_OFFSET_Y: f32 = 0.90`、`BLUSH_RX: f32 = 0.42`、`BLUSH_RY: f32 = 0.30`、`EYESHADOW_OFFSET_Y: f32 = 0.16`、`EYESHADOW_RX: f32 = 0.36`、`EYESHADOW_RY: f32 = 0.20`、`CONTOUR_INNER_X: f32 = 0.05`、`CONTOUR_OUTER_X: f32 = 0.95`、`CONTOUR_RX: f32 = 0.12`、`CONTOUR_RY: f32 = 0.28`、`FOREHEAD_X: f32 = 0.50`、`FOREHEAD_Y: f32 = 0.20`、`FOREHEAD_RX: f32 = 0.18`、`FOREHEAD_RY: f32 = 0.10`、`NOSE_BRIDGE_RX: f32 = 0.06`、`NOSE_BRIDGE_RY: f32 = 0.12`、`CHIN_X: f32 = 0.50`、`CHIN_Y: f32 = 0.96`、`CHIN_RX: f32 = 0.12`、`CHIN_RY: f32 = 0.06`。
  - `pub struct Makeup { pub lipstick: f32, pub blush: f32, pub eyeshadow: f32, pub contour: f32, pub highlight: f32 }`（derive `Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize`，`#[serde(default)]`）；`Makeup::is_identity(&self) -> bool`；`Makeup::preset() -> Self`；`validate_makeup(&Makeup) -> Result<(), String>`（错误文案见 §2.37）。
  - 复用皮肤权重：把 `src/engine/beauty.rs` 的 `fn soft_skin_weight(r, g, b) -> f32` 改为 `pub(crate) fn soft_skin_weight(...)`（仅可见性改动，不改算法与常量）。
  - 内部辅助：`fn falloff(v: f32) -> f32`、`fn ellipse_weight(px, py, cx, cy, rx, ry) -> f32`、`fn feature_weight(px, py, cx, cy, rx, ry)`（单椭圆）、`fn max_weight(...)`（多椭圆取最大）。
  - `pub fn apply_makeup(image: &RgbaImage, makeup: &Makeup, faces: &[Face]) -> RgbaImage`：恒等或 `faces.is_empty()` 返回 `image.clone()`；对每个像素依次叠加口红→腮红→眼影→修容→高光（权重按多脸累加后钳制 [0,1]，再乘 `beauty::soft_skin_weight(r, g, b)`）；四舍五入并钳制 0..=255；alpha 保持源值。
- **参数、会话与历史**（`src/engine/session.rs`、`src/engine/history.rs`）：
  - `EditParams` 追加 `pub makeup: Makeup`、`pub background_blur: BackgroundBlur`（位于 `body` 之后，`#[serde(default)]`，保持 `Copy`）；`restore_params` 增加 `validate_makeup(&params.makeup)?; validate_background_blur(&params.background_blur)?;`。
  - `EditSession::set_makeup`/`set_background_blur`：`validate_*` → 同值 `Ok(())` → 记录变更。
  - `render()` 在 `apply_beauty` 之后：`if !makeup.is_identity() || !face_shape.is_identity() { if let Ok(faces) = detect_faces(&rendered.pixels) { if !faces.is_empty() { if !makeup.is_identity() { apply_makeup(...); } if !face_shape.is_identity() { apply_face_shape(...); } } } }`；在 body 之后、cutout 之前：`if !background_blur.is_identity() { if let Ok(mask) = person_mask(&rendered.pixels) { apply_background_blur(...); } }`。
  - `describe_change`：在「美体」之后、抠图之前追加 `if before.makeup != after.makeup { parts.push("妆容"); }` 与 `if before.background_blur != after.background_blur { parts.push("背景虚化"); }`。
- **测试契约**：见 §3.36 后的汇总（新增 8 个测试文件共 49 个；既有测试 lead 预改；基线 626 → **675 passed**）。

### 3.36 背景虚化引擎（v0.2.11）

- **引擎模块**（新增 `src/engine/background_blur.rs`，纯函数；`src/engine/mod.rs` 注册 `pub mod background_blur;` 并 `pub use background_blur::{BackgroundBlur, MAX_BLUR_RADIUS, MAX_BLUR_STRENGTH, apply_background_blur, blur_radius, validate_background_blur};`）：
  - 公开常量：`MAX_BLUR_STRENGTH: f32 = 1.0`、`MAX_BLUR_RADIUS: u32 = 24`、`BLUR_RADIUS_SCALE: f32 = 0.02`。
  - `pub struct BackgroundBlur { pub strength: f32 }`（derive `Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize`，`#[serde(default)]`）；`is_identity()`；`validate_background_blur`（错误文案「背景虚化参数必须是有限数值」「虚化强度 {v} 超出允许范围 [0, 1]」）。
  - `pub fn blur_radius(width: u32, height: u32, strength: f32) -> u32`：非有限/≤0/宽高为 0 → 0；`((width.max(height) as f32) * BLUR_RADIUS_SCALE * strength.clamp(0.0, 1.0)).round() as u32` 再 `min(MAX_BLUR_RADIUS)`。
  - `pub fn apply_background_blur(image: &RgbaImage, blur: &BackgroundBlur, mask: &[f32]) -> RgbaImage`：恒等、`mask.len() != w*h`、`mask.is_empty()`、宽高为 0、半径 0 → `image.clone()`；对 RGB 做可分离盒式模糊（先水平后垂直，滑动窗口均值，窗口 `[x−r, x+r]` 两端按图像边界截断；两遍都要处理 alpha 无关，只模糊 RGB），再逐像素 `out = src·m + blurred·(1−m)`（`m = mask[i].clamp(0.0, 1.0)`），四舍五入钳制；alpha 保持源值；人像（m=1）逐字节不变、纯背景（m=0）为模糊结果、尺寸不变。
  - 内部辅助：`fn box_blur_rgb(image: &RgbaImage, radius: u32) -> RgbaImage`（可分离滑动窗口，O(w×h)）、`fn blend(a: f32, b: f32, m: f32) -> f32`。
- **MCP**（`src/mcp/tools.rs`、`src/mcp/executor.rs`）：
  - `pub const TOOL_ADJUST_MAKEUP: &str = "adjust_makeup";`、`pub const TOOL_ADJUST_BACKGROUND_BLUR: &str = "adjust_background_blur";`、`TOOL_NAMES: [&str; 22]`（追加末尾，顺序 `adjust_makeup` 后 `adjust_background_blur`）；`AdjustMakeupParams { lipstick, blush, eyeshadow, contour, highlight }`、`AdjustBackgroundBlurParams { strength }`（derive `Debug, Clone, Deserialize, JsonSchema`，全必填）；`tool_definitions()` 末尾追加两工具描述（含「妆容」「口红」「腮红」「眼影」「修容」「高光」与「背景虚化」「人像分割」「0–1」）。
  - `execute_tool` 新增两分支；`execute_adjust_makeup`/`execute_adjust_background_blur` 参照 `execute_adjust_body`（`parse_params` → `NO_IMAGE_ERROR` → `set_makeup`/`set_background_blur`，错误前缀「妆容调整失败：」/「背景虚化调整失败：」→ `before_after`）；`params_json` 增加 `"makeup": { "lipstick", "blush", "eyeshadow", "contour", "highlight" }` 与 `"background_blur": { "strength" }`。
- **界面**（`src/ui/control_row.rs`、新增 `src/ui/makeup_bar.rs`、`src/ui/background_blur_bar.rs`、`src/ui/adjust_bar.rs`、`src/ui/sidebar.rs`、`src/ui/mod.rs`、`src/app.rs`）：
  - `ValueField` 追加 `MakeupLipstick`、`MakeupBlush`、`MakeupEyeshadow`、`MakeupContour`、`MakeupHighlight`、`BackgroundBlur`（`id()`：`makeup-lipstick`/`makeup-blush`/`makeup-eyeshadow`/`makeup-contour`/`makeup-highlight`/`background-blur`；`label()`：口红/腮红/眼影/修容/高光/虚化；`value_range()`：`(0.0, 1.0, 0.05)`；`ALL` 末尾按此顺序）。
  - `src/ui/makeup_bar.rs`：`fraction_from_unit`、`unit_from_fraction`（步进 0.05）、`format_unit`（`{:.2}`）；`render(makeup: Makeup, palette, row, cx)` = 5 个 `slider_row` + `button_row()` 两个按钮：`panel_button("makeup-preset", "一键妆容", palette, cx, App::apply_makeup_preset)`、`panel_button("makeup-reset", "重置", palette, cx, App::reset_makeup)`。
  - `src/ui/background_blur_bar.rs`：`fraction_from_strength`（`strength.clamp(0.0, 1.0)`）、`strength_from_fraction`（步进 0.05）、`format_strength`（`{:.2}`）；`render(blur: BackgroundBlur, palette, row, cx)` = 1 个 `slider_row`（`ValueField::BackgroundBlur`）+ `button_row().child(panel_button("blur-reset", "重置", palette, cx, App::reset_background_blur))`。
  - `AdjustTab` 追加 `Makeup`、`BackgroundBlur`；`tab_id` → `"adjust-tab-makeup"`/`"adjust-tab-background-blur"`；`tab_label` → `"妆容"`/`"虚化"`；`render_panel` 对应分支 `makeup_bar::render(params.makeup, palette, row, cx)` 与 `background_blur_bar::render(params.background_blur, palette, row, cx)`；`PORTRAIT_TABS` 顺序 `[Cutout, Beauty, Face, Body, Makeup, BackgroundBlur]`；`category_for_tab` 两变体归 `SidebarCategory::Portrait`。
  - `App`：import `Makeup`、`BackgroundBlur`、`makeup_bar`、`background_blur_bar`；`field_value` 6 分支（makeup 五字段、background_blur.strength）；`value_from_fraction`（makeup 用 `makeup_bar::unit_from_fraction`、BackgroundBlur 用 `background_blur_bar::strength_from_fraction`）；`apply_field` 6 分支调用 `set_makeup`/`set_background_blur`；新增 `set_makeup`（错误前缀「妆容设置失败：」）、`reset_makeup`（状态「已重置妆容」）、`apply_makeup_preset`（状态「已套用一键妆容」）、`set_background_blur`（错误前缀「背景虚化设置失败：」）、`reset_background_blur`（状态「已重置背景虚化」），均照 `set_body`/`reset_body` 模式（锁 session、同值 return/None、成功写 image + document_revision + autosave_draft + notify）。

### 3.37 美颜配方引擎（v0.2.12）

- **引擎模块**（新增 `src/engine/recipe.rs`，纯数据与校验；`src/engine/mod.rs` 注册 `pub mod recipe;` 并 `pub use recipe::{Recipe, RecipeId};`）：
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum RecipeId { Natural, Refined, Sweet, Contour, Studio }`；`RecipeId::ALL: &'static [RecipeId]`（顺序 Natural、Refined、Sweet、Contour、Studio）；`id()`（natural/refined/sweet/contour/studio）、`label()`（自然/精致/甜美/立体/影棚）、`from_id(&str) -> Option<RecipeId>`、`recipe(self) -> Recipe`。
  - `#[derive(Debug, Clone, Copy, PartialEq, Default)] pub struct Recipe { pub beauty: SkinBeauty, pub face_shape: FaceShape, pub body: BodyShape, pub makeup: Makeup, pub background_blur: BackgroundBlur }`；`is_identity()`（五项均为默认/恒等）；`validate(&self) -> Result<(), String>` 依次调用 `validate_beauty`、`validate_face_shape`、`validate_body_shape`、`validate_makeup`、`validate_background_blur`，首个错误原样返回。
  - 内置配方数值见 §2.38 表（全部 0.05 步进、落在 [0, 1]）。
- **会话**（`src/engine/session.rs`）：`pub fn apply_recipe(&mut self, recipe: &Recipe) -> Result<(), String>`：`recipe.validate()?`；五项与当前 `params` 对应字段相同 → `Ok(())` 不记历史；否则记 `before = self.params`，写入 `beauty`/`face_shape`/`body`/`makeup`/`background_blur`，`record_change(before)`，`Ok(())`。只改五项人像参数，其余字段不动；历史标签复用 `describe_change`（美颜 → 脸型 → 美体 → 妆容 → 背景虚化 的固定顺序）。
- **MCP**（`src/mcp/tools.rs`、`src/mcp/executor.rs`）：`TOOL_APPLY_RECIPE = "apply_recipe"`；`TOOL_NAMES: [&str; 23]`（`apply_recipe` 末位）；`ApplyRecipeParams { recipe: String }`（全必填、JsonSchema 中文文档注释）；`tool_definitions()` 末尾追加描述（含「配方」「美颜、脸型、美体、妆容与背景虚化」「natural/refined/sweet/contour/studio」）；`execute_tool` 新增 `TOOL_APPLY_RECIPE => execute_apply_recipe` 分支；`execute_apply_recipe` 参照 `execute_adjust_body`：`parse_params` → `NO_IMAGE_ERROR` → `RecipeId::from_id`（失败 `error_result("未知配方：{recipe}（可选 natural、refined、sweet、contour、studio）")`）→ `before = params_json(...)` → `apply_recipe`（失败 `error_result("配方应用失败：{error}")`）→ `after = params_json(...)` → `before_after(before, after)` 结果再插入 `"recipe": { "id": id.id(), "label": id.label() }`。
- **界面**（`src/ui/recipe_bar.rs`、`src/ui/adjust_bar.rs`、`src/ui/sidebar.rs`、`src/ui/mod.rs`、`src/app.rs`）：
  - `src/ui/recipe_bar.rs`：公开 `recipe_button_id(recipe: RecipeId) -> String`（`format!("recipe-{}", recipe.id())`）、`RECIPE_RESET_ID: &str = "recipe-reset"`、`RECIPE_BUTTON_WIDTH: f32 = PANEL_INNER_WIDTH`、`RECIPE_PANEL_ROWS: usize = RecipeId::ALL.len() + 1`、`recipe_panel_height() -> f32`（`panel_height(RECIPE_PANEL_ROWS)`）；`render(palette: &'static Theme, cx: &mut Context<App>) -> impl IntoElement + use<>` = `div().flex().flex_col().flex_shrink_0().w_full().gap(px(ROW_GAP))` + 5 个 `button_row().child(panel_button_selectable(recipe_button_id(id), id.label(), false, Some(RECIPE_BUTTON_WIDTH), palette, cx, move |this, cx| this.apply_recipe(id, cx)))` + 末尾 `button_row().child(panel_button(RECIPE_RESET_ID, "重置人像", palette, cx, App::reset_portrait))`。
  - `AdjustTab` 追加 `Recipe`；`tab_id` → `"adjust-tab-recipe"`；`tab_label` → `"配方"`；`render_panel` 分支 `AdjustTab::Recipe => recipe_bar::render(palette, cx).into_any_element()`；`PORTRAIT_TABS` 追加 `AdjustTab::Recipe`（末尾）；`category_for_tab` 归 `SidebarCategory::Portrait`；`ui/mod.rs` 注册 `pub mod recipe_bar;`。
  - `App`：import `Recipe`、`RecipeId`；新增 `apply_recipe(&mut self, recipe: RecipeId, cx: &mut Context<Self>)`（锁 session、无会话返回；调用 `session.apply_recipe(&recipe.recipe())`；成功且有变化 → 写 image、`document_revision`、`autosave_draft()`；成功状态「已套用配方：{label}」；Err 「配方设置失败：{error}」）与 `reset_portrait(&mut self, cx: &mut Context<Self>)`（套用 `Recipe::default()`；成功状态「已重置人像」；Err 「配方设置失败：{error}」）。
- **测试契约**：新增 `tests/recipe_test.rs` 8 个：`recipe_ids_and_labels_match_design`、`recipe_builtin_values_within_range`、`recipe_apply_sets_all_portrait_params`、`recipe_apply_records_single_history_entry`、`recipe_apply_same_recipe_skips_history`、`recipe_undo_redo_restores_params`、`recipe_apply_rejects_invalid_recipe_params`、`recipe_default_is_identity`；`tests/mcp_recipe_test.rs` 5 个：`mcp_tools_list_contains_apply_recipe`、`execute_apply_recipe_returns_before_after`、`execute_apply_recipe_rejects_unknown_recipe`、`execute_apply_recipe_reads_state`、`execute_apply_recipe_requires_open_image`；`tests/ui_recipe_bar_test.rs` 4 个：`recipe_button_ids_follow_recipe_ids`、`recipe_reset_button_id_matches_design`、`recipe_panel_height_matches_rows`、`recipe_button_width_fills_panel_row`。

### 4.27 配方页签交互（v0.2.12）

- 人像分类页签顺序：抠图 → 美颜 → 脸型 → 美体 → 妆容 → 虚化 → 配方（页签行沿用 `flex_wrap` 换行）。
- 配方页签单列布局：5 行配方按钮 + 1 行「重置人像」，依次自然（`recipe-natural`）、精致（`recipe-refined`）、甜美（`recipe-sweet`）、立体（`recipe-contour`）、影棚（`recipe-studio`）、重置（`recipe-reset`）；按钮全宽 316（`RECIPE_BUTTON_WIDTH`）、高 28（`BUTTON_HEIGHT`）；内容总高 `panel_height(6) = 6×32 + 5×8 = 232`，宽度 `row_total_width() == PANEL_INNER_WIDTH == 316`。
- 点击配方按钮：一次性套用该配方五项人像参数并刷新预览，状态栏显示「已套用配方：{名称}」；「重置人像」把五项恢复默认并显示「已重置人像」。

### 4.26 妆容与虚化页签交互（v0.2.11）

- 人像分类页签顺序：抠图 → 美颜 → 脸型 → 美体 → 妆容 → 虚化（页签行沿用 `flex_wrap` 换行）。
- 妆容页签单列布局：5 行参数 + 1 行按钮，依次口红（`slider-makeup-lipstick`/`value-makeup-lipstick`）、腮红（`slider-makeup-blush`/`value-makeup-blush`）、眼影（`slider-makeup-eyeshadow`/`value-makeup-eyeshadow`）、修容（`slider-makeup-contour`/`value-makeup-contour`）、高光（`slider-makeup-highlight`/`value-makeup-highlight`），最后一行 `makeup-preset`「一键妆容」与 `makeup-reset`「重置」；内容总高 `panel_height(5) = 5×32 + 4×8 = 192`，宽度 `row_total_width() == PANEL_INNER_WIDTH == 316`。
- 虚化页签单列布局：1 行参数 + 1 行按钮：虚化（`slider-background-blur`/`value-background-blur`），`blur-reset`「重置」；内容总高 `panel_height(1) = 32`。
- 滑块映射：0–1 线性，步进 0.05，数值文本 `0.00`；拖动/输入与既有 `ValueField` 共享入口（`on_field_slider_mouse_down` → `apply_field` → `App::set_makeup`/`App::set_background_blur`）；一键妆容套用 `Makeup::preset()` 并记一条历史；各重置归零并记一条历史。

### 4.24 草稿与面板位置交互（v0.2.8）

- 主内容行（`flex_row`）：左栏（未收折）→ 预览画布（`flex_1`）→ AI 面板（未收折，380 宽）；切换收折只改变子元素有无，不改变顺序。
- 标题栏动作组（从左到右）：`titlebar-open` → `titlebar-drafts` → `titlebar-save`（有图时）→ `titlebar-settings`。
- 草稿面板：全屏遮罩 `drafts-overlay`（点击关闭）居中显示 `drafts-panel`（宽 420、最大高 480）；顶部标题行「草稿」+ `drafts-close`；列表 `drafts-list` 可滚动，每条一行 `drafts-item-{id}`（标题 + 消息数）与右侧 `drafts-item-delete-{id}` 删除按钮；空列表显示「暂无草稿」。
- 文本框（设置页与对话输入框）：选区高亮可见（accent 25% 不透明度背景），拖选可超出输入框范围（越界按行内最近字符边界钳制），在输入框外松开鼠标也结束拖选。

### 4.25 美体页签交互（v0.2.10）

- 人像分类页签顺序：抠图 → 美颜 → 脸型 → 美体（页签行沿用 `flex_wrap` 换行）。
- 美体页签单列布局：4 行参数 + 1 行按钮，依次瘦身（`slider-body-slim`/`value-body-slim`）、瘦腰（`slider-body-waist`/`value-body-waist`）、瘦腿（`slider-body-legs`/`value-body-legs`）、长腿（`slider-body-long-legs`/`value-body-long-legs`），最后一行 `body-reset`「重置」；行高 32、行间距 8，内容总高 `panel_height(4) = 4×32 + 3×8 = 152`，宽度 `row_total_width() == PANEL_INNER_WIDTH == 316`。
- 滑块映射：0–1 线性，步进 0.05，数值文本 `0.00`；拖动/输入与既有 `ValueField` 共享入口（`on_field_slider_mouse_down` → `apply_field` → `App::set_body`）；重置归零并记一条历史，状态提示「已重置美体」。


### 3.38 预览体验打磨（v0.2.13）

- **状态栏（`src/ui/status_bar.rs`）**：
  - 常量 `STATUS_BAR_HEIGHT: f32 = 24.0`；id 常量 `COMPARE_BUTTON_ID = "status-compare"`、`ZOOM_OUT_BUTTON_ID = "status-zoom-out"`、`ZOOM_IN_BUTTON_ID = "status-zoom-in"`、`ZOOM_FIT_BUTTON_ID = "status-zoom-fit"`、`ZOOM_ACTUAL_BUTTON_ID = "status-zoom-actual"`、`ZOOM_LABEL_ID = "status-zoom-label"`。
  - 纯函数 `pub fn zoom_text(zoom: f32) -> String`（`!zoom.is_finite()` → `"缩放 —"`；否则 `format!("缩放 {:.0}%", zoom * 100.0)`）、`pub fn image_size_text(width: u32, height: u32) -> String`（`format!("{width} × {height} 像素")`）、`pub fn compare_tooltip(active: bool) -> &'static str`（`"退出原图对比"` / `"对比原图"`）。
  - `pub fn render(document: Option<&ImageDocument>, zoom: f32, error: Option<&str>, compare_active: bool, palette: &'static Theme, cx: &mut Context<App>) -> impl IntoElement`：左侧为错误（danger）> 路径/文件名（text）> 「未打开图片」（text_muted）；右侧有文档时依次为 原图切换、`−`、缩放文本、`+`、`适应`、`1:1`、尺寸文本，无文档时仅 `zoom_text(f32::NAN)`。
  - 小按钮样式：`div().id(id).flex().flex_shrink_0().items_center().justify_center().h(px(20.0)).px_2().rounded_md().text_xs().text_color(text_muted/active accent).cursor_pointer().hover(bg surface + text).tooltip(build_tooltip(...)).on_click(cx.listener(...))`；对比按钮激活态加 `.bg(palette.accent.opacity(0.18))`；字号与状态栏 `text_xs` 一致。
  - tooltip 文案：`tooltip_text("缩小", Some(SHORTCUT_ZOOM_OUT))`、`tooltip_text("放大", Some(SHORTCUT_ZOOM_IN))`、`tooltip_text("适应窗口", Some(SHORTCUT_ZOOM_FIT))`、`tooltip_text("实际大小", Some(SHORTCUT_ZOOM_ACTUAL))`；原图按钮直接用 `compare_tooltip(compare_active)`。
- **预览状态（`src/ui/preview.rs`）**：
  - 新增 `pub const ZOOM_STEP: f32 = 1.25`、`pub const COMPARE_BADGE_ID: &str = "preview-compare-badge"`、`pub const COMPARE_BADGE_TEXT: &str = "原图"`。
  - `PreviewState` 新增 `pub fn zoom_in(&mut self, image_size: (u32, u32))`（`zoom_about_center(ZOOM_STEP, image_size)`）、`pub fn zoom_out(&mut self, image_size: (u32, u32))`（`zoom_about_center(1.0 / ZOOM_STEP, image_size)`）、`pub fn fit_window(&mut self)`（`reset_view()`）、`pub fn actual_size(&mut self)`（`zoom = 1.0`、`fit_to_window = false`、`pan = point(0,0)`、`dragging = false`、`drag_last = None`）、`pub fn set_viewport_bounds(&mut self, bounds: Bounds<Pixels>)`（写 `viewport` Cell）；私有 `fn zoom_about_center(&mut self, factor: f32, image_size: (u32, u32))` 以 `self.viewport.get().center()` 为 cursor 调 `zoom_at`。
  - `MIN_ZOOM = 0.01`、`MAX_ZOOM = 32.0` 及 `effective_zoom` / `zoom_at` / `pan_by` / `clamp_pan` / `start_drag` / `drag_to` / `end_drag` 语义不变。
- **快捷键（`src/ui/tooltip.rs`、`src/app.rs`、`src/main.rs`）**：
  - `tooltip.rs` 新增 `SHORTCUT_ZOOM_IN = "Ctrl+="`、`SHORTCUT_ZOOM_OUT = "Ctrl+-"`、`SHORTCUT_ZOOM_FIT = "Ctrl+0"`、`SHORTCUT_ZOOM_ACTUAL = "Ctrl+1"`。
  - `app.rs`：`actions!(rustps, [OpenImage, SaveImage, Undo, Redo, ZoomIn, ZoomOut, ZoomFit, ZoomActual]);`；`pub(crate) fn zoom_in(&mut self, cx)`：`let Some(size) = self.image_size() else { return; }; self.preview.zoom_in(size); cx.notify();`；`zoom_out` 同；`zoom_fit`：`self.preview.fit_window(); cx.notify();`；`zoom_actual`：`self.preview.actual_size(); cx.notify();`；四个 action handler（`fn on_zoom_in(&mut self, _: &ZoomIn, _window: &mut Window, cx: &mut Context<Self>)` 等）；根 div 加四个 `.on_action(cx.listener(...))`。
  - `main.rs`：`KeyBinding::new("ctrl-=", ZoomIn, None)`、`"cmd-="`、`"ctrl-+"`、`"cmd-+"`；`"ctrl--"`、`"cmd--"` → `ZoomOut`；`"ctrl-0"`、`"cmd-0"` → `ZoomFit`；`"ctrl-1"`、`"cmd-1"` → `ZoomActual`。
- **原图对比（`src/app.rs`）**：
  - 字段 `compare_original: bool`（`App::new` 初始 `false`）；`pub(crate) fn toggle_compare_original(&mut self, cx)`：`if self.has_session() { self.compare_original = !self.compare_original; cx.notify(); }`。
  - `PreviewTexture` 新增字段 `compare: bool`；`render` 指纹元组追加 `self.compare_original`，`needs_texture` 比较 `cached.compare != *compare` 并写入新字段。
  - `render`：`document`（编辑后文档）继续用于标题、`has_image`、面板判断；`display` 为 `compare_original` 且会话存在时 `session.original()` 否则 `document`。实现时用局部守卫持有会话锁（加锁顺序：`image` 先、`session` 后；整段渲染期间不释放，渲染内不得再调用 `lock_session`/`session_params`）；`zoom`、`image_view`、`status_bar::render` 用 `display`；对比为真时不绘制 `crop_tool::selection_overlay`，并给 `canvas` 追加角标 `div().id(COMPARE_BADGE_ID).absolute().top(px(12.0)).left(px(12.0)).px_2().py_1().rounded_md().bg(palette.panel).border_1().border_color(palette.border).text_xs().text_color(palette.text).child(COMPARE_BADGE_TEXT)`。
  - `finish_open`、`open_draft` 成功路径把 `self.compare_original = false`。
- **拖放与打开文案（`src/app.rs`）**：
  - 纯函数 `pub fn is_image_path(path: &Path) -> bool`（扩展名小写后匹配 `png|jpg|jpeg|bmp|gif|hdr|ico|pnm|qoi|tif|tiff|webp`）、`pub fn first_image_path(paths: &[PathBuf]) -> Option<&Path>`（首个匹配）。
  - 根 div `.on_drop::<ExternalPaths>(cx.listener(Self::on_external_paths_drop))`（`use gpui::ExternalPaths`；gpui 0.3 `on_drop<T>(listener: impl Fn(&T, &mut Window, &mut App))` 经 `cx.listener` 转 `(&mut App, &T, &mut Window, &mut Context<App>)`）；handler `fn on_external_paths_drop(&mut self, paths: &ExternalPaths, window: &mut Window, cx: &mut Context<Self>)`：`Some(path)` 克隆后调用 `open_image_from_path`，`None` 设 `status_message = Some("拖入的文件不是支持的图片格式".to_string())` 并 `cx.notify()`。
  - `pub(crate) fn open_image_from_path(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>)`：在 `cx.spawn_in(window, ...)` 中 `cx.background_executor().spawn(async move { ImageDocument::open(&path) }).await` → `this.update_in(cx, |app, window, cx| app.finish_open(result, window, cx))`；`open_file_dialog` 拿到路径后改调该函数。
  - 文案：对话框错误 `format!("打开文件对话框失败：{error:#}")`；打开错误 `format!("打开图片失败：{error:#}")`。
- **测试契约**：新增 `tests/ui_preview_test.rs` 6 个：`preview_zoom_in_and_out_step`、`preview_zoom_clamped_to_limits`、`preview_zoom_about_center_keeps_pan`、`preview_fit_window_restores_fit`、`preview_actual_size_is_one_to_one`、`preview_compare_badge_constants_match_design`；新增 `tests/ui_status_bar_test.rs` 5 个：`status_bar_texts_are_localized`、`status_bar_control_ids_match_design`、`status_bar_height_matches_design`、`tooltip_zoom_shortcuts_match_key_bindings`、`status_bar_compare_tooltip_reflects_state`；新增 `tests/drop_open_test.rs` 3 个：`is_image_path_accepts_supported_extensions`、`first_image_path_picks_first_supported`、`first_image_path_handles_uppercase_and_paths`。既有测试零改动。

### 4.28 状态栏与预览交互（v0.2.13）

- 状态栏（高 24）：左侧错误 > 图片路径 > 「未打开图片」；右侧有图时从左到右为 原图（对比切换）→ `−` → 缩放百分比 → `+` → `适应` → `1:1` → 「宽 × 高 像素」；无图时只显示「缩放 —」。
- 缩放按钮与快捷键：放大/缩小每级 ×1.25 / ÷1.25，以视口中心为锚点，范围 1%–3200%；「适应」恢复铺满视口（居中）；「1:1」切到 100% 并居中；`Ctrl+=`（或 `Ctrl++`）放大、`Ctrl+-` 缩小、`Ctrl+0` 适应窗口、`Ctrl+1` 实际大小（macOS 用 `Cmd` 同键）。滚轮仍以鼠标位置为锚点，拖拽平移不变。
- 原图对比：点状态栏「原图」按钮切换显示编辑前原图，画布左上角出现「原图」角标（`preview-compare-badge`），再点恢复；对比期间隐藏裁剪/擦除/区域选区叠加；打开新图或草稿时自动关闭对比。
- 拖放：文件拖入窗口即打开首个受支持的图片（白名单 `png/jpg/jpeg/bmp/gif/hdr/ico/pnm/qoi/tif/tiff/webp`），不支持时状态栏提示「拖入的文件不是支持的图片格式」。
- 打开失败文案：文件对话框失败「打开文件对话框失败：{error:#}」；打开图片失败「打开图片失败：{error:#}」。

### 3.39 批量处理（v0.2.14）

- **新增模块 `src/batch.rs`**（在 `src/lib.rs` 注册 `pub mod batch;`），纯函数、不依赖 GPUI：
  - 常量 `DEFAULT_SUFFIX: &str = "_edited"`、`MAX_SUFFIX_CHARS: usize = 32`。
  - `pub enum BatchSource { Current, Recipe(RecipeId) }`（`Debug, Clone, Copy, PartialEq, Eq`）：`id(self) -> String`（`"current"` / `format!("recipe-{}", id.id())`）、`label(self) -> String`（`"当前编辑参数"` / `format!("配方：{}", id.label())`）、`params(self, current: EditParams) -> EditParams`（`Current` 原样返回；`Recipe` 取五项人像参数 + `..EditParams::default()`）。
  - `pub fn normalize_suffix(input: &str) -> String`：trim → 控制字符与 `/ \ : * ? " < > |` 换 `_` → 去尾部 `.` 与空格 → 截断 32 字符 → 空串回落 `DEFAULT_SUFFIX`。
  - `pub fn output_file_name(input: &Path, suffix: &str) -> String`：`file_stem` 缺失用 `"image"`、`extension` 缺失用 `"png"`，输出 `{stem}{normalize_suffix(suffix)}.{ext}`。
  - `pub fn collect_batch_inputs(dir: &Path) -> Vec<PathBuf>`：`fs::read_dir`（失败返回空）→ 过滤 `is_file()` 且 `crate::app::is_image_path` → 按文件名小写升序。
  - `pub struct BatchItemResult { input: PathBuf, output: Option<PathBuf>, ok: bool, error: Option<String> }`；`pub struct BatchReport { total: usize, items: Vec<BatchItemResult>, canceled: bool, error: Option<String> }`（`Default`）+ `succeeded()`/`failed()`。
  - `pub fn run_batch<F: FnMut(usize, usize), C: Fn() -> bool>(inputs: &[PathBuf], output_dir: &Path, suffix: &str, params: &EditParams, on_progress: F, should_cancel: C) -> BatchReport`：先建输出目录（失败 `error = Some("无法创建输出目录：{error}")` 并返回）；循环前查 `should_cancel()` → `canceled = true` 退出；每张 `ImageDocument::open`（错「打开失败：{error}」）→ `EditSession::new` → `restore_params(*params)`（错「参数不适用：{error}」）→ `render()` → `save_rgba`；成功 `output = Some(path)`、失败 `output = None` 并记录 `error`；每张后 `on_progress(done, total)`。
- **界面（`src/ui/batch_ui.rs`，在 `src/ui/mod.rs` 注册 `pub mod batch_ui;`）**：
  - 常量 `BATCH_DIALOG_WIDTH: f32 = 520.0`、`BATCH_DIALOG_MAX_HEIGHT: f32 = 560.0`、`BATCH_SUFFIX_PLACEHOLDER: &str = "_edited"`、`BATCH_OVERLAY_ID`、`BATCH_DIALOG_ID`、`BATCH_INPUT_DIR_ID`、`BATCH_PICK_INPUT_ID`、`BATCH_OUTPUT_DIR_ID`、`BATCH_PICK_OUTPUT_ID`、`BATCH_SUFFIX_INPUT_ID`、`BATCH_START_ID`、`BATCH_CANCEL_ID`、`BATCH_CLOSE_ID`、`BATCH_PROGRESS_ID`、`BATCH_RESULT_ID`（取值均为 `batch-*`）。
  - 纯函数 `source_button_id(BatchSource) -> String`（`batch-source-{id}`）、`progress_text(done, total) -> String`（`已处理 {done} / {total}`）、`report_text(&BatchReport) -> String`（error 优先原样；canceled → `已取消：成功 {s} 张，失败 {f} 张`；否则 `完成：成功 {s} 张，失败 {f} 张`）、`dir_text(Option<&Path>) -> String`（`未选择` / 路径显示）。
  - `pub fn render(input_dir: Option<&Path>, output_dir: Option<&Path>, source: BatchSource, suffix_input: &Entity<TextInput>, running: bool, progress: (usize, usize), report: Option<&BatchReport>, palette: &'static Theme, cx: &mut Context<App>) -> impl IntoElement + use<>`：遮罩 `batch-overlay`（`occlude`、点遮罩关闭、运行中不关闭）；对话框 `batch-dialog`（宽 520、`max_h(px(560.0))`、`bg(palette.panel)`、`border_1`、`rounded_lg`、点击 `stop_propagation`、`overflow_hidden`）内纵向排列标题行与表单区；标题行「批量处理」+ `batch-close`；输入目录（`batch-input-dir` + `batch-pick-input`「选择…」）、输出目录（`batch-output-dir` + `batch-pick-output`）；参数来源行（`batch-source-current`「当前编辑参数」+ 5 个 `source_button_id` 配方按钮，选中态 `text_color(accent)` + `bg(accent.opacity(0.18))`）；文件名后缀（`suffix_input.clone()` + 提示「输出文件名 = 原文件名 + 后缀，例如 IMG_0001_edited.jpg」）；运行中显示 `batch-progress` 与 `batch-cancel`「取消」，否则 `batch-start`「开始处理」与结果区 `batch-result`（`report_text` + 最多 3 条失败明细 `{文件名}：{错误}`）。
- **App（`src/app.rs`）**：
  - 导入 `crate::batch::{self, BatchReport, BatchSource}` 与 `crate::ui::batch_ui`；文件内私有枚举 `enum BatchEvent { Progress(usize, usize), Done(BatchReport) }`。
  - 字段：`batch_open`、`batch_input_dir`、`batch_output_dir`、`batch_source`（默认 `Current`）、`batch_suffix_input: Entity<TextInput>`（`id = BATCH_SUFFIX_INPUT_ID`、初始值 `_edited`）、`batch_running`、`batch_progress`、`batch_report`、`batch_cancel_flag: Arc<AtomicBool>`。
  - `toggle_batch(cx)`（运行中忽略；打开时 `settings_open = false`、`drafts_open = false`、`model_menu_open = false`）、`close_batch(cx)`（运行中忽略）、`pick_batch_input_dir(window, cx)`（`PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some("选择输入目录".into()) }`，选定后若 `batch_output_dir` 为空则设为 `input.join("edited")`）、`pick_batch_output_dir(window, cx)`（同法，prompt「选择输出目录」）、`set_batch_source(source, cx)`。
  - `start_batch(window, cx)`：运行中直接返回；校验顺序与文案「请先选择输入目录」「输入目录中没有可处理的图片」「请先选择输出目录」「当前没有打开的图片，无法使用当前编辑参数」（均写入 `status_message` 并 `notify`）；取 `params = self.batch_source.params(current)`、`suffix = batch::normalize_suffix(self.batch_suffix_input.read(cx).value())`；复位 `batch_running = true`、`batch_progress = (0, inputs.len())`、`batch_report = None`、`batch_cancel_flag = false`；`cx.spawn_in(window, ...)` 中 `cx.background_executor().spawn` 跑 `run_batch` 并把事件经 `channel::<BatchEvent>()` 发回，前台每 50ms `rx.try_recv()`：`Progress` 更新 `batch_progress` 并 `notify`，`Done(report)` 调 `finish_batch(report, cx)`。
  - `finish_batch(report, cx)`：`batch_running = false`、`batch_progress = (report.items.len(), report.total)`、`status_message = Some(batch_ui::report_text(&report))`、`batch_report = Some(report)`、`notify`。`cancel_batch(cx)`：运行中置 `batch_cancel_flag = true` 并 `notify`。
  - `open_settings` 里补 `self.batch_open = false`；`on_key_down` 的 escape 分支补 `else if self.batch_open { cx.stop_propagation(); self.close_batch(cx); }`；根渲染尾部（drafts 浮层之后）挂 `if self.batch_open { root = root.child(batch_ui::render(...)); }`。
  - `src/ui/title_bar.rs`：新增内联图标 `ICON_BATCH` 与 `titlebar-batch` 按钮（tooltip「批量处理」，位于 `titlebar-drafts` 之后、保存之前，点击 `toggle_batch`）。
- **约束**：`normalize_suffix` 永不返回空串；输出文件名始终位于输出目录内（文件名部分不含分隔符）；批量运行中不弹新对话框、不阻塞界面；取消后已完成的图片保留；失败项不影响后续图片继续处理。
- **测试契约**：新增 `tests/batch_test.rs` 10 个（函数名见 §2.40）、`tests/ui_batch_test.rs` 6 个；测试基线 706 → 722。

### 4.29 批量对话框布局（v0.2.14）

- 入口：标题栏右侧动作组新增「批量处理」图标按钮 `titlebar-batch`（`titlebar-open` → `titlebar-drafts` → `titlebar-batch` → `titlebar-save` → `titlebar-settings`）。
- 对话框：遮罩覆盖全窗口；居中面板宽 520、最大高 560，纵向：标题行（高 40、底部边框）→ 内容区（内边距 16、行距 12）。
- 内容区自上而下：输入目录行（标签「输入目录」，路径文本 + 「选择…」按钮）、输出目录行（同上）、参数来源（标签「参数来源」，一行可换行的按钮：当前编辑参数 + 自然/精致/甜美/立体/影棚）、文件名后缀（标签 + 输入框 + 说明文字）、操作行（「开始处理」或 运行中的进度文本 + 「取消」）、结果区（完成/取消汇总 + 最多 3 条失败明细）。
- 运行中：选择按钮、参数来源、后缀输入框与关闭按钮置灰或忽略点击；完成后「开始处理」重新可用。
- 状态栏同步显示本次批量结果汇总（`report_text`）。

### 3.40 人像修复（v0.2.15）

本次只改三个引擎文件的内部算法与常量，不改界面、MCP 工具（仍 23 个）、参数 schema、草稿与历史。细节见 `docs/requirements.md` §2.41。

- **美颜（`src/engine/beauty.rs`）**：
  - `soft_skin_weight(r, g, b)` 改为「基础阈值外扩 ±10 线性过渡 + Cr−Cb 间隙约束」：`gap = cr − cb`（`gap ≤ 0` 返回 0）；权重 = `min((y−50)/20, (cb−67)/20, (137−cb)/20, (cr−123)/20, (183−cr)/20, gap/12)` 各钳制到 0..=1。肤色 `[210,160,140]` 保持 1，中性灰与暗像素保持 0。
  - 新增 `pub fn feather_radius(width: u32, height: u32) -> i32 = (width.min(height) / 112) as i32` 钳制到 `2..=24`；`feather_mask` 使用该半径，并改用二维前缀和（积分图，f64 累加）计算方形窗口均值：窗口范围与边界截断语义不变，复杂度 O(w×h)，仍保持「原始权重为 0 的像素结果为 0」。
  - 导出：`src/engine/mod.rs` 改为 `pub use beauty::{SkinBeauty, apply_beauty, feather_radius, validate_beauty};`。
- **妆容（`src/engine/makeup.rs`）**：
  - 新增常量 `LIP_FIT_RX = 0.95`、`LIP_FIT_TOP = 0.10`、`LIP_FIT_BOTTOM = 0.75`、`LIP_FIT_CR_OFFSET = 4.0`、`LIP_FIT_CR_RANGE = 12.0`、`LIP_FIT_MIN_COVERAGE = 0.06`、`LIP_FIT_RX_SCALE = 2.0`、`LIP_FIT_RY_SCALE = 2.0`、`LIP_FIT_MIN_RX = 0.30`、`LIP_FIT_MAX_RX = 0.90`、`LIP_FIT_MIN_RY = 0.10`、`LIP_FIT_MAX_RY = 0.45`。
  - 新增唇色拟合（按 §2.41 F-FIX-01 的 ROI/中位数 Cr/加权质心/2σ 半径规则）；拟合失败（`mw ≤ 1e-3`、`sw ≤ 0` 或覆盖率 `< 0.06`）时沿用 `[mouth_x, mouth_y, LIP_RX·mw, LIP_RY·mw]`。
  - `FaceEllipses::from_face` 需要访问图像像素，可改为 `from_face(face, image)` 或等价内部结构；对外只保留 `apply_makeup(image, makeup, faces)`。
- **脸型（`src/engine/face_shape.rs`）**：
  - 大眼：`EYE_RADIUS_X = 0.34`、`EYE_RADIUS_Y = 0.30`、`EYE_AMOUNT = 0.45`；瘦鼻：`NOSE_RADIUS = 0.34`、`NOSE_AMOUNT = 0.50`。
  - 下巴：`CHIN_START = 0.85`、`CHIN_PEAK = 1.00`、`CHIN_END = 1.50`、`CHIN_AMOUNT = 0.04`、`CHIN_HALF_WIDTH = 0.55`；纵向门起点改用 `face.y + CHIN_START·h`，不再读取嘴角关键点。
- **不变量**：`face_warp_displacement` 仍按全部脸累加；位移上界（8% 最大边）、横/纵逆映射单调（源步长 > 0.05）、特征隔离、`apply_*` 的恒等/零尺寸/无脸原样返回、alpha 保持全部不变。
- **测试契约**：新增 `tests/makeup_lip_fit_test.rs` 3 个、`tests/beauty_mask_repair_test.rs` 4 个、`tests/face_shape_repair_test.rs` 4 个；既有测试仅将 `tests/face_shape_engine_test.rs::face_shape_chin_moves_bottom_center_vertically` 的负向质心上移阈值由 `> 1.0` 放宽为 `> 0.5`（新公式下实测约 0.82，正值仍 > 1.0）；测试基线 722 → 733。

### 3.41 面部轮廓精修（v0.2.16）

- **引擎（`src/engine/face_shape.rs`）**：`FaceShape` 新增 `cheekbones`、`philtrum`、`jawline`、`brows` 四个 `f32` 字段（范围 `[-1, 1]`，默认 0，`#[serde(default)]`），常量与位移规则按需求 §2.42；`falloff(v) = (1 - v)^2` 在 `v >= 1` 时为 0。四个新位移在 `face_displacement` 中与其他参数一样按脸累加、以原始坐标求值（不迭代），顺序不影响结果。
- **数值约定**（`w` 脸宽、`h` 脸高、`d` 两眼距离）：
  - 颧骨：`CHEEKBONE_OFFSET=0.09`、`CHEEKBONE_CENTER_Y=0.42`、`CHEEKBONE_RADIUS_X=0.28`、`CHEEKBONE_RADIUS_Y=0.12`、`CHEEKBONE_AMOUNT=0.045`；左右中心横坐标 `face.x - OFFSET·w` 与 `face.x + (1 + OFFSET)·w`，纵坐标 `face.y + CENTER_Y·h`。
  - 人中：`PHILTRUM_RADIUS_X=0.28`、`PHILTRUM_RADIUS_Y=0.14`、`PHILTRUM_AMOUNT=0.02`；中心为嘴角两点中点。
  - 下颌线：`JAWLINE_OFFSET=0.06`、`JAWLINE_CENTER_Y=0.72`、`JAWLINE_RADIUS_X=0.26`、`JAWLINE_RADIUS_Y=0.14`、`JAWLINE_AMOUNT=0.04`；布局同颧骨。
  - 眉形：`BROW_OFFSET=0.28`、`BROW_RADIUS_X=0.30`、`BROW_RADIUS_Y=0.30`、`BROW_AMOUNT=0.05`；每眼中心 `(eye.x, eye.y - BROW_OFFSET·d)`。
- **质量不变量**（测试基准 `FACE x=16,y=8,w=32,h=40`，眼 `(24,20)/(40,20)`，鼻 `(32,26)`，嘴 `(26,38)/(38,38)`）：
  - 颧骨 `+1`：`(16, 24.8)` 位移 `(+1.1578, 0)`，`(48, 24.8)` 位移 `(-1.1578, 0)`；`-1` 反向。下颌线 `+1`：`(16, 36.8)` `(+1.1473, 0)`，`(48, 36.8)` `(-1.1473, 0)`。
  - 人中 `+1`：`(32, 38)` 位移 `(0, -0.8)`；`-1` `(0, +0.8)`；嘴角 `(26, 38)` `(0, -0.243)`。眉形 `+1`：`(24, 15.52)`、`(40, 15.52)` 均 `(0, -0.8)`；`-1` `(0, +0.8)`；眼中心 `(24, 20)` 有约 `(0, -0.013)` 的非零小位移（不要断言眼中心为 0）。
  - 颧骨/下颌线不影响眼、鼻、嘴角、下巴；人中不影响眼、鼻、下巴；眉形不影响鼻、嘴、下巴。四角 `(0,0)/(63,63)/(0,63)/(63,5)` 位移为 0。
  - 四项新参数同时取 `+1` 或 `-1` 时 64×64 网格最大位移 `1.4345`，小于 `0.08·max(w,h)=3.2`；逆映射水平/垂直最小步长（0.5 网格）约 `0.372`，大于 `0.05`。
- **校验**：新字段越界文案「颧骨强度 / 人中强度 / 下颌线强度 / 眉形强度 {value} 超出允许范围 [-1, 1]」；非有限值先被「脸型参数必须是有限数值」拦截。
- **MCP**：`AdjustFaceShapeParams` 8 个必填字段（原 4 个 + `cheekbones`、`philtrum`、`jawline`、`brows`）；`params_json` 与 `execute_adjust_face_shape` 使用同一 8 字段；工具描述补充方向说明；工具数仍 23；`TOOL_NAMES` 顺序不变。
- **MCP schema 取值范围**：8 个字段都加 `#[schemars(range(...))]`，让模型从 JSON Schema 直接读到区间——`slim_face`/`big_eyes`/`slim_nose` 为 `minimum 0.0, maximum 1.0`，`chin`/`cheekbones`/`philtrum`/`jawline`/`brows` 为 `minimum -1.0, maximum 1.0`（下巴是有符号参数，与其余三个无符号参数不同）。范围只是提示，最终仍由 `validate_face_shape` 拦截越界并返回中文错误。
- **兼容性**：旧草稿与旧配方 JSON 缺新字段时按 serde default 0 恢复；`Recipe` 内置 5 配方的新字段均 0；批量处理套用当前参数/配方时自动带上新字段。
- **测试契约**：新增 `tests/face_contour_test.rs` 8 个、`tests/mcp_face_contour_test.rs` 3 个、`tests/ui_face_contour_test.rs` 3 个；既有测试仅在 FaceShape 完整字面量处补新字段（语义不变，另把 `tests/face_warp_quality_test.rs` 中三处全 1.0 字面量补上四个新字段、`tests/mcp_face_shape_test.rs` 的 JSON 与字段循环扩到 8 字段）；测试基线 733 → 747。

### 4.30 脸型页签扩展（v0.2.16）

- **页签内容**：脸型页签在原有 4 行（瘦脸、大眼、瘦鼻、下巴）之后依次追加 4 行：
  1. 颧骨（`face-cheekbones`，-1..1，步进 0.05，正值内收、负值外扩）
  2. 人中（`face-philtrum`，-1..1，步进 0.05，正值缩短、负值拉长）
  3. 下颌线（`face-jawline`，-1..1，步进 0.05，正值收紧、负值外扩）
  4. 眉形（`face-brows`，-1..1，步进 0.05，正值抬高、负值压低）
  末尾「重置」按钮（`face-reset`，`App::reset_face_shape`）不变，一次重置全部 8 项。面板在既有 `adjust-panel-scroll` 内滚动。
- **数值映射**：`face_shape_bar` 新增 `fraction_from_signed`、`signed_from_fraction`、`format_signed`（与既有 chin 换算一致）；滑块位置用有符号刻度，数值输入框显示带正负号两位小数（如 `+0.50`、`-0.25`，接近 0 显示 `0.00`）。`ValueField::value_range` 对新 4 项返回 `(-1.0, 1.0, 0.05)`。
- **枚举与映射**：`ValueField` 新增 `FaceCheekbones`、`FacePhiltrum`、`FaceJawline`、`FaceBrows`，插在 `FaceChin` 之后、`BodySlim` 之前；`id()`/`label()`/`ALL` 顺序相应更新；`App::field_value`、`App::value_from_fraction`、`App::apply_field` 同步映射到 `params.face_shape` 对应字段并走 `set_face_shape`（校验失败状态「脸型设置失败：…」不变）。
- **实时预览与历史**：拖动滑块经既有 `apply_field` 实时渲染；连续拖动合并为一条历史；历史标签仍为「脸型」；草稿自动保存与撤销/重做自动覆盖。
- **MCP 与对话**：`adjust_face_shape` 支持 8 字段（详见需求 §2.42）；缺少任一字段报「参数解析失败」；越界报对应中文错误；工具数量不变。


### 3.42 眼部精修（v0.2.17）

- **引擎（`src/engine/face_shape.rs`）**：`FaceShape` 再新增 `eye_spacing`、`inner_corner`、`outer_corner`、`lower_lid`、`aegyo_sal`、`eye_bags` 六个 `f32` 字段（范围 `[-1, 1]`，默认 0，`#[serde(default)]`），共 14 项；新增 21 个 `pub const` 常量（见需求 §2.43）；`BROW_OFFSET` 0.28→0.22、`BROW_AMOUNT` 0.05→0.07。所有位移在 `face_displacement` 中按脸累加、以原始坐标求值，共用 `falloff(v) = (1 - v)^2`（`v >= 1` 取 0）。两眼按 x 排序为 `eL`、`eR`，`d = |eR - eL|`（`d <= 1e-3` 时视为无脸/退化，跳过全部眼部位移，与既有行为一致）。
- **数值约定**（基准 `FACE x=16,y=8,w=32,h=40`，`eL=(24,20)`、`eR=(40,20)`、`d=16`、鼻 `(32,26)`、嘴 `(26,38)/(38,38)`）：
  - 眼距：两椭圆以 `eL`、`eR` 为中心，`rx = EYE_SPACING_RADIUS_X·d`、`ry = EYE_SPACING_RADIUS_Y·d`；`amount = EYE_SPACING_AMOUNT·d·eye_spacing`；`out.x += amount·(falloff(v_R) - falloff(v_L))`。`+1` 时 `(24,20) → (-1.28, 0)`、`(40,20) → (+1.28, 0)`、中线 `(28,20) → (-0.343119, 0)`。
  - 开眼角：`iL = eL + 0.24·(eR - eL) = (27.84,20)`、`iR = eR - 0.24·(eR - eL) = (36.16,20)`，圆支撑半径 `INNER_CORNER_RADIUS·d`；`+1` 时 `(27.84,20) → (+0.8, 0)`、`(36.16,20) → (-0.8, 0)`（正向 → 左内眼角右移、右内眼角左移，两内眼角各自向鼻梁方向延伸，眼裂开大）。
  - 眼尾：`oL = eL - 0.24·(eR - eL) = (20.16,20)`、`oR = eR + 0.24·(eR - eL) = (43.84,20)`，圆支撑半径 `OUTER_CORNER_RADIUS·d`；`+1` 时 `(20.16,20)`、`(43.84,20)` 位移 `(0, -0.96)`（负 y = 上移 = 上扬）。
  - 眼睑下至：每眼椭圆中心 `(eye.x, eye.y + 0.22·d)`，`rx = 0.24·d`、`ry = 0.12·d`；`+1` 时 `(24,23.52)`、`(40,23.52) → (0, +0.8)`，`(24,22.0) → (0, +0.111461)`。
  - 卧蚕：每眼椭圆中心 `(eye.x, eye.y + 0.20·d)`，`rx = 0.30·d`、`ry = 0.09·d`；`k = 0.45·aegyo_sal·falloff(v)`；`+1` 时 `(24,22.24) → (0, -0.133333)`、`(24,24.16) → (0, +0.133333)`（中心带向外扩张）。
  - 眼袋：每眼椭圆中心 `(eye.x, eye.y + 0.32·d)`，`rx = 0.28·d`、`ry = 0.12·d`；`k = -0.30·eye_bags·falloff(v)`；`+1` 时 `(24,26.4) → (0, -0.118519)`、`(24,23.84) → (0, +0.118519)`（向中心收缩）。
  - 眉形（新常量）：`+1` 时 `(24,15.52)`、`(40,15.52) → (0, -1.032192)`，`(24,16.48)`、`(40,16.48) → (0, -1.12)`，眼中心 `(24,20) → (0, -0.239287)`；`-1` 反向。
- **质量不变量**：
  - 眼部 6 项同时 `+1` / `-1`：64×64 网格最大位移 `1.28`（`< 0.08·max(w,h) = 3.2`）；逆映射 0.5 网格最小步长 `+1 → 0.0608`（`(24,24.5)` 纵向，卧蚕/眼袋带）、`-1 → 0.0756`（`(37.5,20)` 水平，内眼角），均 `> 0.05`。
  - 全部 14 项同时 `±1`：最大位移 `2.8485`（`< 3.2`）；跨组叠加时下睑带纵向步长可降到约 `-0.053`，故单调性不变式按参数组校验（既有四项、轮廓四项、眼部六项各自 `±1` 时成立），跨组叠加只校验上界。该断言由新建 `tests/eye_shape_test.rs` 覆盖（既有 `tests/face_contour_test.rs` 仍只覆盖轮廓四项）。
  - 特征隔离：`eye_spacing` 只影响两眼区域（`(32,26)`、`(26,38)`、四角为 0）；`inner_corner` 只影响内眼角；`outer_corner` 只影响外眼角；`lower_lid` 与 `aegyo_sal`、`eye_bags` 只影响各自带状区域（`(24,20)`、鼻尖、嘴角位移为 0）。新字段为 0 时其余参数结果不变。
  - `d <= 1e-3`（两眼重合或退化）时六项眼部位移均为 0，不产生 NaN。
- **校验**：六项越界返回「眼距强度 / 开眼角强度 / 眼尾强度 / 眼睑下至强度 / 卧蚕强度 / 眼袋强度 {value} 超出允许范围 [-1, 1]」；非有限值仍被「脸型参数必须是有限数值」拦截。
- **MCP**：`AdjustFaceShapeParams` 14 个必填字段；`params_json` 与 `execute_adjust_face_shape` 同步；`#[schemars(range(...))]` 对六新字段写 `minimum -1.0, maximum 1.0`；工具数仍 23。
- **兼容性**：旧草稿、旧配方 JSON 缺 6 个新字段按 serde default 0 恢复；5 个内置配方新字段均 0；批量处理自动带上。
- **测试契约**：新增 `tests/eye_shape_test.rs`(10)、`tests/mcp_eye_shape_test.rs`(3)、`tests/ui_eye_bar_test.rs`(3)；测试基线 747 → 763。
  - `tests/eye_shape_test.rs` 须覆盖：六字段默认 0 / `is_identity` / serde default；六项越界与非有限值的校验文案；六项各自位移方向与幅度（对照上列数值，容差 1e-4）；特征隔离（眼部位移不动鼻尖、嘴角、下巴，且其余任一参数为 0 时结果不变）；两眼退化 `d <= 1e-3` 时眼部位移为 0；全部 14 项 `±1` 的位移上界 `3.2` 与 0.5 网格逆映射单调（最小步长 > 0.05）；四角位移为 0；alpha 保持。
  - `tests/mcp_eye_shape_test.rs` 须覆盖：schema 六新字段 `minimum -1.0`/`maximum 1.0` 且列入 `required`；`adjust_face_shape` 应用六新字段后 `before`/`after`/`get_image_state` 一致；六项各自越界报对应中文错误且参数不变。
  - `tests/ui_eye_bar_test.rs` 须覆盖：六控件 id/label/range/顺序（紧跟 `FaceBrows`）；滑块换算与 `format_signed` 复用；14 行面板 `panel_height(14) = 552 < 644` 且宽度不变式仍成立。
  - lead 已预改的既有测试（语义不变）：`tests/drafts_test.rs`、`tests/face_shape_engine_test.rs`、`tests/face_warp_quality_test.rs`、`tests/recipe_test.rs`、`tests/session_face_shape_test.rs` 的 `FaceShape` 全字段字面量补 6 个 0.0；`tests/mcp_face_shape_test.rs`（3 处）与 `tests/mcp_face_contour_test.rs`（2 处）的 JSON 入参补 6 键 0.0；`tests/face_contour_test.rs` 眉形采样点 `15.52 → 16.48`（新眉带中心）；`tests/ui_face_contour_test.rs` 增加眼部字段顺序断言并把面板高度断言改为 14 行。

### 4.31 脸型页签再次扩展（v0.2.17）

- **页签内容**：脸型页签在既有 8 行之后依次追加 6 行（全部 `-1..1`、步进 0.05、有符号格式）：
  1. 眼距（`face-eye-spacing`，正值拉大、负值拉近）
  2. 开眼角（`face-inner-corner`，正值开大、负值闭合）
  3. 眼尾（`face-outer-corner`，正值上扬、负值下垂）
  4. 眼睑下至（`face-lower-lid`，正值下移、负值上提）
  5. 卧蚕（`face-aegyo-sal`，正值加厚、负值减薄）
  6. 眼袋（`face-eye-bags`，正值收紧、负值加重）
  末尾「重置」按钮（`face-reset`）不变，一次重置全部 14 项。面板共 14 行滑块 + 1 行按钮，在既有 `adjust-panel-scroll` 内滚动（面板高度随行数增长，`panel_height` 不变式仍由 `control_row` 计算）。
- **枚举与映射**：`ValueField` 新增 `FaceEyeSpacing`、`FaceInnerCorner`、`FaceOuterCorner`、`FaceLowerLid`、`FaceAegyoSal`、`FaceEyeBags`，插在 `FaceBrows` 之后、`BodySlim` 之前；`id()`/`label()`/`ALL` 顺序更新；`App::field_value`、`App::value_from_fraction`、`App::apply_field` 同步映射并走 `set_face_shape`（错误状态「脸型设置失败：…」不变）。
- **实时预览与历史**：拖动实时渲染、连续拖动合并为一条历史、历史标签仍为「脸型」、草稿自动保存与撤销/重做自动覆盖。
- **MCP 与对话**：`adjust_face_shape` 支持 14 字段（需求 §2.43）；缺字段报「参数解析失败」；越界报对应中文错误；工具数量不变。


### 3.43 鼻唇精修（v0.2.18）

- **引擎（`src/engine/face_shape.rs`）**：`FaceShape` 再新增 `nose_width`、`nose_length`、`mouth_corner`、`lips` 四个 `f32` 字段（范围 `[-1, 1]`，默认 0，`#[serde(default)]`），共 18 项；新增 12 个 `pub const` 常量（见需求 §2.44）。四项位移都在 `face_displacement` 的 `if eye_distance > 1e-3` 块内计算（依赖眼距 `d`，共用 `falloff(v) = (1 - v)^2`，`v >= 1` 取 0），按脸累加、以原始坐标求值；`d <= 1e-3` 时四项均为 0，不产生 NaN。
- **数值约定**（基准 `FACE x=16,y=8,w=32,h=40`，`eL=(24,20)`、`eR=(40,20)`、`d=16`、鼻 `(32,26)`、嘴 `(26,38)/(38,38)`）：
  - 鼻翼（`nose_width`）：两椭圆中心 `(nose.x ± 0.30·d, nose.y + 0.06·d)`，即 `(27.2,26.96)` 与 `(36.8,26.96)`，`rx = 0.22·d`、`ry = 0.16·d`；`amount = 0.06·d·nose_width`；`out.x += side·amount·falloff(v)`（`side = ∓1`，左侧向外为负、右侧向外为正）。`+1` 时 `(27.2,26.96) → (-0.96, 0)`、`(36.8,26.96) → (+0.96, 0)`、`(29.5,27.0) → (-0.314990, 0)`；鼻尖 `(32,26)`、嘴 `(32,38)` 位移为 0；`-1` 反向。
  - 鼻梁（`nose_length`）：鼻尖 `(32,26)` 为中心的椭圆，`rx = 0.34·d`、`ry = 0.38·d`；`out.y += 0.05·d·nose_length·falloff(v)`。`+1` 时 `(32,26) → (0, +0.8)`、`(32,24) → (0, +0.636237)`、`(32,28) → (0, +0.636237)`、`(32,22) → (0, +0.257350)`；`-1` 反向。
  - 嘴角（`mouth_corner`）：两圆以嘴角 `(26,38)`、`(38,38)` 为中心，半径 `0.20·d`；`amount = -0.05·d·mouth_corner`；`out.y += amount·falloff(v)`。`+1` 时 `(26,38)`、`(38,38) → (0, -0.8)`（正向上扬）、`(28,38) → (0, -0.297070)`、嘴中点 `(32,38)` 位移为 0；`-1` 反向。
  - 唇厚（`lips`）：以嘴中点为中心，`rx = 0.45·d`、`ry = 0.14·d`；`k = 0.35·lips·falloff(v)`；`out.y += oy·k`（`oy = py - 嘴中点 y`）。`+1` 时上唇中 `(32,37) → (0, -0.224393)`、下唇中 `(32,39) → (0, +0.224393)`、嘴中点 `(32,38)` 位移为 0、嘴角 `(26,38)` 位移为 0；`-1` 反向。
- **质量不变量**：
  - 四项同 `+1` / `-1`：64×64 网格最大分量 `0.9533`（`(27,27)`，鼻翼）；0.5 网格逆映射最小步长 `+1 → 0.2918`（横向 `(29.5,27)`）/ `0.3100`（纵向 `(26,40)`）、`-1 → 0.2922` / `0.3100`，均 `> 0.05`。
  - 全部 18 项同时 `±1`：最大分量 `2.8485`（`< 0.08·max(w,h) = 3.2`）；跨组叠加只校验上界，单调性按参数组（既有四项、轮廓四项、眼部六项、鼻唇四项）各自 `±1` 校验。
  - 特征隔离：`nose_width` 不动鼻尖、嘴角、嘴中点；`nose_length` 不动眼、嘴角、嘴中点、下巴；`mouth_corner` 不动鼻尖、嘴中点；`lips` 不动鼻尖、嘴角（嘴角处 `oy = 0`）、嘴中点（`oy = 0`）；四项均不影响眼中心 `(24,20)` 与下巴 `(32,48)`。新字段为 0 时其余参数结果不变。
  - 位移为纯横/纯纵（鼻翼 `out.y = 0`，其余三项 `out.x = 0`）。
- **校验**：四项越界返回「鼻翼强度 / 鼻梁强度 / 嘴角强度 / 唇厚强度 {value} 超出允许范围 [-1, 1]」；非有限值仍被「脸型参数必须是有限数值」拦截。
- **MCP**：`AdjustFaceShapeParams` 18 个必填字段；`params_json` 与 `execute_adjust_face_shape` 同步；`#[schemars(range(...))]` 对四新字段写 `minimum -1.0, maximum 1.0`；工具数仍 23。
- **兼容性**：旧草稿、旧配方 JSON 缺 4 个新字段按 serde default 0 恢复；5 个内置配方新字段均 0；批量处理自动带上。
- **测试契约**：新增 `tests/nose_lip_test.rs`(10)、`tests/mcp_nose_lip_test.rs`(3)、`tests/ui_nose_lip_test.rs`(3)；测试基线 763 → 779。
  - `tests/nose_lip_test.rs` 须覆盖：四字段默认 0 / `is_identity` / serde default；四项越界与非有限值校验文案；四项各自位移方向与幅度（对照上列数值，容差 1e-4）；特征隔离（同栏清单，且其余参数为 0 时结果不变）；两眼退化 `d <= 1e-3` 时四项为 0；全部 18 项 `±1` 的位移上界 `3.2` 与 0.5 网格逆映射单调（最小步长 > 0.05）；四角位移为 0；alpha 保持。
  - `tests/mcp_nose_lip_test.rs` 须覆盖：schema 四新字段 `minimum -1.0`/`maximum 1.0` 且列入 `required`；`adjust_face_shape` 应用四新字段后 `before`/`after`/`get_image_state` 一致；四项各自越界报对应中文错误且参数不变。
  - `tests/ui_nose_lip_test.rs` 须覆盖：四控件 id/label/range/顺序（紧跟 `FaceEyeBags`）；滑块换算与 `format_signed` 复用；18 行面板 `panel_height(18) = 712` 且宽度不变式仍成立、仍在 `adjust-panel-scroll` 内滚动。
  - lead 已预改的既有测试（语义不变）：`tests/drafts_test.rs`、`tests/face_shape_engine_test.rs`、`tests/face_warp_quality_test.rs`、`tests/recipe_test.rs`、`tests/session_face_shape_test.rs` 等 `FaceShape` 全字段字面量补 4 个 0.0；`tests/mcp_face_shape_test.rs`、`tests/mcp_face_contour_test.rs`、`tests/mcp_eye_shape_test.rs` 的 JSON 入参补 4 键 0.0；`tests/eye_shape_test.rs` 的 `faceshape` 字面量扩到 18 字段；`tests/ui_eye_bar_test.rs` 增加鼻唇字段顺序断言并改面板高度断言为 18 行。

### 4.32 脸型页签第三次扩展（v0.2.18）

- **页签内容**：脸型页签在既有 14 行之后依次追加 4 行（全部 `-1..1`、步进 0.05、有符号格式）：
  1. 鼻翼（`face-nose-width`，正值加宽、负值收窄）
  2. 鼻梁（`face-nose-length`，正值拉长、负值缩短）
  3. 嘴角（`face-mouth-corner`，正值上扬、负值下垂）
  4. 唇厚（`face-lips`，正值加厚、负值减薄）
  末尾「重置」按钮（`face-reset`）不变，一次重置全部 18 项。面板共 18 行滑块 + 1 行按钮，在 `adjust-panel-scroll` 内滚动。
- **枚举与映射**：`ValueField` 新增 `FaceNoseWidth`、`FaceNoseLength`、`FaceMouthCorner`、`FaceLips`，插在 `FaceEyeBags` 之后、`BodySlim` 之前；`id()`/`label()`/`ALL` 顺序更新；`App::field_value`、`App::value_from_fraction`、`App::apply_field` 同步映射并走 `set_face_shape`（错误状态「脸型设置失败：…」不变）。
- **实时预览与历史**：拖动实时渲染、连续拖动合并为一条历史、历史标签仍为「脸型」、草稿自动保存与撤销/重做自动覆盖。
- **MCP 与对话**：`adjust_face_shape` 支持 18 字段（需求 §2.44）；缺字段报「参数解析失败」；越界报对应中文错误；工具数量不变。


### 3.44 发际线与额头（v0.2.19）

- **引擎（`src/engine/face_shape.rs`）**：`FaceShape` 再新增 `forehead_height`、`hairline`、`temples`、`crown` 四个 `f32` 字段（范围 `[-1, 1]`，默认 0，`#[serde(default)]`），共 22 项；新增 19 个 `pub const` 常量（见需求 §2.45）。四项位移在 `face_displacement` 中按脸累加、以原始坐标求值，共用 `falloff(v) = (1 - v)^2`；四项不依赖眼距，放在 `eye_distance > 1e-3` 块之外，退化眼距时仍生效。
- **数值约定**（基准 `FACE x=16,y=8,w=32,h=40`，`eL=(24,20)`、`eR=(40,20)`、鼻 `(32,26)`、嘴 `(26,38)/(38,38)`，容差 5e-4）：
  - 额头（`forehead_height`）：椭圆横门 `FOREHEAD_HALF_WIDTH·w = 25.6`，纵向门 `y_top=-6`、`y_peak=9.6`、`y_bottom=16`，`amount = 0.04·40 = 1.6`。`+1` 时 `(32,9.6) → (0, -1.6)`、`(32,8) → (0, -1.552959)`、`(32,12) → (0, -1.09375)`、`(32,15) → (0, -0.104980)`、`(16,9.6) → (0, -0.594141)`；`(32,16)` 与 `(32,-6)` 为 0；`-1` 反向。
  - 发际线（`hairline`）：横门 `HAIRLINE_HALF_WIDTH·w = 22.4`，`cy = 10.4`、`half = 4.0`，`amount = 0.02·40 = 0.8`。`+1` 时 `(32,10.4) → (0, -0.8)`、`(32,11.4)`/`(32,9.4) → (0, -0.675)`、`(32,12.4) → (0, -0.4)`、`(14.08,10.4) → (0, -0.10368)`；`(32,14.4)` 与 `(32,6.4)` 为 0；`-1` 反向。
  - 太阳穴（`temples`）：左右椭圆中心 `(14.08,17.6)`、`(49.92,17.6)`，`rx = 6.4`、`ry = 5.6`，`amount = 0.04·32 = 1.28`。`+1` 时 `(14.08,17.6) → (+1.28, 0)`、`(49.92,17.6) → (-1.28, 0)`、`(14.08,20.4) → (+0.72, 0)`、`(17.28,17.6) → (+0.72, 0)`、`(49.92,20.4) → (-0.72, 0)`；`-1` 反向。
  - 颅顶（`crown`）：横门 `CROWN_HALF_WIDTH·w = 22.4`，纵向门 `y_top=-12`、`y_peak=0.8`、`y_bottom=7.2`，`amount = 0.045·40 = 1.8`。`+1` 时 `(32,0.8) → (0, -1.8)`、`(32,4) → (0, -0.9)`、`(32,6) → (0, -0.166113)`、`(32,-6) → (0, -0.815735)`、`(16,0.8) → (0, -0.431820)`；`(32,7.2)` 与 `(32,-12)` 为 0；`-1` 反向。
- **质量不变量**：
  - 四项同 `+1` / `-1`：64×64 网格最大分量 `2.4722`（`(32,1)`，额头 + 颅顶叠加）；0.5 网格逆映射最小步长 `+1 → 0.3479`（横向 `(10.5,18)`）/ `0.1683`（纵向 `(32,13)`）、`-1 → 0.3476`（`(46.5,18)`）/ `0.3273`（`(32,8.5)`），均 `> 0.05`。
  - 全部 22 项同时 `±1`：最大分量 `2.8485`（`< 0.08·max(w,h) = 3.2`）；跨组叠加只校验上界，单调性按参数组（既有四项、轮廓四项、眼部六项、鼻唇四项、发际线与额头四项）各自 `±1` 校验。
  - 特征隔离：四项均不影响眼中心 `(24,20)`/`(40,20)`、鼻尖 `(32,26)`、嘴角 `(26,38)`/`(38,38)`、嘴中点 `(32,38)`、下巴 `(32,48)`、眉中心 `(24,16.48)`/`(40,16.48)`；新字段为 0 时其余参数结果不变。
  - 位移为纯纵/纯横（太阳穴 `out.y = 0`，其余三项 `out.x = 0`）。四角 `(0,0)`、`(63,63)`、`(0,63)`、`(63,5)` 位移为 0。
- **校验**：四项越界返回「额头高度强度 / 发际线强度 / 太阳穴强度 / 颅顶高度强度 {value} 超出允许范围 [-1, 1]」；非有限值仍被「脸型参数必须是有限数值」拦截。
- **MCP**：`AdjustFaceShapeParams` 22 个必填字段；`params_json` 与 `execute_adjust_face_shape` 同步；`#[schemars(range(...))]` 对四新字段写 `minimum -1.0, maximum 1.0`；工具数仍 23。
- **兼容性**：旧草稿、旧配方 JSON 缺 4 个新字段按 serde default 0 恢复；5 个内置配方新字段均 0；批量处理自动带上。
- **测试契约**：新增 `tests/forehead_test.rs`(10)、`tests/mcp_forehead_test.rs`(3)、`tests/ui_forehead_test.rs`(3)；测试基线 779 → 795。
  - `tests/forehead_test.rs` 须覆盖：四字段默认 0 / `is_identity` / serde default；四项越界与非有限值校验文案；四项各自位移方向与幅度（对照上列数值，容差 5e-4）；特征隔离（同栏清单，且其余参数为 0 时结果不变）；退化眼距 `d <= 1e-3` 时既有依赖眼距项为 0 而新四项仍生效；全部 22 项 `±1` 的位移上界 `3.2` 与 0.5 网格逆映射单调（最小步长 > 0.05）；四角位移为 0；alpha 保持与恒等返回原图。
  - `tests/mcp_forehead_test.rs` 须覆盖：schema 四新字段 `minimum -1.0`/`maximum 1.0` 且列入 `required`；`adjust_face_shape` 应用四新字段后 `before`/`after`/`get_image_state` 一致；四项各自越界报对应中文错误且参数不变。
  - `tests/ui_forehead_test.rs` 须覆盖：四控件 id/label/range/顺序（紧跟 `FaceLips`）；滑块换算与 `format_signed` 复用；22 行面板 `panel_height(22) = 872` 且宽度不变式仍成立、仍在 `adjust-panel-scroll` 内滚动。
  - lead 已预改的既有测试（语义不变）：`tests/drafts_test.rs`、`tests/face_shape_engine_test.rs`、`tests/face_warp_quality_test.rs`、`tests/recipe_test.rs`、`tests/session_face_shape_test.rs`、`tests/eye_shape_test.rs`、`tests/nose_lip_test.rs` 等 `FaceShape` 全字段字面量补 4 个 0.0；`tests/mcp_face_shape_test.rs`、`tests/mcp_face_contour_test.rs`、`tests/mcp_eye_shape_test.rs`、`tests/mcp_nose_lip_test.rs` 的 JSON 入参补 4 键 0.0；`tests/ui_eye_bar_test.rs`、`tests/ui_face_contour_test.rs`、`tests/ui_nose_lip_test.rs` 增加发际线与额头字段顺序断言并改面板高度断言为 22 行。

### 4.33 脸型页签第四次扩展（v0.2.19）

- **页签内容**：脸型页签在既有 18 行之后依次追加 4 行（全部 `-1..1`、步进 0.05、有符号格式）：
  1. 额头高度（`face-forehead-height`，正值抬高前额、负值压低）
  2. 发际线（`face-hairline`，正值上移、负值下移）
  3. 太阳穴（`face-temples`，正值内收、负值外扩）
  4. 颅顶高度（`face-crown`，正值抬高、负值压低）
  末尾「重置」按钮（`face-reset`）不变，一次重置全部 22 项。面板共 22 行滑块 + 1 行按钮，在 `adjust-panel-scroll` 内滚动。
- **枚举与映射**：`ValueField` 新增 `FaceForeheadHeight`、`FaceHairline`、`FaceTemples`、`FaceCrown`，插在 `FaceLips` 之后、`BodySlim` 之前；`id()`/`label()`/`ALL` 顺序更新；`App::field_value`、`App::value_from_fraction`、`App::apply_field` 同步映射并走 `set_face_shape`（错误状态「脸型设置失败：…」不变）。
- **实时预览与历史**：拖动实时渲染、连续拖动合并为一条历史、历史标签仍为「脸型」、草稿自动保存与撤销/重做自动覆盖。
- **MCP 与对话**：`adjust_face_shape` 支持 22 字段（需求 §2.45）；缺字段报「参数解析失败」；越界报对应中文错误；工具数量不变。


### 3.45 颈肩体态（v0.2.20）

- **引擎（`src/engine/body.rs`）**：`BodyShape` 新增 `neck`、`shoulders`、`trapezius`、`arms` 四个 `f32` 字段（范围 `[-1, 1]`，默认 0，`#[serde(default)]`），共 8 项，`is_identity()` 覆盖 8 项，新增 `pub fn needs_anchor(&self) -> bool`；新增 20 个 `pub const` 常量与 `NeckAnchor` / `neck_anchor(face)`（见需求 §2.46）。位移入口签名扩为 `body_warp_displacement(px, py, shape, bounds, anchor: Option<NeckAnchor>)` 与 `apply_body_shape(image, shape, mask, anchor: Option<NeckAnchor>)`：既有四项仍只用蒙版包围框 `bounds`，新四项只用 `anchor`（人脸框），`anchor = None` 时新四项恒为 0。
- **锚点推导**：`center_x = face.x + 0.5·face.width`、`chin_y = face.y + face.height`、`face_width`、`face_height`；`face.width`/`face.height` 非正时返回 `None`。会话在渲染帧上做人脸检测（复用脸型/妆容已有的 `detect_faces` 通路），取面积最大的一张人脸。
- **数值约定**（基准 `BOUNDS left=20,right=60,top=10,bottom=90`，`FACE x=32,y=10,w=16,h=20` → 锚点 `center_x=40`、`chin_y=30`、`fw=16`、`fh=20`）：
  - 颈部（`neck`）：支撑中心 `(40 ± 0.34·fw, 30 + 0.22·fh)` = `(34.56,34.4)` 与 `(45.44,34.4)`，`rx = 0.34·fw = 5.44`、`ry = 0.30·fh = 6.0`；`amount = 0.10·fw·neck = 1.6·neck`；左 `out.x += amount·falloff(v_L)`、右 `out.x -= amount·falloff(v_R)`。`+1` 时 `(34.56,34.4) → (+1.6, 0)`、`(45.44,34.4) → (−1.6, 0)`（两侧向中轴内收 → 颈部变细）、中轴 `(40,34.4)`、下巴 `(40,30)`、`(28,42.4)` 位移为 0；`-1` 反向（变粗）。
  - 肩宽（`shoulders`）：支撑中心 `(40 ± 1.15·fw, 30 + 0.95·fh)` = `(21.6,49)` 与 `(58.4,49)`，`rx = 0.60·fw = 9.6`、`ry = 0.60·fh = 12.0`；`amount = 0.20·fw·shoulders = 3.2·shoulders`；左 `out.x -= amount·falloff(v_L)`、右 `out.x += amount·falloff(v_R)`。`+1` 时 `(21.6,49) → (−3.2, 0)`、`(58.4,49) → (+3.2, 0)`（向外扩 → 肩变宽）、中轴 `(40,49)`、`(23.2,70)` 位移为 0；`-1` 反向（收窄）。
  - 斜方肌（`trapezius`）：支撑中心 `(40 ± 0.75·fw, 30 + 0.62·fh)` = `(28,42.4)` 与 `(52,42.4)`，`rx = 0.50·fw = 8.0`、`ry = 0.36·fh = 7.2`；`amount = 0.08·fh·trapezius = 1.6·trapezius`；两侧同为 `out.y += amount·falloff(v)`。`+1` 时 `(28,42.4)`、`(52,42.4) → (0, +1.6)`（颈肩斜线下压 → 直角肩）、中轴 `(40,42.4)`、颈部支撑 `(34.56,34.4)`、下巴 `(40,30)` 位移为 0；`-1` 反向（上提、溜肩）。
  - 手臂（`arms`）：支撑中心 `(40 ± 1.05·fw, 30 + 2.00·fh)` = `(23.2,70)` 与 `(56.8,70)`，`rx = 0.50·fw = 8.0`、`ry = 1.05·fh = 21.0`；`amount = 0.14·fw·arms = 2.24·arms`；左 `out.x += amount·falloff(v_L)`、右 `out.x -= amount·falloff(v_R)`。`+1` 时 `(23.2,70) → (+2.24, 0)`、`(56.8,70) → (−2.24, 0)`（向内收 → 手臂变细）、半程 `(23.2,80.5) → (+1.26, 0)`、中轴 `(40,70)`、肩部支撑 `(21.6,49)` 位移为 0；`-1` 反向（变粗）。
- **质量不变量**：
  - 新四项同 `+1` / 同 `−1` 时位移最大模 3.1889（位于 `(22,49)`，来自肩宽），上界取 `0.30·max(fw, fh) = 6.0`；既有四项全开时上界仍为 `0.10·max(bw, bh) = 8.0`。
  - 八项同极值（既有四项取 1、新四项同取 ±1）最大模 4.9750（`+1` 档位于 `(24,68)`，分量 `(2.6492, −4.2109)`；`−1` 档最大 4.5892），仍低于两个上界。
  - 新四项在 0.5 像素网格上的逆映射最小步长：`+1` 档横向 0.2438（位于 `(27.5,49)`）、纵向 0.3292（位于 `(28,38.5)`）；`−1` 档横向 0.2441、纵向 0.3298，均 > 0.05，不折叠。
  - 支撑之外位移恒为 0，抽查点 `(40,10)`、`(40,26)`、`(70,49)`、`(-6,49)`、`(40,95)`、`(40,86)`、`(70,70)`、`(-6,70)`、`(40,54)`、`(30,30)`；颈部/肩宽/手臂三项不产生纵向位移，斜方肌不产生横向位移。
  - 新四项字段为 0 时，既有四项位移与图像结果与 v0.2.19 一致；`anchor = None`（未检测到人脸、蒙版不可用）时新四项为 0 且既有四项照常生效。
- **校验文案**：既有四项沿用 `[0, 1]` 与新四项 `[-1, 1]` 两套范围提示；非有限值统一「美体参数必须是有限数值」。
- **MCP**：`adjust_body` 的 `AdjustBodyParams` 扩到 8 个必填字段（`slim_body`/`slim_waist`/`slim_legs`/`long_legs` 范围 `[0, 1]`，`neck`/`shoulders`/`trapezius`/`arms` 范围 `[-1, 1]`），`params_json` 的 `body` 对象输出 8 个键；工具数量保持 23。
- **兼容性**：旧草稿/旧配方的 `body` 缺少新键时按 0 恢复（`#[serde(default)]`），旧 `adjust_body` 调用缺新字段仍按「参数解析失败」返回（必填语义与既有四项一致）。
- **测试契约**：
  - 新增 `tests/neck_engine_test.rs` 覆盖：八字段默认与 `is_identity`/`needs_anchor`、serde 缺字段恢复、新四项越界与非有限值文案、`neck_anchor` 推导（正常/零宽高返回 `None`）、四项各方向与幅度（上面「数值约定」的采样点，容差 5e-4）、特征互不牵动（每项在其它三项支撑点位移为 0）、`anchor = None` 时新四项为 0 而既有四项不变、八项叠加与线性相加、上界与 0.5 网格单调、支撑外零位移、`apply_body_shape` 保持尺寸/alpha/背景与恒等原样返回。
  - 新增 `tests/mcp_neck_test.rs` 覆盖：`adjust_body` schema 八字段的 `minimum`/`maximum`/`required`、八字段应用后 `get_image_state` 一致、越界拒绝且参数不变。
  - 新增 `tests/ui_neck_bar_test.rs` 覆盖：四控件 id/label/range/顺序（紧跟 `BodyLongLegs`）、有符号滑块换算与 `format_signed` 复用、8 行面板高度与宽度不变式。
  - 既有测试同步预改：`tests/body_engine_test.rs` 的 `disp`/`apply_body_shape` 调用补锚点参数；`tests/session_body_test.rs`、`tests/mcp_body_test.rs`、`tests/ui_body_bar_test.rs`、`tests/recipe_test.rs`、`tests/drafts_test.rs`、`tests/history_test.rs` 等涉及 `BodyShape` 字面量与 `body` JSON 的位置补齐 4 个新字段；测试基线由 795 增至 811。

### 4.34 美体页签扩展（v0.2.20）

- `src/ui/body_bar.rs` 的 `render` 在既有四行（瘦身/瘦腰/瘦腿/长腿，无符号 0–1，`fraction_from_unit`/`format_unit`）之后追加四行（颈部/肩宽/斜方肌/手臂，有符号 −1–1），复用 `src/ui/face_shape_bar.rs` 已有的 `fraction_from_signed`/`signed_from_fraction`/`format_signed`（步进 0.05），末尾仍为独占一行的「重置」按钮（`body-reset`，一次把八项清零）。
- `src/ui/control_row.rs`：`ValueField` 新增 `BodyNeck`、`BodyShoulders`、`BodyTrapezius`、`BodyArms`（插在 `BodyLongLegs` 之后、`MakeupLipstick` 之前），`ALL` 同步；id `body-neck`/`body-shoulders`/`body-trapezius`/`body-arms`；label「颈部」「肩宽」「斜方肌」「手臂」；`value_range` 返回 `(-1.0, 1.0, 0.05)`。
- 面板高度由 `panel_height(4)` 增至 `panel_height(8)`（新增四行滑块），仍走既有类别面板的滚动容器；行宽与轨道宽度不变式不变。
- `src/app.rs`：`field_value` 读 `params.body.*`、`value_from_fraction` 走 `signed_from_fraction`、`apply_field` 写回对应字段后调用 `App::set_body`（历史标签仍为「美体」）。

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
| 白平衡参数方向 | 色温 6500K 中性、越大越暖越小越冷；色调 0 中性、正洋红负绿 | 与 MCP 工具描述「higher is warmer, lower is cooler」一致，符合用户直觉 |
| 白平衡增益 | 色温近似色→RGB 增益并归一化到绿色增益 1；色调按 R/B 增、G 减的因子；中性参数直通不运算 | 色温/色调互不干扰、中性参数逐字节不变、调整不改变整体亮度 |
| 白平衡范围校验 | 引擎/会话拒绝 NaN、无穷与越界值（色温 2000–50000K、色调 -1–1）并返回错误 | 与曝光、裁剪的参数校验风格一致，防止界面与 MCP 传入非法值 |
| 自动白平衡 | 灰色世界假设，基于原图求均值，二分求解最接近的色温与色调参数 | 复用同一参数模型，结果可继续用滑块微调，非黑盒像素处理 |
| 调整栏控件分组 | 调整栏改为一排页签（曝光 / 白平衡），高 48px 不变 | 最小窗口宽度（预览列约 640px）下不溢出，曝光控件保持原样 |
| 工具定义唯一来源 | 工具名称/描述/参数 schema/执行语义集中在一份注册表，MCP 服务与 LLM `tools` 共用 | 避免 MCP 与对话两端行为漂移，测试可断言两端一致 |
| MCP 调整语义 | 与界面一致设为绝对参数（`EditSession`），每次返回 before/after 参数快照，另提供 `get_image_state` | 与「非破坏性、绝对参数」原则统一；AI 可先查状态再设目标值；`--mcp` 旧版直接改像素的行为废弃 |
| 结构化工具结果 | 全部工具返回 `{"ok": true, ...}` / `{"ok": false, "error": "..."}` JSON，失败标记 `isError` | 模型可据 `ok` 判断是否成功并据此重试或改口，比纯文本更可靠 |
| 应用内对话的调用路径 | 同进程内直接调用共享工具执行器，不经 stdio；外部客户端仍走 `--mcp` stdio | GPUI 进程与 `--mcp` 子进程不共享内存，stdio 方案无法让 AI 改动 GUI 的预览；共享定义与执行器保证语义一致 |
| LLM 协议 | OpenAI 兼容 Chat Completions（`tools`/`tool_calls`），`base_url`/`model`/`api_key` 可配 | 兼容 DeepSeek、OpenAI 及多数本地推理网关；不绑定特定厂商 SDK |
| LLM HTTP 客户端 | 基于 rustls 的 `ureq` 或 `reqwest`，禁用 native-tls | 跨平台无系统 OpenSSL 依赖；单二进制发布 |
| 对话循环上限 | 每次用户消息最多 8 次模型请求 | 防止模型反复调用工具导致无限循环与费用失控 |
| 测试离线化 | LLM 测试用 `127.0.0.1` 假 HTTP 服务与假模型/假工具，不访问外网 | 可重复、无密钥依赖、CI 友好 |
| 应用内对话与手动操作共享会话 | `App.session` 改为 `SharedSession`，对话工具执行器与界面共用同一 `EditSession` | AI 修改必须反映到预览与控件，手动修改也对 AI 可见 |
| 对话后台执行 | `ChatController::send` 在后台线程运行，完成后回界面线程更新状态并同步预览 | 网络请求耗时不可阻塞 GPUI 事件循环 |
| 文本输入实现 | 自建轻量 `TextInput` 实体实现 GPUI `EntityInputHandler`（参考 gpui 自带示例思路，不引入第三方组件库） | 支持中文输入法组合、无额外依赖、可控样式与可单测的纯状态 |
| AI 设置保存语义 | 只把用户输入值写入 settings.json，生效配置再由环境变量覆盖得到 | 环境变量不被固化为配置，提示清晰 |
| 内置对话改为按图片单会话 | 删除手动多会话管理与 UI，会话以图片路径为键（空串表示无图） | 修图场景对话依附当前图片，手动会话管理多余 |
| 旧 sessions.json 迁移 | 旧格式只保留原 active 会话并映射到空路径键 | 不丢当前用户历史，迁移简单 |
| 视觉输入默认开启 | `ModelProfile.supports_vision` 缺省 `true`，设置页可关闭 | 默认模型支持视觉；不支持时可关闭降级纯文本 |
| 图片上下文用缩略图 | 最长边 768 JPEG 质量 80 data URL；每轮结束脱水为纯文本 | 控制 token 与延迟，历史不堆积 base64 |
| get_image_preview 工具结果 | MCP 响应带 image 内容块；对话内移除 base64 并追加带图用户消息 | 模型迭代中可按需查看当前画面，且不把 base64 当文本塞进上下文 |
| 控制器图片消息脱水 | 每轮结束把 `UserWithImage` 转为 `User` | 下一轮会重新附带最新缩略图，避免历史重复携带旧图 |
| DSH 端到端驱动方式 | 假 OpenAI 兼容 SSE 服务 + `dsh --profile headless --patch`，测试默认门控（`RUSTPS_DSH_E2E=1` 才执行） | 离线可重复、不依赖真实 API Key；无 dsh 的开发机不失败；能真实穿过 DSH 的 MCP 客户端与工具调用链 |
| DSH 会话隔离 | 临时 `DSH_HOME` + 软链 `profiles`/`skills` | 测试不污染用户 `~/.dsh/sessions` 与真实配置 |
| 模型配置存储 | `settings.json` 新增 `models`（档案列表 + 当前选中 id），保存时同步写入 `llm` = 当前选中档案配置 | 既有 `LlmConfig` 结构体与 `llm_config_test` 等测试依赖三字段字面量，不能改 `Settings` 或 `LlmConfig`；同步 `llm` 让旧接口、旧配置文件与真实生效配置保持一致 |
| 模型档案默认与迁移 | 无 `models` 时由 `llm` 生成单个「默认」档案 | 已有用户升级后开箱即用，不丢配置 |
| 模型列表来源 | 直接调用 OpenAI 兼容 `GET {base_url}/models`，不内置模型目录 | 通用、不随厂商模型更新发版；失败时给出 HTTP 状态码与响应片段 |
| 切换模型的作用域 | 全局当前档案（非按会话保存），切换后立即作用于下一次请求并持久化 | v0.0.9 范围内 UI 清晰；按会话选择模型留待会话管理迭代（v0.0.11 起） |
| 模型选择界面 | 对话面板标题行模型按钮 + 内联展开菜单；设置页档案列表与「获取模型列表」列表 | 不引入第三方下拉组件依赖，纯 GPUI 元素可测 id 清晰 |
| SSE 流式输出 | OpenAI 兼容 `stream: true`，`SseAccumulator` 增量状态机逐行解析（文本增量回调 + tool_calls 分片按 index 合并） | 与主流网关兼容；解析纯逻辑可单测；工具调用分片是流式协议的标准形态 |
| 流式接口兼容 | `ChatModel::complete_stream` 带默认实现回退 `complete` | 既有只实现 `complete` 的假模型与测试无需改动 |
| 取消语义 | `should_cancel` 回调在请求前、流读取每行前后、工具执行前检查；取消时回滚本轮历史（`history.truncate(turn_start)`）与 steps，返回「已取消生成」 | 半截 assistant tool_calls 留在历史里会导致下一次请求被 OpenAI 兼容接口拒绝；回滚保持历史一致 |
| 流式 UI 与后台线程通信 | 后台线程经 `std::sync::mpsc` 发送 `Delta`/`Done` 事件，界面线程 `BackgroundExecutor::timer(30ms)` 轮询排空并刷新 | GPUI 前景任务不阻塞事件循环，无需引入通道 crate 或改执行器模型 |
| 界面流式显示 | `ChatState.streaming` 累积增量文本；忙时底部显示「停止」（`chat-cancel`） | 流式文本与最终消息解耦，取消/结束后统一清空再落最终消息 |
| 会话存储 | 配置目录 `sessions.json`（`ChatSessions` 列表 + 当前会话 id），消息携带执行步骤 | 与 `settings.json` 同目录，重启恢复历史；步骤让历史消息可展示操作记录 |
| 会话历史与控制器 | 切换会话用 `llm_history_from_session` 只重放 User / Assistant 文本（不重放工具步骤），自动前置系统提示 | 工具步骤不重复执行，避免把旧工具调用与结果错配；上下文干净 |
| 工具结果截断 | 超 12,000 字符保留头 4,000 + 尾 4,000，中间标记 `[TOOL RESULT COMPACTED FOR CONTEXT]` | 防止一次工具输出挤爆上下文窗口；保留首尾信息，纯字符估算不引入分词依赖 |
| 上下文裁剪 | 每次请求前 `trim_history` 以 24,000 字符为预算保留最新后缀，切点对齐 User 消息边界 | 不孤立的 Tool / Assistant 消息，保证 OpenAI 兼容接口接受的消息序列合法 |
| 取消回滚与裁剪兼容 | 取消时从历史末尾弹出到本轮 User 消息为止，而非按旧下标截断 | 裁剪可能丢掉旧消息使下标失效；按内容回滚更稳健 |
| 技能加载方式 | 系统提示只列 id 与描述，正文由 `use_skill` 工具按需读取（参考 dbx skill_tools 的按需技能模式） | 技能正文不占系统提示常驻上下文；技能较多时仍可控 |
| 技能工具注入条件 | 仅当控制器有技能时在工具列表追加 `use_skill`，默认仍为基础 MCP 工具（v0.0.17 起 11 个） | 既有工具数量断言与 MCP 协议保持不变；无技能时零开销 |
| 曲线参数模型 | 5 锚点（0/64/128/192/255），三个内点输出值 0..255 可调 | 保持 `EditParams: Copy`，UI 用滑块即可完成曲线调整，可离线精确断言 |
| 曲线插值 | 锚点间分段线性插值生成 256 项 LUT | 简单、确定、恒等时逐字节不变，性能好 |
| 曲线在色阶之后、滤镜之前 | 渲染顺序 …色阶→曲线→滤镜→降噪→锐化 | 色阶先拉伸动态范围再由曲线塑形，滤镜/细节作用在最终色调上 |
| 曲线页签两行 84px | 轨道 64px、数值 44px、重置按钮 | 6 个页签下仍满足最小窗口宽度预算 |
| 降噪算法 | 3×3 邻域均值按强度混合 | 实现简单、确定性好、可离线断言，不引入第三方依赖 |
| 锐化算法 | 基于 3×3 邻域均值的反锐化掩膜（USM） | 常见直观，强度 0 为精确恒等 |
| 细节在滤镜之后 | 渲染顺序 旋转→裁剪→曝光→白平衡→色阶→滤镜→降噪→锐化 | 降噪/锐化作用在最终成像上，避免被色阶/滤镜放大 |
| 细节页签单行紧凑布局 | 轨道 56px、数值 44px、重置按钮 | 5 个页签下仍满足最小窗口宽度预算 |
| 记忆存储 | 配置目录 `memory.json` 的 `notes` 文本，按行拆条注入系统提示 | 纯文本文件便于用户直接编辑，与 settings/sessions 同目录；无需额外依赖 |
| 设置页记忆保存 | 随「保存 AI 设置」一并保存记忆文本，并立即 `set_memory` | 与现有保存交互一致，不新增独立按钮与分类 |
| 撤销历史存放位置 | `EditHistory` 放在 `EditSession` 内，随参数 setter 自动记录 | AI/MCP 与手动修改共用同一历史，撤销覆盖全部来源；引擎层纯逻辑可单测 |
| 拖拽合并方式 | `begin_interaction`/`end_interaction` 交互区间，期间 setter 不单独记历史 | 一次拖动只产生一条记录，避免每帧一条淹没历史 |
| 撤销参数比较 | 直接比较 `EditParams` 派生 `PartialEq`（f32 精确相等） | 参数按绝对校验值写入，不累加，精确相等可靠；无需 epsilon |
| 撤销后新编辑 | `record` 清空重做栈 | 标准编辑语义；避免重做栈与新分支不一致 |
| 撤销与 AI 忙碌 | `is_busy` 期间忽略撤销/重做 | 避免与后台生成中的 AI 修改交错，产生难以解释的状态 |
| 输入框内快捷键 | 文本输入框自行处理撤销重做并阻止冒泡，全局动作不触发 | 不破坏用户输入体验 |
| 撤销历史上限 | 50 条，超过丢弃最旧 | 参数快照很小，但避免无限增长 |
| 滤镜作为渲染末段参数 | `filter: FilterPreset` 存于 `EditParams`，渲染时最后应用 | 统一撤销/保存/MCP 参数视图，滤镜可被 AI 与撤销覆盖 |
| 滤镜实现位置 | 纯函数模块 `src/engine/filter.rs` 直接逐像素处理 `RgbaImage` | 无依赖、结果确定、便于单测，不改变尺寸 |
| 滤镜 UI 复用调整栏页签 | 新增「滤镜」页签与 `filter_bar.rs` 按钮组 | 与曝光/白平衡控件同层，最小窗口宽度预算可控 |
| MCP 工具扩展方式 | 新增独立 `apply_filter` 工具，工具数量断言改为动态比较 | 不破坏既有工具语义；测试不再因工具数量增长误报 |
| 色阶公式与范围 | 输入黑场/白场归一化 + gamma 幂变换（`x^(1/gamma)`），默认 (0,255,1.0) 恒等 | 经典色阶语义，便于用户理解；默认参数逐字节不变保证无回归 |
| 色阶与滤镜的渲染顺序 | 旋转→裁剪→曝光→白平衡→色阶→滤镜 | 色阶属于基础影调调整，滤镜为末段风格化效果 |
| 自动色阶取原图统计 | `Levels::auto_from(&original)` 取 RGB 通道 min/max | 与自动白平衡一致（都基于原图），结果确定可复现；范围固定、可撤销 |
| 色阶页签两行布局 | 色阶页签时调整栏高度为 84px，其余页签 48px | 三滑块+两按钮单行会超出最小窗口 644px 预览列宽，两行满足宽度预算 |
| 历史标签由前后参数推导 | `describe_change(before, after)` 不存储标签，`EditHistory::entries` 导出时现算 | 不改变 `record` 签名与既有测试；撤销/重做/跳转后标签天然稳定 |
| 历史跳转方式 | `EditSession::jump_to` 循环调用 `undo`/`redo` 到目标下标 | 与撤销/重做严格共用同一历史栈，不新增第二条状态来源 |
| 历史面板样式 | 居中弹窗（与设置弹窗一致的遮罩），宽 380、最大高 460，列表滚动 | 复用现有弹窗交互习惯；条目数多时可滚动，不挤压主界面 |
| Esc 关闭优先级 | 设置弹窗 → 历史面板 → 裁剪模式 | 当前最上层弹窗先响应，避免误触裁剪逻辑 |
| 上下文压缩方式 | 历史估算超过 24000 字符时调用当前模型把较早消息压成中文摘要，替换为带前缀的系统消息，保留最近约 14000 字符 | 纯截断丢失早期修图参数与用户偏好；摘要保留关键上下文，长度可控 |
| 摘要位置与保护 | 摘要 `System` 置于系统提示之后（`history[1]`）；`trim_history` 保护开头连续系统消息 | 模型对系统角色权重高；多次压缩后新摘要替换旧摘要，不累积 |
| 摘要失败回退 | 摘要请求失败或返回空文本时忽略摘要、退回 `trim_history` 直接裁剪 | 摘要不应阻断正常对话；失败时可预期地降级 |
| 压缩切点对齐用户边界 | `compaction_cut_index` 从预算切点向后找第一条用户消息；找不到则不做摘要压缩 | 保留后缀以用户消息开头，避免孤立工具结果或半截工具调用 |
| 摘要消息不持久化 | 摘要只存在控制器内存历史中，不写入 `sessions.json` | 避免把生成摘要误当用户消息持久化；重新打开会话按需重新压缩 |

| 抠图算法选型 | 边框参考色 + 4 邻域连通扩散（容差阈值）+ 可选盒式羽化，纯 Rust 实现 | 无模型依赖、离线可测、结果确定；符合「背景与边框连续相似」的常见照片场景 |
| 抠图只改 alpha | RGB 三通道保持不变，背景像素仅 alpha 置 0 | 非破坏性：关闭抠图或调整参数不损失原始颜色；PNG/WebP 保留透明 |
| 抠图存储与渲染位置 | `EditParams.cutout`，渲染流水线最后一步 | 统一撤销/重做/MCP/保存参数视图；颜色调整不受 alpha 影响 |
| 抠图页签布局 | 两行（84px）：第一行启用/重置按钮，第二行容差+羽化滑块，轨道 48px、数值 36px | 7 个页签下仍满足最小窗口 644px 宽度预算 |
| 擦除修复算法 | 区域按到区域外的最小 4 邻域步数分层，逐层取已知 4 邻域通道均值（四舍五入） | 纯 Rust 无模型依赖、离线可测、结果确定；适合小区域瑕疵修补 |
| 擦除在渲染流水线中的位置 | 裁剪之后、曝光之前；`EditParams.erase` 为单个可选区域（保持 `EditParams` 为 `Copy`） | 坐标系与显示图像一致；修复后的像素随全局影调一起调整 |
| 擦除区域随旋转/裁剪清除 | `set_rotation` 与 `set_crop` 变化时把 `erase` 置 None | 区域坐标相对旋转裁剪后的图像空间，尺寸或坐标空间变化后旧区域语义不再成立 |
| 擦除交互复用裁剪选区 | 工具条「修复」进入擦除模式，画布拖拽复用 `crop_tool::selection_from_drag`/`selection_overlay` | 不新增选区算法，交互与裁剪一致、易于理解；无新增依赖 |
| 影调映射公式 | 亮度加权：阴影用 (1−Y)² 权重、高光用 Y² 权重，各乘 0.5 系数；再按比例缩放 RGB 保持色相（Y=0 时三通道取 Y2） | 简单确定、单调、离线可测；避免直接改通道造成偏色 |
| 影调在渲染流水线中的位置 | 白平衡之后、色阶之前 | 影调是全局亮度映射，先于色阶/曲线等人工色调调整 |
| 影调页签布局 | 两行 84px：阴影、高光各一行，第二行带「重置」；轨道 48px、数值 36px | 8 个页签下总宽 614px ≤ 644px 的最小窗口预算；滑块宽度统一便于对齐 |
| 区域蒙版算法 | 每层一个 `RegionLayer`，矩形/椭圆用像素中心有符号距离生成 alpha（`clamp(d/feather+0.5)` 线性羽化），反选取 `1-alpha` | 纯 Rust 无模型依赖、离线可测、结果确定；可平滑过渡且易于扩展 |
| 局部调整实现方式 | 每层对整图副本复用既有曝光/白平衡公式，再按 alpha 混合（`round(src + (adj - src) * alpha)`），alpha 通道不变 | 复用已验证的曝光与白平衡实现，局部效果与全局一致；`alpha==0/1` 精确保持/替换 |
| 区域层存储与固定数量 | `EditParams.regions: [RegionLayer; 4]`（Copy），渲染顺序在滤镜之后、细节之前 | `EditParams` 保持 `Copy` 不破坏既有测试；先色彩后细节与局部修饰顺序自然 |
| 本机推理依赖 | `tract-onnx` 0.22（纯 Rust、无 C 依赖）离线 CPU 推理，模型 `include_bytes!` 内嵌并在进程内缓存推理计划 | 跨平台、不引入 C 工具链、离线可用；两个模型合计约 0.7MB，可随单二进制分发 |
| 人脸检测模型 | YuNet 2023mar（640×640 固定输入，5 关键点），置信度阈值 0.9、NMS IoU 0.3 | 模型小、速度快、Apache-2.0；5 关键点为后续美颜与变形提供锚点 |
| 人像分割模型 | MediaPipe selfie_segmentation（256×256 输入、256×256 概率输出，中心对齐双线性上采样回原尺寸） | 约 0.46MB、Apache-2.0、输出即 0..1 概率；贴合自拍人像场景 |
| 皮肤蒙版算法 | YCbCr 颜色阈值规则（Y ≥ 60、Cb ∈ [77, 127]、Cr ∈ [133, 173]），纯 Rust | 无需模型、离线确定；作为 v0.2.3 肤质美颜的基线掩码，后续可叠加人像分割 |
| 区域与几何变更 | 旋转角度变化或裁剪变化时清空全部区域层（与擦除一致） | 区域坐标相对旋转裁剪后的图像空间，几何变化后旧区域语义不再成立 |
| 区域页签布局 | 三行 112px；页签按钮内边距收紧 `px_1()`；9 个页签 388px + 内容 212px + 边距 44px = 644px | 9 个页签下仍满足最小窗口 644px 宽度预算 |
| 输入框剪贴板实现 | 在 `TextInput` 自行处理 Ctrl/Cmd+A/C/X/V，使用 GPUI 内置剪贴板 API（`read_from_clipboard`/`write_to_clipboard`），不引入 arboard | GPUI 不自动提供剪贴板能力；复用 GPUI 无需新增依赖；设置页与对话输入框共用同一组件，一处修复全局生效 |
| 文本选区模型 | `TextInputState` 增加 `anchor`，选区为 `anchor` 与 `cursor` 之间的升序区间；无选区 `anchor == cursor` | 与常见编辑器一致；无选区时既有测试行为完全不变 |
| 粘贴清洗 | 单行输入：`\r\n`/`\r`/`\n` 替换为空格、移除其它控制字符 | 避免多行或控制字符破坏单行布局，贴近浏览器单行输入行为 |
| 应用图标资源与嵌入 | 矢量 SVG 为源、`tools/gen_icon.py`（仅标准库）生成 PNG/ICO 并入库；运行时 `include_bytes!` 内嵌 PNG；Windows exe 图标由 `build.rs` 在能定位 windres 时链接 | 离线可复现、跨平台一致；找不到资源工具链时跳过而不阻断构建（本机交叉编译有 `x86_64-w64-mingw32-windres`） |
| 皮肤蒙版来源 | 肤质美颜直接复用 `portrait::skin_mask`（YCbCr 阈值）作为作用区域 | 不依赖模型权重、离线确定、测试可控；后续版本可替换为人像/人脸分割 |
| 美颜 pass 顺序 | 磨皮→祛斑→美白→肤色，每个 pass 读写独立副本，仅改 `mask == 255` 像素 | 先平滑再补瑕疵最后调色，避免美白后目标被磨皮淡化；逐 pass 确定可测 |
| 美颜在流水线中的位置 | 细节之后、抠图之前 | 肤质修整在全局色调与锐化降噪之后、背景透明化之前 |
| 页签内边距收紧 | `tab_button` 内边距 4px→2px（`px_0p5()`），10 个页签总宽 390px | 容纳第 10 个「美颜」页签后仍满足 644px 最小窗口宽度预算（总计 642px） |
| 美颜页签布局 | 三行 112px 两列：磨皮/美白、肤色/祛斑、一键美颜/重置；轨道 28px 数值 36px | 与区域页签同高保持调整栏稳定；一屏展示全部四个参数与预设入口 |
| 脸型变形算法 | 位移场累加 + 整图双线性重采样：脸颊控制点定向位移、双眼径向放大、鼻尖水平挤压、下巴纵向拉伸 | 纯函数离线可测、无外部依赖、结果确定；一次重采样避免多次插值模糊 |
| 脸型参数模型 | `EditParams.face_shape: FaceShape`（Copy），渲染时对当前像素实时检测人脸后变形 | 绝对参数语义、保持 `EditParams` 为 Copy；不持久化中间人脸数据 |
| 脸型与美颜的渲染顺序 | 美颜之后、抠图之前 | 先磨皮后液化符合美颜流程；抠图在最终脸型结果上做边框判定 |
| 11 个页签的宽度预算 | 所有页签按钮内边距 2px→0（`px_0()`），页签总宽 384、内容 208、总宽 636 ≤ 644 | 增加第 11 个「脸型」页签后仍满足 1024 最小窗口的 644px 宽度预算 |
| 图标组资源用数字 ID 1 | `assets/app.rc` 写 `1 ICON "icon.ico"` | GPUI Windows 平台用 `MAKEINTRESOURCE(1)` 加载图标并写入窗口类 `hIcon`，命名资源取不到，任务栏会回退默认图标 |
| SSE 控制帧忽略而非报错 | `choices` 为空数组或 `null` 的帧直接跳过 | OpenAI 兼容网关普遍在流尾发 usage-only 帧；按错误处理会中断本已成功的流 |
| 流式 `error` 载荷透传 | 载荷含 `error` 时报「LLM 流式响应错误：{摘要}」（截断 200 字符） | 服务端以 200 + 错误帧返回时（如不支持图片输入）用户能看到真实原因而不是解析错误 |
| 图片失败提示只做文案追加 | `vision::failure_hint` 纯函数 + `app.rs` 对错误 `map_err` | 不改动控制流与历史、可离线单测；网络类错误不误导为视觉问题 |
| 显式保存而非自动保存 | 标题栏保存按钮 + Ctrl/Cmd+S 弹另存为对话框，默认名 `{stem}-edited.png`，不写原图 | 用户预览满意后再保存，避免误覆盖原图；与主流修图软件一致 |
| 保存实现复用 | 新增 `engine::save_rgba`，MCP 保存与界面保存共用 | 保存行为与 JPEG 转换规则一致，避免两处漂移 |
| 编辑控件迁入左侧栏 | 左侧图标轨道（68px）+ 类别面板（340px），类别 = 基础/调色/细节/人像/区域/修复/裁剪 | 按钮分组精简、与醒图/美图秀秀等修图软件一致；去除顶部工具条与底部调整栏的分散布局 |
| 撤销/重做放入标题栏、移除历史面板 | 标题栏图标按钮 `titlebar-undo`/`titlebar-redo`；移除 `history_panel` 与 `history_open` | 用户明确要求 undo/redo 放最上面、历史不需要；引擎历史数据保留供后续扩展 |
| 模式操作进入类别面板 | 裁剪/修复/区域类别同时进入对应画布模式，确认/取消与提示在面板内 | 左侧类别与画布模式状态一致，避免顶部工具条再单独占一行 |
| 保存路径选择 API | 使用 GPUI 内置 `prompt_for_new_path`，不引入 rfd 等依赖 | 无新增依赖、跨平台行为与打开对话框一致 |

---

| 输入框鼠标操作 | 自绘上下文菜单（`deferred + anchored`）+ `click_count` 分派双击/三击 | gpui 0.3 无原生菜单；保持零新增依赖与 Windows 通用控件习惯 |
| 面板行布局 | 新增 `control_row` 统一单列行（标签 56/滑块 188/数值 56），删除各 bar 的轨道与数值宽度常量 | 用户要求每行一个动作、滑块用足宽度；集中几何常量便于测试 |
| 数值手动输入 | 点击数值切换为共享 `Entity<TextInput>`，`parse_number` 校验后走与滑块相同的 setter | 避免每个参数常驻输入框造成拥挤，提交路径与滑块一致保证撤销语义统一 |
| 撤回图片回退 | `EditSession::checkpoint/restore_checkpoint`（params + 撤销栈快照），按用户消息下标存快照 | 需要连带回退撤销历史，仅回退 params 会让重做栈残留该轮改动 |
| 聊天消息复制 | 每条消息的复制按钮写入剪贴板（gpui 无只读可选中文本元素） | 零新增依赖前提下满足「文字可复制」；局部拖选需引入富文本选择机制，成本不划算 |
| 推理内容显示 | 解析 `reasoning_content`/`reasoning`，新增带默认实现的 `complete_stream_with_reasoning` 与 `push_line_with_reasoning` | 不改动既有 trait 方法与测试 Fake 的签名，向后兼容 |
| 模型请求上限 | `settings.json` 顶层 `max_model_requests` + 控制器实例字段（默认常量 8） | `Settings`/`LlmConfig` 被既有测试以字面量构造不可加字段；伴生函数模式保留其它键 |
| 侧栏收折 | App 布尔状态 + `layout.rs` 纯函数计算列宽，不持久化 | 布局可预测且可单测；会话级状态无需落盘 |
| AI 面板位置 | `chat_panel` 作为主内容行（`flex_row`）子元素放在预览列之后 | 根容器是 `flex_col`，直接挂到根上会落到画布下方并靠左；`body_columns` 纯函数固定列顺序并可单测 |
| 草稿存储 | 新增 `src/drafts.rs` 与 `drafts.json`（参数快照 + 会话消息 + 时间戳），每步自动保存，独立草稿条目 | 对话跟随草稿而不是图片路径；直接打开图片得到空白对话；`SessionMessage` 不可加字段故直接复用其结构 |
| 参数序列化 | 引擎参数类型补 serde 派生（保持 `Copy`），恢复走 `EditSession::restore_params` 统一校验 | 草稿需要完整参数快照；校验失败不改状态，避免坏数据污染会话 |
| 文本框选区高亮 | 显式调用 `ShapedLine::paint_background`（gpui 的 `paint` 不绘制 `TextRun.background_color`） | 选区状态本就正确（Ctrl+C 可用），仅缺背景绘制；零依赖、几行修复 |
| 拖选越界 | 拖拽期间用 `window.on_mouse_event` 监听移动/松开，行内索引仅按 x 计算并两端钳制 | 元素级 `on_mouse_move` 只在指针位于元素上时触发；窗口级监听是 gpui 官方示例的惯用做法 |
| 美颜算法 | YCbCr 软皮肤蒙版 + 双边保边平滑 + 亮度/色度分离（美白改 Y、肤色改 Cb/Cr、祛斑仅限小幅暗斑） | 替代硬二值蒙版与盒式均值，保住五官与边界，避免把五官当斑点提亮导致「变形」 |
| 脸型变形位移场 | 椭圆/带状有界支撑 + 关键点间距定标 + 单调（不折叠）位移场 | 旧实现的径向气泡覆盖五官、瘦鼻中线符号跳变、下巴整块平移导致「一调就扭曲」；支撑随脸大小自适应并保证逆映射严格单调 |
| 瘦鼻收缩 | 绕鼻轴水平线性收缩 `−(px − n.x)·A·falloff` | 在 `px = n.x` 处连续，无中缝 |
| 大眼放大 | 椭圆支撑（rx 0.28d、ry 0.24d）、最大约 1.28 倍 | 只覆盖眼裂，不再波及眉毛和鼻梁 |
| 下巴伸缩 | 嘴线以下、下巴线为峰值的纵向场 + 横向门 | 嘴部不动，只有下颌被拉长/收短 |

| 美体定位 | 基于人像分割蒙版包围框（阈值 0.5）按身高比例分区（肩 0.18h、腰 0.37–0.45h、髋 0.55h、腿 0.62–0.94h） | 现有人像分割模型已内嵌，无需新增姿态模型或依赖；比例分区对不同身高自适应 |
| 美体位移场 | 水平特征：横向 falloff + 纵向 smoothstep 门控的向内收缩；长腿：以下摆为锚点的纵向拉伸 `−A·max(0, bottom−py)·g`，包围框外位移为 0 | 全字段有界且逐行逐列单调（不折叠）；脚部锚定不下垂，背景在支撑外不动，不溢出画布 |
| 美体与脸型/抠图的渲染顺序 | beauty → face_shape → body → cutout | 身体变形不改头部区域；抠图在最终形态上判定背景；人脸检测仍只做一次 |
| 美体参数上限 | 四个参数 [0,1]、步进 0.05；合成最大位移不超过人物包围框最大边长的 10% | 与既有美颜/脸型参数风格一致；测试以此作为有界性断言上限 |

| 妆容定位 | 基于人脸 5 关键点的椭圆软蒙版（口红/腮红/眼影/修容/高光）+ 皮肤权重限制 | 复用既有 YuNet 关键点与 `soft_skin_weight`，无新增模型依赖；非皮肤（背景/牙齿/灰色）不被染，五官位置由关键点自适应 |
| 妆容叠色 | 口红/腮红/眼影/高光为朝目标色线性混合，修容为亮度乘法压暗，按固定顺序叠加 | 目标色与系数固定可测；混合式保持皮肤纹理与明暗，不盖平画面 |
| 背景虚化 | 人像分割软蒙版 + 可分离盒式模糊（滑窗 O(w×h)）+ 按蒙版合成 | 只虚化背景、人像逐字节不变；无需新模型；大图半径封顶 24 控制耗时 |
| 背景虚化半径 | `0.02 × max(w,h) × strength` 四舍五入，封顶 24 | 与分辨率成比例（大图虚化足、小图轻）；强度 0 恒等；便于单测 |
| 妆容/虚化渲染顺序 | beauty → makeup → face_shape → body → background_blur → cutout | 妆容在变形前按原始关键点着色；背景虚化在形态固定后按最终人像蒙版判定；抠图最后清理背景 |

| 配方内置 | 5 个内置配方（自然/精致/甜美/立体/影棚）覆盖五项人像参数，取值为 0.05 步进的绝对参数 | 一键出片需要可预期的固定组合；不做自定义配方编辑与持久化，避免新增配方管理界面与文件格式 |
| 配方套用原子性 | `EditSession::apply_recipe` 一次写入五项人像参数并记一条历史 | 一次点击可一次撤销；复用历史与 `describe_change` 标签，不引入新状态 |
| 配方页签 | 人像分类末尾新增「配方」页签，5 个全宽按钮 + 「重置人像」 | 与既有单列控件一致，不使用数值输入；重置一次覆盖全部人像功能 |
| 配方 MCP 工具 | 新增第 23 个工具 `apply_recipe(recipe)`，参数为配方标识字符串 | 对话中一句话即可套用整套人像配置，字符串标识便于模型选择 |
| 预览缩放控件 | 状态栏右侧单行小按钮（原图 / − / 百分比 / + / 适应 / 1:1）与全局快捷键 Ctrl+=、Ctrl+-、Ctrl+0、Ctrl+1 | 不新增浮层或菜单，缩放随时可用；同时绑定主键盘 `=` 与小键盘/Shift 的 `+`（`ctrl-+`）覆盖两种按键习惯 |
| 缩放锚点 | 按钮与快捷键以视口中心为锚点；滚轮保持以鼠标位置为锚点 | 键盘/按钮操作没有明确鼠标指向，中心缩放符合直觉；滚轮原位缩放不丢失焦点 |
| 原图对比 | 状态栏「原图」按钮切换显示 `EditSession` 原图（纹理缓存比较标记 + 画布角标） | 复用现有原图，不新增保存/加载逻辑；角标避免用户误以为编辑丢失 |
| 拖放打开 | 根元素 `on_drop<ExternalPaths>`，按扩展名白名单取首个图片，复用 `open_image_from_path` | 与文件对话框共用打开与失败处理；白名单过滤避免把文档/文件夹当图片打开 |
| 打开失败文案 | 统一中文「打开文件对话框失败：」「打开图片失败：」 | 与其余界面文案一致，状态栏可直接显示 |

| 批量处理位置 | 批量逻辑放独立模块 `src/batch.rs`（纯函数），界面与后台调度放 `src/app.rs` + `src/ui/batch_ui.rs` | 便于离线单测；复用现有 `EditSession`/`save_rgba`，不引入新依赖 |
| 批量参数来源 | 二选一：当前编辑参数或 5 个内置配方（`BatchSource`） | 覆盖「同一风格套一批」的主要需求，不做自定义参数文件 |
| 批量输出命名 | 输出目录 + 原文件名主干 + 规范化后缀 + 原扩展名（默认 `_edited`） | 避免覆盖原图；保留扩展名与编码格式；后缀清理非法字符防止路径穿越 |
| 批量执行方式 | 后台线程逐张处理，channel 回传进度与结果，支持取消 | 界面不卡顿；取消在下一张前生效 |
| 批量取消语义 | 取消后停止后续图片，已处理完成的保留并计入报告 | 简单可预期；报告区分「完成」与「已取消」 |
| 批量失败处理 | 单张失败记录错误并继续后续图片；输出目录创建失败则整体报错 | 一张坏图不拖垮整批；目录不可用时尽早告知 |

| 口红定位 | 嘴部 ROI 按 Cr 中位数寻找唇色像素，加权质心 + 2σ 半径拟合椭圆；覆盖率不足回退几何椭圆 | 关键点嘴位常偏高偏窄；按实际唇色拟合让口红落在嘴唇上，无红唇的纯肤色图仍走几何回退，既有行为可测 |
| 美白蒙版 | 肤色阈值外扩 10 像素线性过渡 + Cr−Cb 间隙约束 + 短边自适应羽化（短边/112，2–24 px，二维前缀和实现 O(w×h)） | 硬阈值在阴影/去饱和皮肤成块为 0 导致美白斑驳；间隙约束排除中性灰；自适应羽化平滑边界；前缀和使 1773×2364 美白从约 34 秒回到约 1 秒 |
| 五官力度 | 大眼半径 0.28/0.24→0.34/0.30、幅度 0.22→0.45；瘦鼻半径 0.30→0.34、幅度 0.40→0.50 | 原参数在真实人脸上变化过弱；增强后仍满足特征隔离与 8% 位移上限 |
| 下巴变形 | 纵向门 0.85h 起、1.00h 峰、1.50h 止，幅度 0.04h、半宽 0.55w | 旧门从嘴线起步且幅度挤在 0.15h 内，拉伸达 2.1 倍并带动嘴唇；新门在嘴线下方、斜率限在 0.55–1.45 |

| 面部轮廓参数 | 脸型新增颧骨/人中/下颌线/眉形四个 -1..1 字段（默认 0），与既有 4 项共用位移场 | 同属液化工序，可一次撤销、一个工具和页签；默认 0 保持旧行为，旧草稿与配方兼容 |
| 轮廓位移场 | 颧骨/下颌线左右成对椭圆横向位移；人中/眉形椭圆纵向位移，全部叠加进既有位移场 | 沿用有界光滑 falloff，特征隔离且便于单测验证；不引入新的形变模型 |

| 眼部精修位移 | 六项眼部参数落在 `face_shape` 的同一位移场（眼距/开眼角/眼尾为定向位移，眼睑下至为纵向位移，卧蚕/眼袋为带状椭圆径向伸缩） | 与脸型其余 8 项共享校验、历史、配方与 MCP 字段，一次渲染完成；带状径向伸缩可表达「加厚/减薄」而无需新机制 |
| 眼部幅度与无折叠约束 | 眼距 0.08·d、开眼角 0.05·d、眼尾 0.06·d、眼睑下至 0.05·d、卧蚕 0.45·ry、眼袋 0.30·ry，并把眉形支撑上移到 `BROW_OFFSET=0.22`、幅度调到 `BROW_AMOUNT=0.07` | 六项全取极值时逆映射最小步长仍 > 0.05（正值 0.0756、负值 0.0608），不会折叠；眉形原支撑落在帽檐上导致抬眉看不出，上移并加幅后眼上方可见 |
| 卧蚕/眼袋用窄带径向位移 | 卧蚕/眼袋分别在 `eye.y + 0.20·d` 与 `+0.32·d` 的椭圆带上做正负径向伸缩 | 与眼睑下至/大眼叠加时保持无折叠；窄带幅度天然小于大范围位移，属细腻级参数，明显度由妆容（v0.2.21）补足 |
| 眼距按左右眼椭圆成对位移 | 左右眼各一个椭圆，`out.x += amount·(falloff(v_R) - falloff(v_L))` | 单一参数即可对称地改变两眼距离，且中线两侧位移相反、不影响鼻与嘴 |
| 眼尾/开眼角用绝对点位 | 内/外眼角点位由两眼中心按 `OFFSET·d` 推算（不依赖关键点顺序或额外检测） | 5 关键点只有双眼中心，无需新增检测；点位随眼距缩放，自适应不同人脸大小 |

| 鼻翼成对位移 | 鼻尖两侧各 `0.30·d` 处为椭圆中心、`0.22·d × 0.16·d` 支撑，按 side 正负反向外推 | 与鼻翼解剖位置对齐、左右对称；鼻尖中线位移为 0，避免鼻头整体平移 |
| 鼻梁纵向位移 | 鼻尖椭圆 `0.34·d × 0.38·d` 纵向位移，正值下移（拉长） | 只拉长鼻部不动嘴；幅度 0.05·d 与既有瘦鼻同量级 |
| 嘴角上扬 | 两嘴角圆支撑（半径 0.20·d）纵向位移，正值上移；不产生横向位移 | 嘴角上扬是纵向动作；圆支撑避免牵动鼻与下巴 |
| 唇厚 | 嘴中点椭圆 `0.45·d × 0.14·d` 以 `oy` 系数向外扩张，中点与嘴角位移为 0 | 上下唇分别向两侧增厚、唇线中心不动；窄带横向支撑避免影响脸颊 |
| 鼻唇四项幅度 | 最大分量 ≤ 0.96（鼻翼），全部 18 项同 ±1 上界 2.8485 < 3.2；0.5 网格逆映射步长 > 0.29 | 与既有脸型同量级；无折叠可按参数组验证，跨组叠加只验上界 |

| 额头/发际线/颅顶门设计 | 纵向 smoothstep 门 × 横向 falloff 门（额头峰 0.04h、下界 0.20h、上界 -0.35h；发际线中心 0.06h、半高 0.10h；颅顶峰 -0.18h、下界 -0.02h、上界 -0.50h），正值上移，不依赖眼距 | 三项同为纵向位移，用门控区分前额/发际线/头顶；额头下界在眉上（0.20h）、脸部之下，保证五官不动；发际线窄带与额头不同宽，避免叠加折叠 |
| 太阳穴椭圆支撑 | 左右椭圆中心 `(face.x - 0.06w, face.y + 0.24h)` 与 `(face.x + 1.06w, face.y + 0.24h)`，rx `0.20w`、ry `0.14h`，横向位移，正值内收 | 与颧骨/下颌线同形制但位置更高；不动眼中心、鼻尖与嘴 |
| 发际线与额头幅度 | 额头 `0.04h`、发际线 `0.02h`、太阳穴 `0.04w`、颅顶 `0.045h`；新 4 项同 ±1 最大分量 2.4722、0.5 网格逆映射最小步长 0.1683；全部 22 项同 ±1 最大 2.8485 < 3.2 | 保证无折叠与上界；与既有脸型同量级，自拍照上约 12–26px 可辨 |

| 颈肩四项锚点 | 新四项只用最大人脸框（`NeckAnchor`：脸心 x、下巴线、人脸宽高），既有四项仍用人像蒙版包围框 | 自拍/半身像里人像包围框常被手臂、包带撑宽，按身体宽高归一会把颈部算到肩膀上；以人脸框推出下巴线与脸宽更稳定，且项目已有本机人脸检测 |
| 无人脸时降级 | 未检测到人脸（或蒙版不可用）时新四项位移恒为 0，既有四项照常生效，不报错 | 与妆容/脸型页签的既有降级策略一致，避免无脸图片出现整幅拉伸 |
| 肩宽/颈部/手臂方向 | 成对椭圆支撑相向或相背位移（颈部与手臂正值内收、肩宽正值外扩），中轴位移恒为 0 | 与脸型页签的太阳穴/颧骨同一套做法：只动轮廓边缘，身体中轴与五官不受牵动 |
| 直角肩写法 | 只在颈肩斜线区域做纵向位移（正值下压），不引入蒙版边缘检测 | 蒙版轮廓受手臂姿势影响大；纵向位移即可复现「斜方肌压低、肩线变平」的观感，且与横向三项互不串扰 |
| 手臂支撑纵向半径 | `ARM_RADIUS_Y = 1.05`（fh），支撑纵向覆盖下巴下 0.95–3.05 倍脸高 | 手臂支撑中心在下巴下 2 倍脸高处，半径 0.62 时半身/自拍画面里只剩最下方一条带；加大到 1.05 后仍以肩宽支撑中心刚好落在支撑之外（`v = 1.04 > 1`）为界，保持四项互不牵动，同时画面内手臂可辨 |
| 颈肩四项幅度 | 新四项同 ±1 最大位移 3.1889（上界 0.30·max(fw,fh)=6.0），八项同极值最大 4.9750（上界 8.0）；0.5 网格逆映射最小步长 0.2438 | 既有四项上界不变，新增项按人脸尺寸归一；保证不折叠、有界，且自拍上强档可辨而不过度 |

### 3.46 妆容增强（v0.2.21）

- **引擎（`src/engine/makeup.rs`）**：`Makeup` 新增 `double_eyelid`、`brows`、`nose_shadow`、`hairline_shadow`、`contacts` 五个 `f32` 字段（`[0, 1]`，默认 0，`#[serde(default)]`），共 10 项；`is_identity` 与 `validate_makeup` 覆盖 10 项（越界文案 `{name} {value} 超出允许范围 [0, 1]`，名称「双眼皮强度」「眉毛强度」「鼻影强度」「发际线阴影强度」「美瞳强度」；非有限值仍为「妆容参数必须是有限数值」）。
- **预设**：新增 `PRESET_DOUBLE_EYELID = 0.35`、`PRESET_BROWS = 0.30`、`PRESET_NOSE_SHADOW = 0.25`、`PRESET_HAIRLINE_SHADOW = 0.20`、`PRESET_CONTACTS = 0.30`，`Makeup::preset()` 返回 10 项；内置配方的五项新字段为 0.0，既有配方不变。
- **几何与常量**（基准 `FACE x=20,y=10,w=40,h=48`，眼 `(30,30)/(50,30)`、`d=20`、鼻 `(40,38)`、嘴中点 `(40,50)`）：双眼皮每眼 `[e.x, e.y - 0.20·d, 0.30·d, 0.07·d]`（`EYELID_OFFSET_Y/RX/RY/FACTOR 0.45`）；眉毛每眼 `[e.x, e.y - 0.34·d, 0.36·d, 0.12·d]`（`BROW_* 0.50`）；鼻影两侧 `[nose.x ± 0.16·d, (e0.y + nose.y)/2, 0.06·d, 0.38·d]`（`NOSE_SHADOW_* 0.35`）；发际线阴影 `[face.x + 0.50·w, face.y + 0.08·h, 0.42·w, 0.09·h]`（`HAIRLINE_* 0.35`）；美瞳每眼 `[e.x, e.y, 0.11·d, 0.11·d]`，`CONTACTS_COLOR = [90, 110, 140]`、`CONTACTS_FACTOR = 0.55`。
- **门控**：暗像素权重 `dark = ((150 − luma) / (150 − 70)).clamp(0, 1)`（`DARK_LOW = 70.0`、`DARK_HIGH = 150.0`）。既有五项与双眼皮、鼻影、发际线阴影乘以 `skin`；眉毛乘以 `max(skin, dark)`；美瞳乘以 `dark`（不受 `skin` 门控）。像素循环不得在 `skin <= 0` 时提前 `continue`，仅当十项有效权重全为 0 才跳过。压暗项 `color *= 1 − w·s·FACTOR`；美瞳向 `CONTACTS_COLOR` 混色 `color += (target − color)·w·s·CONTACTS_FACTOR`；alpha 保持。
- **数值约定**（`SKIN = [210,160,140]`）：双眼皮 `+1` 在 `(30,26)` 压暗为约 `[116,88,77]`；眉毛 `+1` 在 `(30,23)` 权重约 0.9862、压暗约 49%，暗眉毛 `[60,45,35]` 同步压暗；鼻影 `+1` 在 `(37,34)` 权重约 0.9452、压暗约 33%，中线 `(40,34)` 不变；发际线阴影 `+1` 在 `(40,14)` 权重约 0.9973、压暗约 35%，`(40,20)` 不变；美瞳 `+1` 把 `(30,30)` 的 `[40,30,25]` 混色为约 `[68,74,88]`，白色与皮肤不变。
- **质量不变量**：新五项为 0 时既有五项输出不变；四个压暗项只在各自椭圆内生效、互不牵动、通道乘数 `<= 1`；美瞳只作用于暗像素；保护点（各自不受影响的眼中心/鼻尖/嘴中点/额头）不变；无人脸或空图原样返回。
- **测试契约**：
  - 新增 `tests/makeup_enhance_test.rs` 覆盖：10 字段默认与 serde 缺省、预设值、校验越界与 NaN、双眼皮/眉毛/鼻影/发际线阴影/美瞳各自的目标点与隔离点、暗像素门控、新五项为 0 时既有效果不变、alpha 与恒等。
  - 新增 `tests/mcp_makeup_enhance_test.rs` 覆盖：schema 十字段的 `minimum`/`maximum`/`required`、十字段应用后 `get_image_state` 一致、越界拒绝且参数不变。
  - 新增 `tests/ui_makeup_enhance_test.rs` 覆盖：五控件 id/label/range/顺序（紧跟 `MakeupHighlight`）、滑块换算复用、10 行面板高度与宽度不变式。
  - 既有测试同步预改：`tests/makeup_engine_test.rs` 的全字段字面量与预设断言、`tests/session_makeup_test.rs` 的 `sample_makeup`、`tests/recipe_test.rs`、`tests/drafts_test.rs`、`tests/mcp_makeup_test.rs` 的五字段 JSON 与字段循环。测试基线由 811 增至 827。

### 4.35 妆容页签扩展（v0.2.21）

- `src/ui/makeup_bar.rs` 的 `render` 在既有五行（口红/腮红/眼影/修容/高光，无符号 0–1）之后追加五行（双眼皮/眉毛/鼻影/发际线阴影/美瞳，无符号 0–1，复用 `fraction_from_unit`/`unit_from_fraction`/`format_unit`），末尾「一键妆容」与「重置」按钮行不变。
- `src/ui/control_row.rs`：`ValueField` 新增 `MakeupDoubleEyelid`、`MakeupBrows`、`MakeupNoseShadow`、`MakeupHairlineShadow`、`MakeupContacts`（插在 `MakeupHighlight` 之后、`BackgroundBlur` 之前），`ALL` 同步；id 为 `makeup-double-eyelid`、`makeup-brows`、`makeup-nose-shadow`、`makeup-hairline-shadow`、`makeup-contacts`；label 为「双眼皮」「眉毛」「鼻影」「发际线阴影」「美瞳」；`value_range` 返回 `(0.0, 1.0, 0.05)`。
- 面板高度由 `panel_height(5)` 增至 `panel_height(10)`（`10·32 + 9·8 = 392`），仍小于窗口高度上限 644，走既有类别面板滚动容器。
- `src/app.rs`：`field_value` 读 `params.makeup.*`、`value_from_fraction` 走 `unit_from_fraction`、`apply_field` 写回对应字段后调用 `App::set_makeup`（历史标签仍为「妆容」）。

| 双眼皮/眉毛/鼻影/发际线阴影/美瞳 | 妆容新增五项 0–1 参数，分别用椭圆软蒙版压暗或混色；预设包含五项新值，配方保持 0 | 与既有五项口红/腮红/眼影/修容/高光同一套椭圆框架，无需新的蒙版推理 |
| 眉毛与美瞳的门控 | 暗像素权重 `dark = clamp((150 − luma)/80, 0, 1)`；眉毛 `max(skin, dark)`、美瞳仅 `dark` | 眉毛与虹膜是暗像素，纯皮肤门控会把真实眉毛/美瞳全部跳过；用暗像素权重既保留皮肤柔边又能覆盖毛发/虹膜 |
| 像素循环门控 | 取消 `skin <= 0` 提前跳过，仅当十项有效权重全为 0 才跳过 | 美瞳/眉毛需要在非皮肤暗像素上生效，提前跳过会让新功能失效 |
| 妆效幅度 | 双眼皮 0.45、眉毛 0.50、鼻影 0.35、发际线阴影 0.35、美瞳 0.55 混色 | 与既有口红 0.65 / 腮红 0.45 / 眼影 0.45 同量级；强档可见、预设档自然 |

### 3.47 皮肤细节（v0.2.22）

- **引擎（`src/engine/beauty.rs`）**：`SkinBeauty` 新增 `dark_circles`、`nasolabial`、`neck_lines`、`even_tone`、`oil_control` 五个 `f32` 字段（`[0, 1]`，默认 0，`#[serde(default)]`），共 9 项；`is_identity` 与 `validate_beauty` 覆盖 9 项（越界文案 `{name} {value} 超出允许范围 [0, 1]`，名称「黑眼圈强度」「法令纹强度」「颈纹强度」「肤色均匀强度」「油光控制强度」；非有限值仍为「美颜参数必须是有限数值」）；新增 `SkinBeauty::needs_faces()`：`dark_circles`/`nasolabial`/`neck_lines` 任一非 0 时为 `true`。
- **预设**：新增 `PRESET_DARK_CIRCLES = 0.35`、`PRESET_NASOLABIAL = 0.30`、`PRESET_NECK_LINES = 0.25`、`PRESET_EVEN_TONE = 0.30`、`PRESET_OIL_CONTROL = 0.25`，`SkinBeauty::preset()` 返回 9 项；内置配方的五项新字段为 0.0，既有配方不变。
- **签名与顺序**：`pub fn apply_beauty(image: &RgbaImage, beauty: &SkinBeauty, faces: &[Face]) -> RgbaImage`（`use super::face::Face`）；既有 smooth → blemish → whiten → tone 之后依次 dark_circles → nasolabial → neck_lines → even_tone → oil_control；`faces` 为空时三项人脸特征跳过，其余照常；新五项为 0 时与 v0.2.21 输出逐字节一致。`session.rs` 的 beauty 步骤在 `needs_faces()` 时先 `detect_faces`（失败用空列表），仅此时多一次人脸检测；既有 makeup/face_shape 的检测块不动。
- **几何与常量**（基准 `FACE x=16,y=8,w=32,h=40`，眼 `(24,20)/(40,20)`、`d=16`、鼻 `(32,26)`、嘴 `(26,38)/(38,38)`）：暗区门控 `DETAIL_DARK_LOW = 70.0`、`DETAIL_DARK_HIGH = 170.0`，`dark = clamp((170 − luma)/100, 0, 1)`；黑眼圈每眼 `[e.x, e.y + 0.25·d, 0.30·d, 0.14·d]`（`DARK_CIRCLE_OFFSET_Y=0.25`、`RX=0.30`、`RY=0.14`、`FACTOR=0.35`）；法令纹两侧中心为鼻尖与各嘴角中点（基准 `(29,32)`、`(35,32)`），`[cx, cy, 0.18·d, 0.24·d]`（`NASOLABIAL_RX=0.18`、`RY=0.24`、`FACTOR=0.30`）；颈纹 `[face.x + 0.50·w, face.y + 1.25·h, 0.42·w, 0.18·h]`（基准中心 `(32,58)`；`NECK_LINES_CENTER_X=0.50`、`CENTER_Y=1.25`、`RX=0.42`、`RY=0.18`、`FACTOR=0.25`）；肤色均匀 `EVEN_TONE_FACTOR = 0.50`；油光控制 `OIL_THRESHOLD = 190.0`、`OIL_FACTOR = 0.60`。
- **公式**：提亮型三项 `mix = clamp(strength × ellipse_weight × mask × dark × FACTOR, 0, 1)`、`new_l = l + (255 − l) × mix`、Cb/Cr 按 `new_l/l` 缩放；肤色均匀按蒙版加权平均 `mean_cb = Σ(mask·cb)/Σmask`（Cr 同），`new_cb = cb + (mean_cb − cb) × strength × mask × 0.50`（Cr 同），亮度不变，`Σmask == 0` 时跳过；油光控制仅 `l > 190` 时 `new_l = l − (l − 190) × strength × mask × 0.60`、Cb/Cr 按 `new_l/l` 缩放；三处均保持 alpha、非皮肤像素不变。
- **数值约定**（`SKIN_DARK = [160,120,100]`，`y = 129.68`、`dark = 0.4032`、`soft_skin_weight = 1`；`SKIN = [210,160,140]`，`luma = 172.67`）：黑眼圈 `+1` 在 `(24,24)` → `[182,136,114]`、`(24,25)`（权重 0.641123）→ `[174,130,109]`、`+0.5` 中心 → `[171,128,107]`；法令纹 `+1` 在 `(29,32)`/`(35,32)` → `[179,134,112]`、`(29,33)`（0.868965）→ `[176,132,110]`、`(29,34)`（0.531051）→ `[170,127,106]`；颈纹 `+1` 在 `(32,58)` → `[176,132,110]`、`(32,56)/(32,60)`（0.851633）→ `[173,130,108]`、`(24,58)`（0.416918）→ `[166,125,104]`；肤色均匀 `+1` 左右两半 `[210,160,140]`/`[200,150,120]` → `[210,160,138]`/`[200,150,122]`（Cb 差 5.0→2.5，Cr 差 0.8131→0.4066）；油光控制 `+1` `[250,220,205]`（`l = 227.26`）→ `[225,198,185]`、`+0.5` → `[238,209,195]`，`[220,180,160]`（`l = 189.68`）不变。
- **质量不变量**：新五项为 0 时既有四项输出不变；三项人脸特征椭圆支撑内生效、支撑外零变化、三者互不牵动；提亮项 `new_l >= l`、油光项 `new_l <= l`；非皮肤像素逐字节不变、alpha 保持；无人脸时三项人脸特征跳过且不报错；空图与恒等参数原样返回。
- **测试契约**：
  - 新增 `tests/skin_detail_test.rs` 覆盖：9 字段默认/预设/serde 缺省、校验越界与 NaN、黑眼圈/法令纹/颈纹/肤色均匀/油光控制的目标点与隔离点、无人脸跳过三项、非皮肤与 alpha 保持、新五项互不牵动。
  - 新增 `tests/mcp_skin_detail_test.rs` 覆盖：schema 九字段的 `minimum`/`maximum`/`required`、九字段应用后状态与油光控制渲染、越界与缺字段。
  - 新增 `tests/ui_skin_detail_test.rs` 覆盖：五控件 id/label/range/顺序（紧跟 `BeautyBlemish`）、滑块换算复用、9 行面板高度与宽度不变式。
  - 既有测试同步预改：`tests/beauty_engine_test.rs`（8 处 `apply_beauty` 加 `&[]`、全字段字面量与预设断言）、`tests/beauty_mask_repair_test.rs`（3 处调用与全字段字面量）、`tests/recipe_test.rs`、`tests/drafts_test.rs`、`tests/mcp_beauty_test.rs`（九字段 JSON 与字段循环）、`tests/ui_beauty_bar_test.rs`（`panel_height(9)`）。测试基线由 827 增至 843。

### 4.36 美颜页签扩展（v0.2.22）

- `src/ui/beauty_bar.rs` 的 `render` 在既有四行（磨皮/美白/肤色/祛斑）之后追加五行（黑眼圈/法令纹/颈纹/肤色均匀/油光控制，均为无符号 0–1，复用 `fraction_from_beauty`/`beauty_from_fraction`/`format_beauty`），末尾「一键美颜」与「重置」按钮行不变。
- `src/ui/control_row.rs`：`ValueField` 新增 `BeautyDarkCircles`、`BeautyNasolabial`、`BeautyNeckLines`、`BeautyEvenTone`、`BeautyOilControl`（插在 `BeautyBlemish` 之后、`FaceSlim` 之前），`ALL` 同步；id 为 `beauty-dark-circles`、`beauty-nasolabial`、`beauty-neck-lines`、`beauty-even-tone`、`beauty-oil-control`；label 为「黑眼圈」「法令纹」「颈纹」「肤色均匀」「油光控制」；`value_range` 返回 `(0.0, 1.0, 0.05)`。
- 面板高度由 `panel_height(4)` 增至 `panel_height(9)`（`9·32 + 8·8 = 352`），仍小于窗口高度上限 644，走既有类别面板滚动容器。
- `src/app.rs`：`field_value` 读 `params.beauty.*`、`value_from_fraction` 走 `beauty_from_fraction`、`apply_field` 写回对应字段后调用 `App::set_beauty`（历史标签仍为「美颜」）。

| 皮肤细节参数归属 | 黑眼圈/法令纹/颈纹/肤色均匀/油光控制并入 `SkinBeauty`（`adjust_beauty` 工具与「美颜」页签），不新建工具与页签 | 同属皮肤层的美颜处理，已有软皮肤蒙版、YCbCr 分离与预设/配方/序列化链路，扩字段即可复用全部交互 |
| 人脸锚点特征 | 黑眼圈/法令纹/颈纹按人脸 5 关键点椭圆做门控，`apply_beauty` 增加 `faces` 参数，`session` 仅 `needs_faces` 时检测人脸；无脸跳过不报错 | 皮肤细节定位依赖眼/鼻/嘴/脸框，不能靠蒙版包围框；无脸照片仍可享受其余美颜，且新字段为 0 时不增加检测开销 |
| 暗区提亮门控 | `dark = clamp((170 − luma)/100, 0, 1)` 只提亮偏暗皮肤，Cb/Cr 按 `new_l/l` 缩放 | 黑眼圈/法令纹/颈纹是暗带，亮皮肤不应被过曝；与美白同一套亮度缩放保持色相 |
| 肤色均匀与油光控制 | 均匀按蒙版加权平均色度向均值混合（亮度不变）；油光仅 `l > 190` 时压缩亮度并按比例缩放色度 | 均匀只调平色度差而不改明暗；油光只作用于高光区，普通皮肤不受影响 |
| 测试与基线 | 新增 10+3+3 个测试，预改 6 个既有测试文件；基线 827 → 843 | 引擎数值点与门控、MCP 九字段与 UI 行数均需独立契约测试 |

### 3.48 智能与预设（v0.2.23）

- **推荐引擎（新增 `src/engine/recommend.rs`）**：`RECOMMEND_STEP = 0.05`，目标值与跨度为 `RECOMMEND_ASPECT_TARGET = 0.72` / `RECOMMEND_ASPECT_SPAN = 0.18`、`RECOMMEND_EYE_SPACING_TARGET = 0.42` / `RECOMMEND_EYE_SPACING_SPAN = 0.16`、`RECOMMEND_EYE_HEIGHT_TARGET = 0.36` / `RECOMMEND_EYE_HEIGHT_SPAN = 0.12`、`RECOMMEND_CHIN_TARGET = 0.26` / `RECOMMEND_CHIN_SPAN = 0.12`、`RECOMMEND_NOSE_RATIO_TARGET = 0.55` / `RECOMMEND_NOSE_RATIO_SPAN = 0.25`、`RECOMMEND_PHILTRUM_TARGET = 0.17` / `RECOMMEND_PHILTRUM_SPAN = 0.12`、`RECOMMEND_MOUTH_WIDTH_TARGET = 0.38` / `RECOMMEND_MOUTH_WIDTH_SPAN = 0.20`。
- **测量与公式**（基准 `FACE x=20,y=10,w=40,h=48`，关键点 `[[30,30],[50,30],[40,38],[33,50],[47,50]]`）：`eye_y = (e0.y+e1.y)/2`、`mouth_y = (m0.y+m1.y)/2`；`slim_face = clamp((w/h − 0.72)/0.18, 0, 1)`；`eye_spacing = clamp((0.42 − d/w)/0.16, -1, 1)`；`forehead_height = clamp((0.36 − (eye_y − face.y)/h)/0.12, -1, 1)`；`chin = clamp((0.26 − (face.y + h − mouth_y)/h)/0.12, -1, 1)`；`nose_length = clamp((0.55 − (nose.y − eye_y)/(mouth_y − eye_y))/0.25, -1, 1)`；`philtrum = clamp(((mouth_y − nose.y)/h − 0.17)/0.12, -1, 1)`；`lips = clamp((0.38 − |m1 − m0|/w)/0.20, -1, 1)`。全部按 0.05 就近取整并保留两位小数。
- **接口**：`pub fn recommend_face_shape(face: &Face) -> FaceShape`（仅填 7 项，其余 0；`w/h/d/mouth_y − eye_y` 任一退化时返回 `FaceShape::default()`）；`pub fn merge_recommendation(current: FaceShape, recommended: &FaceShape) -> FaceShape`（返回 `current` 的副本，仅覆盖 7 个推荐字段）。`src/engine/mod.rs` 注册 `pub mod recommend;` 并导出两函数与常量。
- **数值约定**：基准人脸 → `slim_face 0.65、eye_spacing -0.50、forehead_height -0.45、chin 0.80、nose_length 0.60、philtrum 0.65、lips 0.15`；宽脸 `w=48,h=40` → `slim_face 1.00`，窄脸 `w=30,h=48` → `0.00`；眼 `(22,30)/(58,30)` → `eye_spacing -1.00`，眼 `(34,30)/(46,30)` → `0.75`；眼线 `y=26`、嘴角 `y=46` → `forehead_height 0.20`、`chin 0.10`；鼻尖 `(40,44)` → `nose_length -0.60`、`philtrum -0.40`；嘴角 `(27,50)/(47,50)` → `lips -0.60`。
- **内置配方扩展（`src/engine/recipe.rs`）**：`RecipeId` 新增 `Fresh`/`Retro`/`Cool`（id `fresh`/`retro`/`cool`，label 清新/复古/冷艳），`ALL` 扩到 8 个；`Recipe` 增加 `Serialize, Deserialize` + `#[serde(default)]`；新配方数值见 §2.49 表（未列出的字段为 0），既有 5 个配方数值不变。
- **自定义配方存储（新增 `src/recipe_store.rs`）**：`CustomRecipe { id, name, recipe, updated_at }` 与 `CustomRecipeStore { recipes }`（均 `#[serde(default)]`）；`RECIPES_FILE_NAME = "recipes.json"`、`MAX_CUSTOM_RECIPES = 50`、`DEFAULT_RECIPE_NAME_PREFIX = "自定义 "`、`MAX_RECIPE_NAME_CHARS = 24`；`next_number/next_id/upsert/get/remove/sorted/is_empty`；`default_recipe_name`、`normalize_recipe_name`（trim + 截断 24 字符 + 空名回退 `自定义 N`）、`recipes_path_for`（同 `drafts_path_for` 规则）、`recipes_path`、`load_from`（缺失/损坏回落空）、`save_to`（自动建目录 + pretty JSON）。`src/lib.rs` 注册 `pub mod recipe_store;`。
- **MCP**：工具数保持 23；新增 `pub fn face_payload(face: &Face) -> Value`（原 face 字段 + `recommendation` 22 键对象，数值 4 位小数），`execute_detect_faces` 逐 face 调用；`detect_faces` 描述补充「推荐脸型参数（recommendation）」；`execute_apply_recipe` 未知配方文案扩为 8 个 id。
- **测试契约**：新增 `tests/recommend_test.rs`（10）、`tests/recipe_store_test.rs`（10）、`tests/mcp_recommend_test.rs`（3）、`tests/ui_recipe_extend_test.rs`（4）；预改 `tests/recipe_test.rs`（8 个配方、tone 单独断言 [-1,1]）与 `tests/ui_recipe_bar_test.rs`（8 个 id、`RECIPE_PANEL_ROWS == 11`、`recipe_panel_height(0) == 432`、`recipe_panel_height(2) == 512`）。基线 843 → 870。

### 4.37 智能推荐与配方扩展（v0.2.23）

- **脸型页签**：`face_shape_bar::render` 末尾按钮行在「重置」前加 `panel_button(FACE_RECOMMEND_ID, "智能推荐", palette, cx, App::apply_face_recommendation)`；`FACE_RECOMMEND_ID = "face-recommend"`；面板仍为 22 行滑块 + 按钮行，高度不变。
- **配方页签（`src/ui/recipe_bar.rs`）**：`render(custom: &CustomRecipeStore, name_input: &Entity<TextInput>, palette: &'static Theme, cx: &mut Context<App>)`；常量 `RECIPE_SAVE_CUSTOM_ID = "recipe-save-custom"`、`RECIPE_NAME_INPUT_ID = "recipe-name-input"`、`RECIPE_PANEL_ROWS = RecipeId::ALL.len() + 3`（11）、`custom_recipe_button_id`（`recipe-{id}`）、`custom_recipe_delete_id`（`recipe-delete-{id}`）、`recipe_panel_height(custom_count)`（`panel_height(RECIPE_PANEL_ROWS + custom_count)`）。
- **配方页签布局**：8 个内置全宽按钮（`recipe-{id}`）→ 自定义配方行（`sorted()` 顺序；同排「套用按钮 `recipe-{id}` + 删除按钮 `recipe-delete-{id}`」）→ 名称输入行 → 「保存当前配方」→ 「重置人像」。基础高度 `panel_height(11) = 432`，带 2 条自定义配方时 `panel_height(13) = 512`，均 < 644。
- **`adjust_bar::render_panel`** 增加 `custom_recipes: &CustomRecipeStore` 与 `recipe_name_input: &Entity<TextInput>` 参数，`AdjustTab::Recipe` 传入；`app.rs` 渲染调用相应传 `&self.custom_recipes`、`&self.recipe_name_input`。
- **`App` 方法**：`apply_face_recommendation`（detect → 最大面积脸 → recommend → merge → set_face_shape；无脸/全 0 → 「人脸比例无效，无法给出推荐」；成功「已应用智能推荐」）；`save_custom_recipe`（无会话「尚未打开图片」；恒等参数「当前人像参数为空，无法保存配方」；成功「已保存自定义配方：{name}」并清空输入）；`apply_custom_recipe`（「已套用配方：{name}」/「配方不存在」）；`delete_custom_recipe`（「已删除自定义配方：{name}」）。`App::new` 载入 `recipe_store::recipes_path()` 并创建 `recipe_name_input`（placeholder「配方名称（留空自动命名）」）。

| 智能推荐归属 | 推荐算法独立为 `src/engine/recommend.rs` 纯函数，只按人脸框与 5 关键点比例计算 7 项脸型建议值，量化 0.05 | 无需新增模型或配置；确定性公式可离线单测；7 项均可由现有关键点直接测量 |
| 推荐应用方式 | 「智能推荐」按钮只覆盖 7 个推荐字段，其余 15 项保持当前值，一次点击记录一条历史 | 保留用户在其他字段的调整；合并语义可预测且可撤销 |
| 推荐输出到 MCP | 不新增工具，`detect_faces` 的每个 face 增加 `recommendation` 完整 22 键对象 | 工具数保持 23；完整对象可直接作为 `adjust_face_shape` 调用基础 |
| 新增内置配方 | `RecipeId` 扩到 8 个（清新/复古/冷艳），`Recipe` 加 serde | 配方页签、批量处理与 `apply_recipe` 按 `RecipeId::ALL` 自动生效，无额外界面成本 |
| 自定义配方存储 | 独立 `src/recipe_store.rs` 持久化 `recipes.json`（50 条上限），不写入 `settings.json` | 与草稿同目录同模式，避免改动设置文件结构；独立文件便于容错回落 |
| 自定义配方命名 | 输入为空回退 `自定义 N`（N 为下一编号），去首尾空白并截断 24 字符 | 保证名称非空可辨；输入框保持简短 |
| 配方页签扩展 | 内置 8 个全宽按钮 + 自定义行（套用/删除同排）+ 名称输入 + 保存 + 重置，共 11 基础行 | 沿用单列面板与 316 宽度；基础高度 432、含 2 条自定义 512，均 < 644 |

### 3.49 参考图网格变形（v0.2.24）

- 目标：在既有 22 项 5 点液化之外，引入 478 点关键点模型与 468 点三角网格仿射变形，把当前图片最大人脸的五官与轮廓几何形状按参考照片的归一化关键点对齐；仍是原图像素的几何变换，不做生成式换脸。
- 模型资产：
  - `assets/models/face_landmarks_478.onnx`（Hugging Face `senty-au/face_landmarks_detector-ONNX`，MediaPipe Face Landmarker 的 478 点模型转 ONNX，Apache-2.0，权重未改）：输入 `input_12` `[1, 256, 256, 3]` NHWC RGB 0..1；输出 `Identity` `[1,1,1,1434]`（478 × (x, y, z)，裁图像素 0..256）、`Identity_1` `[1,1,1,1]`（存在 logit）、`Identity_2`（辅助，忽略）。加载方式复用 `face.rs` 的 `tract_onnx` 计划缓存模式（`OnceLock<Result<ModelPlan, String>>`、`set_input_fact`、按名称 `reorder_outputs`、`into_optimized`/`into_runnable`）。
  - `assets/models/canonical_face_model.obj`（MediaPipe `canonical_face_model.obj`，Apache-2.0）：468 个顶点、898 个三角形；从 898 三角导出 36 条边界边并按邻接追踪成有序闭环（边界顶点度数 2）。
- 检测流程：`detect_faces` 找到人脸 → 对目标脸做方裁（按双眼关键点旋正、`side = 1.5·max(w,h)`、中心 `(x+0.5w, y+0.45h)`）→ 双线性采样成 256×256 RGB → 模型推理 → 存在概率（sigmoid）低于 0.5 视为未检测到 → 478 点映射回原图；只取 0..468 作为网格顶点（33 右眼外角、263 左眼外角为锚点，468..478 虹膜不参与变形）。
- 参考归一化：以双眼外角 `e0 = points[33]`、`e1 = points[263]` 建正交坐标系：原点 `(e0+e1)/2`，u 轴沿 `e1−e0` 归一化，v 轴为 u 顺时针旋转 90°（`(−u.y, u.x)`），尺度为眼距 `d`；`reference[i] = ((p−origin)·u/d, (p−origin)·v/d)`。归一化后双眼外角恒为 `(−0.5, 0)`、`(0.5, 0)`，与参考图分辨率、位置、旋转、尺度无关；参考图可以是 3/4 侧脸（归一化不会校正透视，由强度控制）。
- 对齐与混合：应用时用当前人脸 `source[33]/[263]` 建同一坐标系，把归一化参考还原到当前图像：`target[i] = origin + u·(ref[i].x·d) + v·(ref[i].y·d)`；双眼外角不动（`target[33] == source[33]`、`target[263] == source[263]`），其余点按参考的几何形状移动。按强度 `s ∈ [0, 1]` 线性混合 `K[i] = S[i] + s·(T[i] − S[i])`（强度 0 恒等、强度 1 完全贴到参考形状）。
- 网格仿射变形（`warp_mesh`）：
  - 目标网格 = 468 个 `K[i]` + 72 个外框顶点：对每个边界顶点 `v`，沿 `(P_v − 质心)` 单位方向外推 `MESH_FRAME_MARGIN(=0.25) · max(hull 宽, hull 高)`；外框顶点的源位置与目标位置相同（位移 0），因此位移在网格外平滑衰减到 0、网格边界与外部无接缝。新增三角形：每条边界边 `(a, b)` 加 `(a, b, F_b)` 与 `(a, F_b, F_a)`，总 970 个三角形。
  - 逆映射：对每个目标三角形扫其包围盒，用重心坐标判断像素是否在三角形内；源点 = 源三角形三顶点按重心坐标的线性组合；输出像素在源图上做 RGBA 双线性采样（四通道，含 alpha，坐标 clamp 到图像范围）。每个输出像素只写一次（先到先得），不用目标三角覆盖的像素保持原图像素；退化（面积近 0）三角形跳过；输出尺寸与 alpha 保持。像素坐标约定：像素 `(x, y)` 取整数坐标 `(x as f32, y as f32)` 作为像素中心，双线性按 floor 四邻域插值并 clamp 到 `[0, w−1]×[0, h−1]`（恒等映射时像素值完全一致，允许浮点误差 ±1）。
  - 为什么用分段仿射：每个三角形内是精确仿射、边界连续（相邻三角共享边两端点插值一致）；整图一次双线性重采样，避免多次插值模糊；`warp_mesh` 是纯函数，可用 canonical 投影合成点离线测试。
- 参数 `MeshWarp`：`{ strength: f32, reference: [[f32; 2]; 468] }`，`Copy`（固定数组）+ `PartialEq`；参考点为归一化坐标，全 0 表示未载入；`has_reference()` 任一坐标非零，`is_identity()` 为 `strength == 0 || !has_reference()`。serde 手工实现（serde 只对长度 ≤32 的数组派生实现）：序列化为 `{"strength":…,"reference":[[x,y],…]}`，缺字段默认为 0 与全 0，参考长度非 0/468 报错；`validate_mesh_warp` 校验强度有限且在 `[0, 1]`、参考坐标有限，报错文案「参考变形强度必须是有限数值」「参考变形强度 {value} 超出允许范围 [0, 1]」「参考关键点必须是有限数值」。
- 会话：`EditParams.mesh_warp`（`#[serde(default)]`，旧草稿缺省为空）；`EditSession::set_mesh_warp` 校验后写入并 `record_change`；渲染顺序在美体之后、背景虚化之前：对当前渲染结果检测最大脸 → `apply_mesh_warp`，失败/无脸/退化静默跳过；历史标签「参考变形」。
- 已知限制：只作用于最大人脸；参考图为侧脸时透视差异会造成不对称；强度接近 1 且两人脸型差异极大时网格三角形可能折叠（输出仍逐像素有定义）；眼睛锚点固定在当前人脸上，因此比的是相对几何而非绝对位置。

### 4.38 变形页签与 MCP 扩展（v0.2.24）

- 类别「人像」新增第 8 个子页签「变形」（`AdjustTab::MeshWarp`，id `adjust-tab-mesh-warp`，`tab_label`「变形」）；`PORTRAIT_TABS` 末尾追加，`category_for_tab` 归 `Portrait`。
- 控件（`src/ui/mesh_warp_bar.rs`）：
  1. 状态行（id `mesh-warp-status`）：「参考照片：已载入」/「参考照片：未设置」。
  2. 参考强度滑块：`ValueField::MeshWarpStrength`（id `mesh-warp-strength`，标签「参考强度」，范围 0–1、步进 0.05），渲染复用 `face_shape_bar::fraction_from_unit`/`format_unit`；App 的 `field_value`/`value_from_fraction`/`apply_field` 补分支，值写入 `MeshWarp { strength: value, ..current }`，不改变参考点。
  3. 按钮行：「选择参考照片」（id `mesh-warp-load`，带 `Window` 回调，打开单文件对话框提示「选择参考照片」，后台 `extract_reference_from_file` 完成后更新会话；成功沿用当前强度，为 0 时取 `MESH_DEFAULT_STRENGTH` 0.8，状态「已载入参考照片」；参考图无人脸「参考照片中未检测到人脸」；其余错误原样作为状态）与「清除参考」（id `mesh-warp-clear`，`MeshWarp::default()`，状态「已清除参考照片」）。
- App 流程与既有 `apply_face_recommendation` 相同：锁会话 → setter → 有变化才重渲染 → 写回 `self.image`、`document_revision + 1`、`autosave_draft`、`status_message`。
- `reset_portrait` 与配方/配方套用不改：只覆盖五项人像参数，参考变形独立管理（用「清除参考」）。
- MCP：新增 `apply_mesh_warp`（`TOOL_NAMES` 长度 24，追加在 `apply_recipe` 之后）。`ApplyMeshWarpParams { strength: f32（必填，schemars range 0–1）, reference_path: Option<String>（可选，缺省沿用已载入参考） }`。执行：无图 → 既有 NO_IMAGE 文案；先校验强度（非法 →「参考变形设置失败：{error}」，不读参考照片）；提供 `reference_path` → `extract_reference_from_file`（错误原样、无脸「参考照片中未检测到人脸」）；未提供且无参考 →「尚未设置参考照片，请先提供 reference_path」；`set_mesh_warp` 失败 →「参考变形设置失败：{error}」；成功 `{"ok": true, "mesh_warp": {"strength":…, "has_reference": true}}`（4 位小数）。`params_json` 中 `mesh_warp` 为 `{strength, has_reference}` 摘要（不输出 468 点，避免撑大 LLM 上下文）。
- 依赖与资产生成：`assets/models/README.md` 增补两条模型/拓扑条目（来源、许可、SHA-256、输入输出）；`src/engine/mod.rs` 新增 `pub mod mesh;` 与 `pub use mesh::{MeshPoints, MeshWarp};`；`src/ui/mod.rs` 新增 `pub mod mesh_warp_bar;`。

| 决策 | 选择 | 理由 |
|---|---|---|
| 变形方案 | 478 点模型 + 468 点/898 三角网格分段仿射变形，按参考图归一化关键点对齐 | 纯 CPU、纯 Rust（tract-onnx）、离线可测；几何上能明显贴近参考脸型，体积仅 +5MB 模型 |
| 关键点模型 | `senty-au/face_landmarks_detector-ONNX`（MediaPipe 478 点，Apache-2.0）+ MediaPipe `canonical_face_model.obj` 拓扑 | 算子仅 Conv/PRelu/Add/MaxPool/Pad/Transpose/Reshape/Sigmoid，tract 实测可跑；许可清晰 |
| 参考数据归属 | 存在 `EditParams.mesh_warp`（归一化 468 点 + 强度，Copy、自定义 serde），不另存文件 | 撤销/重做、草稿自动保存、历史比较天然覆盖；坐标归一化与分辨率解耦；MCP `params_json` 只出摘要 |
| 强度混合 | 目标点 `K = S + s·(T − S)`，s ∈ [0,1]；加载参考默认 0.8 | 线性混合保证 s=0 恒等、s=1 完全参考形状，用户可微调 |
| 网格外处理 | 边界顶点外推小外框环（位移 0）形成 72 个渐变三角 | 网格边界连续无接缝；不用逐像素外扩搜索；固定开销 |
| 作用人脸 | 只对当前渲染结果的最大人脸生效（与美颜/脸型/智能推荐一致） | 避免多变体叠加互相牵制；实现简单可预期 |
| MCP 工具 | 新增 1 个 `apply_mesh_warp`（strength 必填、reference_path 可选），工具数 23 → 24 | 对话可完成「载入参考 + 调强度」全流程；总工具数仍小 |
| 测试与基线 | 新增 14 + 4 + 2 个测试，预改 18 个既有测试文件；基线 870 → 890 | 纯几何、归一化、serde、工具注册/校验、UI 常量均可离线确定性验证 |

## 六、开发约定

- 所有代码注释使用简体中文
- 模块可见性：引擎和 MCP 模块 `pub(crate)`，不对外暴露内部实现
- 错误处理：引擎层返回 `Result<T, EngineError>`，不 panic
- 非破坏性编辑：引擎操作不修改原始图片数据，返回新的 `DynamicImage`
- 命名规范：Rust 标准 snake_case，类型 PascalCase
- 测试不得访问外网；涉及 HTTP 的测试一律使用 `127.0.0.1` 上的假服务
- API Key 不写入日志、不打印到终端或测试输出
- 开发/测试构建使用 `[profile.dev] debug = 0`（见 `Cargo.toml`）：每个集成测试会链接 gpui/tract 等依赖，debug=2 时单个测试二进制约 540MB，全量测试会占用数十 GB 磁盘；版本号变化会让测试二进制 hash 失效，验收后可清理 `target/debug/build/rustps` 旧产物