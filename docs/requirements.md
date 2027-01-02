# RustPS 需求文档

> 版本：v0.2.24 | 状态：MVP 定义 | 最后更新：2027-01-02

## 一、产品定位

RustPS 是一款面向**非专业用户**的 AI 自然语言修图桌面软件。用户通过聊天对话框用自然语言描述修图需求，AI 通过 MCP（Model Context Protocol）协议操控修图引擎完成操作，用户在预览窗口中**所见即所得**地观察结果。

### 目标用户

- 非专业修图用户（不会也不想学 PS 的复杂操作）
- 追求效率的内容创作者
- 希望快速完成常见修图任务的普通用户

### 不做什么

- 不追求与 Adobe Photoshop 功能对齐
- 不做图层系统（MVP 阶段）
- 不做选区/蒙版/通道等专业功能（MVP 阶段）
- 不做批量处理

---

## 二、MVP 功能范围（v0.0.1）

### 2.1 图片加载与显示

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-IMG-01 | 打开图片 | 支持通过菜单/快捷键打开本地图片文件 | P0 |
| F-IMG-02 | 支持格式 | JPEG、PNG、WebP、BMP（MVP 范围） | P0 |
| F-IMG-03 | 图片预览 | 在画布区域居中显示图片，支持缩放和拖拽平移 | P0 |
| F-IMG-04 | 适配窗口 | 图片默认缩放至适应窗口大小 | P1 |
| F-IMG-05 | 保存/另存为 | 保存当前编辑结果到文件 | P1 |

### 2.2 曝光调整

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-EXP-01 | 曝光值调整 | 调整图片整体曝光度，范围 -5.0 到 +5.0 EV，默认 0，滑块步进 0.05，可一键重置为 0 |
| F-EXP-02 | 实时预览 | 拖动滑块时画布实时反映变化，松开后保持当前值 |
| F-EXP-03 | MCP 暴露 | 曝光调整作为 MCP Tool 暴露给 AI 调用 |

**曝光调整交互（v0.0.3）**

- 预览画布下方、状态栏上方新增「调整栏」（仅当已打开图片时显示）：`曝光` 标签 + 滑块 + 数值（如 `+0.50 EV`、`0.00 EV`、`-0.50 EV`，保留两位小数并带正负号）+ `重置` 按钮；双击滑块也可归零。
- 曝光是**绝对参数**：任意时刻只有当前滑块值生效，多次设置不累加；原图保留，把曝光调回 0 后画面与打开时一致；打开新图片时曝光重置为 0。
- 「重置」把曝光设为 0 EV，画面立即恢复。

### 2.3 裁剪与旋转

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-CRP-01 | 自由裁剪 | 拖拽选择裁剪区域，确认后裁剪 | P0 |
| F-CRP-02 | 固定比例裁剪 | 支持 1:1、4:3、16:9、3:2 等常见比例约束 | P1 |
| F-CRP-03 | 旋转 | 支持 90°/180°/270° 旋转和任意角度旋转 | P0 |
| F-CRP-04 | 水平/垂直翻转 | 镜像翻转 | P2 |
| F-CRP-05 | MCP 暴露 | 裁剪和旋转作为 MCP Tool 暴露 | P0 |

> F-CRP-04（水平/垂直翻转，P2）v0.0.4 暂缓，不在本轮实现。

**裁剪与旋转交互（v0.0.4）**

- **工具条**：标题栏下方新增高 40px 的全宽「工具条」，仅当已打开图片时显示。普通模式从左到右：`裁剪` 按钮、旋转按钮 `↺ 90°`（逆时针 90°）、`↻ 90°`（顺时针 90°）、`180°`，以及「角度」标签 + 滑块（-180°..+180°，步进 1°，数值显示 `+90°`、`0°`、`-90°` 等带符号整数角度）。
- **角度参数**：旋转角是**绝对参数**（相对原图的顺时针角度，内部规范化到 `[0°, 360°)`），滑块直接设定当前角度，三个旋转按钮在当前角度上叠加相应角度（如 `270°` 时按 `↻ 90°` 回到 `0°`；显示 `-90°` 等价于 `270°`）。任意角度（非 90° 整数倍）旋转时画布扩展为外接矩形，空白处透明。
- **实时预览**：角度滑块拖动、旋转按钮点击、确认裁剪后画布立即刷新；旋转或确认裁剪后视图重置为适应窗口居中。
- **裁剪模式**：点击 `裁剪` 进入裁剪模式，工具条切换为裁剪控件：比例 `自由` / `1:1` / `4:3` / `16:9` / `3:2`（默认 `自由`，选中高亮）、`确认裁剪` 按钮、`取消` 按钮与一段提示文案（如「在画布上拖拽选择裁剪区域」）。画布上按住左键拖拽即可画出矩形选区（可向任意方向拖拽，超出图片边界自动钳制，选区至少 1×1 像素）；选区用 accent 边框标出，选区外区域半透明暗化；再次拖拽可重新选择。切换比例会清空当前选区，之后拖拽按新比例约束；比例按「宽:高」固定方向（`4:3` 表示宽/高 = 4/3）。
- **确认与取消**：点击 `确认裁剪` 后选区写入裁剪参数并立即刷新预览（无有效选区时在状态栏提示且不生效）；点击 `取消` 或按 `Esc` 退出裁剪模式，不做任何修改。裁剪模式下画布左键拖拽不再平移图像，滚轮缩放仍可用。
- **非破坏性与坐标**：曝光、旋转、裁剪都是绝对参数（始终从原图重新渲染，可随时重置/调整）；渲染顺序固定为「原图 → 旋转 → 裁剪 → 曝光」。裁剪矩形定义在**旋转后图像**的像素坐标中；**旋转角度改变时清空已有裁剪区域**（裁剪模式下不显示旋转控件，因此不会边裁边转）。再次裁剪以当前显示图像（已裁剪结果）为基准选择，修正后与已有裁剪区域叠加。打开新图片时曝光、旋转、裁剪全部重置为默认值。
- **MCP 暴露**：已有的 `crop`（像素矩形）与 `rotate`（顺时针角度）工具经真实引擎生效，参数语义与界面一致；`--mcp` 模式行为保持。

### 2.4 白平衡

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-WB-01 | 色温调整 | 调整色温（蓝-黄轴），范围 2000K-50000K | P0 |
| F-WB-02 | 色调调整 | 调整色调（绿-洋红轴） | P0 |
| F-WB-03 | 自动白平衡 | 一键自动校正白平衡 | P1 |
| F-WB-04 | 实时预览 | 调整参数时画布实时反映变化 | P0 |
| F-WB-05 | MCP 暴露 | 白平衡作为 MCP Tool 暴露 | P0 |

**白平衡交互（v0.0.5）**

- **调整栏页签**：调整栏左侧新增两个页签按钮 `曝光`、`白平衡`（默认选中 `曝光`，选中项高亮）。`曝光` 页签的内容与 v0.0.3 完全相同；`白平衡` 页签显示白平衡控件。
- **白平衡控件**：从左到右依次为 `色温` 标签 + 滑块 + 数值、`色调` 标签 + 滑块 + 数值、`自动` 按钮、`重置` 按钮。色温范围 2000K–50000K（默认 6500K 中性，步进 50K，滑块上 6500K 位于正中，数值显示如 `6500 K`）；色调范围 -1.00–+1.00（默认 0.00 中性，正值为洋红、负值为绿，步进 0.01，数值显示如 `+0.25`、`0.00`、`-0.30`）。色温越大画面越暖（偏红/黄），越小越冷（偏蓝）；色调为正值画面偏洋红（红蓝相对增强），负值偏绿（红蓝相对减弱），整体亮度保持基本不变。6500K 且色调 0.00 时必须与原图像素逐字节一致。
- **实时预览**：拖动滑块（点击跳值、按住拖动）时色温/色调变化立即刷新画布与数值；白平衡参数为绝对参数（始终从原图重渲染，与曝光/旋转/裁剪叠加，渲染顺序「原图 → 旋转 → 裁剪 → 曝光 → 白平衡」）。
- **自动白平衡**：点击 `自动` 按钮，根据原始图像自动估算色温与色调参数并应用（灰色世界假设：校正后图像三通道大致均衡），随后数值与画布更新；图像过暗/纯黑无法估算时在状态栏提示且不修改参数。每次点击都基于原图重新估算。
- **重置**：点击 `重置` 按钮把色温恢复 6500K、色调恢复 0.00 并刷新画布。
- **打开新图片**：白平衡恢复默认（6500K / 0.00），调整栏页签回到 `曝光`。
- **MCP 暴露**：已有的 `adjust_white_balance`（色温 + 色调）工具经真实引擎生效，参数范围与界面一致。

### 2.5 AI 对话交互

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-CHT-01 | 对话面板 | 聊天式对话界面，显示用户消息和 AI 回复 | P0 |
| F-CHT-02 | 自然语言输入 | 用户在对话框输入修图需求 | P0 |
| F-CHT-03 | AI 操控修图 | AI 通过 MCP 调用修图操作，结果反映在预览窗口 | P0 |
| F-CHT-04 | 操作历史 | 显示 AI 执行的操作步骤列表 | P1 |
| F-CHT-05 | 撤销 | 支持撤销 AI 或用户手动操作 | P2 |

### 2.6 界面外壳与主题（v0.0.2）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-UI-01 | 无控制台窗口 | Windows 启动 GUI 时不弹出控制台黑窗 | P0 |
| F-UI-02 | 一体化标题栏 | 自绘 40px 标题栏，左侧应用图标/标题与快捷按钮，右侧窗口控制按钮（最小化/最大化/关闭）；空白处可拖拽移动窗口、双击最大化 | P0 |
| F-UI-03 | 标题栏快捷按钮 | 常用操作（打开图片、设置）以图标按钮形式直接放在标题栏上，取代原来的「文件」菜单栏 | P0 |
| F-UI-04 | 设置页面 | 应用内设置弹窗，左侧分类导航、右侧设置项；当前含「外观」一组 | P0 |
| F-UI-05 | 主题选择 | 浅色 / 深色 / 跟随系统 三选一，切换后立即生效 | P0 |
| F-UI-06 | 主题持久化 | 主题选择写入用户配置目录的 settings.json，重启后保持 | P1 |
| F-UI-07 | 跟随系统 | 选择「跟随系统」时，系统深色/浅色外观变化时界面实时跟随 | P1 |

### 2.7 MCP 工具与 LLM 对接（v0.0.6）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-MCP-01 | 工具统一注册表 | MCP 服务与应用内 AI 对话使用同一份工具定义（名称、描述、参数 schema、执行语义），避免两套行为漂移 | P0 |
| F-MCP-02 | 打开/保存工具 | MCP 新增 `open_image`（路径）与 `save_image`（路径）工具 | P0 |
| F-MCP-03 | 状态查询工具 | MCP 新增 `get_image_state` 工具，返回图片尺寸、格式与当前全部编辑参数 | P0 |
| F-MCP-04 | 结构化结果 | 全部工具返回结构化 JSON，成功/失败可区分；调整类工具返回 before/after 参数快照 | P0 |
| F-MCP-05 | 绝对参数语义 | MCP 调整类工具与界面一致，设置绝对参数而非累加，经非破坏性编辑会话生效 | P0 |
| F-MCP-06 | LLM 配置 | `settings.json` 新增 `llm`（base_url / model / api_key），环境变量可覆盖 | P0 |
| F-MCP-07 | LLM 客户端 | 通过 OpenAI 兼容的 Chat Completions 接口调用模型，支持工具调用（tools / tool_calls） | P0 |
| F-MCP-08 | 工具调用循环 | 自动执行模型返回的工具调用并把结果回传模型，直到得到文本回复；设最大轮数上限 | P0 |
| F-MCP-09 | 对话控制器 | 不依赖界面的对话控制器：输入用户消息，运行 LLM 工具循环，产出助手回复与执行步骤，可用假模型/假工具测试 | P0 |
| F-MCP-10 | MCP stdio 端到端 | `--mcp` 模式可完成「打开图片 → 查看状态 → 调整 → 保存」全流程 | P0 |

**MCP 工具与 LLM 对接（v0.0.6）**

- **工具清单（固定名称，MCP 服务与应用内对话共用）**：`open_image(path)`、`save_image(path)`、`get_image_state()`、`adjust_exposure(ev)`、`rotate(degrees)`、`crop(x, y, width, height)`、`adjust_white_balance(temperature_k, tint?)`，共 7 个（v0.0.14 起新增 `apply_filter(preset)`，v0.0.15 起新增 `adjust_levels(black_point, white_point, gamma)`，共 9 个；v0.0.16 起新增 `adjust_detail(sharpen_amount, denoise_strength)`，共 10 个；v0.0.17 起新增 `adjust_curve(shadows, midtones, highlights)`，共 11 个；v0.1.2 起新增 `get_image_preview()`；v0.1.4 起新增 `adjust_cutout(enabled, tolerance, feather)`；v0.1.5 起新增 `erase_region(x, y, width, height)`；v0.2.0 起新增 `adjust_tone_mapping(shadows, highlights)`；v0.2.1 起新增 `adjust_region(...)`；v0.2.2 起新增 `detect_faces()`；v0.2.3 起新增 `adjust_beauty(smooth, whiten, tone, blemish)`；v0.2.5 起新增 `adjust_face_shape(slim_face, big_eyes, slim_nose, chin)`；v0.2.10 起新增 `adjust_body(slim_body, slim_waist, slim_legs, long_legs)`，共 20 个；v0.2.11 起新增 `adjust_makeup(lipstick, blush, eyeshadow, contour, highlight)` 与 `adjust_background_blur(strength)`，共 22 个）。
- **绝对参数语义**：`adjust_exposure(ev)` 把曝光设为 `ev`（范围 -5..5，非有限或越界返回失败且不改参数）；`rotate(degrees)` 把旋转设为给定角度（规范化到 [0°,360°)，角度变化时清空裁剪，与界面一致）；`crop(x,y,width,height)` 在**当前显示图像**（旋转后、已有裁剪之后）的像素坐标中裁剪并叠加到已有裁剪之上（与界面「确认裁剪」等价）；`adjust_white_balance(temperature_k, tint)` 设为给定色温/色调（2000–50000K、-1..1，`tint` 缺省为 0）。任一调整失败都不修改当前参数。
- **结果 JSON**：成功为 `{"ok": true, ...}`；失败为 `{"ok": false, "error": "可读中文原因"}` 且 MCP 层标记 `isError: true`。
  - 调整类：`{"ok": true, "before": <params>, "after": <params>}`
  - `get_image_state`：`{"open": false}` 或 `{"open": true, "image": {"width": u32, "height": u32, "format": string}, "params": <params>}`（`image` 为当前渲染结果的尺寸，`format` 取图片文件扩展名小写，未知为 `"unknown"`）
  - `open_image`：`{"ok": true, "path": "...", "width": w, "height": h, "format": "..."}`；成功后编辑参数重置为默认
  - `save_image`：`{"ok": true, "path": "...", "width": w, "height": h}`；写出当前渲染结果，按扩展名编码
  - `<params>` 形如 `{"exposure_ev": f32, "rotation_degrees": f32, "crop": {"x": u32, "y": u32, "width": u32, "height": u32} | null, "temperature_k": f32, "tint": f32}`
  - 无图片时调整类与 `save_image` 返回失败（`error` 说明尚未打开图片）；不存在的路径、无法解码的文件、超出范围的参数均返回失败且不 panic。
- **`--mcp` 模式**：以 stdio 运行 MCP 服务，内部维护非破坏性编辑会话（`EditSession`），打开图片前 `open=false`；与 GUI 进程各自独立会话。
- **LLM 配置**：`settings.json` 增加 `llm` 对象（缺失时用默认值）：`base_url` 默认 `https://api.openai.com/v1`、`model` 默认 `gpt-4o-mini`、`api_key` 默认空。环境变量 `RUSTPS_LLM_API_KEY`、`RUSTPS_LLM_BASE_URL`、`RUSTPS_LLM_MODEL` 非空时覆盖配置文件对应值；`api_key` 最终为空时发起对话直接返回可读错误（提示配置 API Key），不发起网络请求。
- **LLM 客户端**：POST `{base_url 去掉末尾 `/`}/chat/completions`，请求头 `Authorization: Bearer {api_key}`、`Content-Type: application/json`，请求体 `{"model": ..., "messages": [...], "tools": [...], "tool_choice": "auto"}`；解析 `choices[0].message` 的 `content` 与 `tool_calls`（每项 `id`、`function.name`、`function.arguments` JSON 字符串）。单次请求超时 60 秒；HTTP 非 2xx、网络错误、响应非法 JSON、缺少 `choices[0]` 均返回可读错误（含状态码/原因，响应正文截断到 300 字符以内）。
- **对话循环**：系统提示词内置（说明是 RustPS 修图助手、工具用途、调整是绝对参数应先用 `get_image_state` 查看当前值、回答简洁并使用用户的语言）。一次用户消息最多发起 8 次模型请求：模型返回 `tool_calls` 时，先把带 `tool_calls` 的 assistant 消息和每个工具结果（`role: "tool"`、`tool_call_id`、内容为结果 JSON 文本）追加到历史，再依次执行工具并继续循环；模型返回纯文本时结束并把该文本作为本轮回复。达到上限仍有工具调用则结束并提示达到工具调用上限。模型给出未知工具名、非法参数 JSON 或参数校验失败时，把 `{"ok": false, "error": ...}` 作为该工具结果回传，不终止循环、不崩溃。
- **工具定义唯一来源**：MCP 服务注册的 7 个工具名称与 LLM 请求 `tools` 数组中的名称、描述、参数 schema 来自同一份定义。
- **不在本版范围**：对话面板输入交互、设置界面编辑 LLM 配置、操作历史展示（v0.0.7 端到端自然语言修图再做）。

### 2.8 端到端自然语言修图（v0.0.7）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-E2E-01 | 对话面板展示 | 右侧面板显示对话历史（用户 / AI / 系统提示）与每轮 AI 执行步骤，标题「AI 助手」 | P0 |
| F-E2E-02 | 自然语言输入 | 输入框可键入（含中文输入法）、Enter 或「发送」按钮提交；空白不发送；回复期间禁止重复发送 | P0 |
| F-E2E-03 | 对话接入 LLM 与预览联动 | 发送后在后台线程运行对话控制器，AI 通过工具修改编辑会话；完成后预览画布、调整栏、工具条与状态栏立即反映最新结果 | P0 |
| F-E2E-04 | 进度与错误提示 | 等待回复时显示「思考中…」；未配置 API Key、网络 / HTTP 错误以系统消息显示在对话面板，之后可再次发送 | P0 |
| F-E2E-05 | AI 设置 | 设置弹窗新增「AI」分类：Base URL、模型、API Key 三项；保存写入 settings.json 并立即生效，重启后保留；有环境变量覆盖时给出提示 | P0 |
| F-E2E-06 | 操作历史 | AI 执行过的每个工具步骤列在该轮 AI 消息下方（工具名、参数摘要、成功 / 失败及错误） | P1 |
| F-E2E-07 | 状态一致性 | AI 与手动操作共用同一编辑会话；对话结束后手动控件数值等于 AI 设置后的参数 | P0 |

**端到端自然语言修图（v0.0.7）**

- **对话面板**：标题「AI 助手」；消息按时间顺序排列，用户标签「你」、AI 标签「AI」、错误提示标签「系统」（`accent` / `text_muted` / `danger` 配色）；空对话时显示引导语「描述你想怎么修图，例如“把照片调亮一点”」；等待回复期间在消息列表末尾显示「思考中…」。
- **输入框**：单行文本输入，支持键盘输入、中文输入法组合（marked text）、退格、左右移动、Home/End；Enter 发送；点击「发送」按钮也可发送。输入为空（仅空白）时不发送。发送后清空输入框；`is_busy` 期间输入框与发送按钮禁用（显示「发送中…」）。
- **发送与后台执行**：发送后立即把用户消息加入对话、置 `is_busy = true`，在后台执行 `ChatController::send`，不阻塞界面；完成后回到界面线程：成功则追加 AI 回复消息（含本轮执行步骤）并清空步骤、置 `is_busy = false`；失败则追加系统消息（错误文本）并置 `is_busy = false`、不追加空的 AI 消息。
- **步骤摘要格式**（`ExecutedStep::summary`，测试可见）：`工具名(参数) · 成功` 或 `工具名(参数) · 失败：错误原因`；参数按参数名升序排列、每项 `key=JSON 文本`（如 `ev=1.0`、`temperature_k=7000.0`），无参数时为 `工具名() · 成功`（即工具名后空括号）。
- **预览联动**：对话结束（无论成功失败）后，App 从共享编辑会话重新读取参数并渲染最新结果替换共享文档、递增文档修订号、刷新预览纹理；尺寸发生变化时重置视图并退出裁剪模式；并同步调整栏 / 工具条显示的数值。AI 调整失败时预览不变。
- **AI 设置**：设置弹窗左侧分类导航新增「AI」（位于「外观」下方）；右侧三项：`Base URL`（预填生效配置）、`模型`、`API Key`（密文显示，每个字符显示为 `•`）；底部「保存」按钮与状态提示。保存前校验（去首尾空白后）：Base URL 非空且以 `http://` 或 `https://` 开头、模型非空；不合法时不保存并在弹窗内显示中文错误（如「Base URL 必须以 http:// 或 https:// 开头」「模型名称不能为空」）；合法则写入 settings.json 的 `llm` 对象（`api_key` 可留空）并显示「已保存」，对话控制器立即改用生效配置（配置值 + 环境变量覆盖），无需重启。
- **环境变量提示**：`RUSTPS_LLM_API_KEY`、`RUSTPS_LLM_BASE_URL`、`RUSTPS_LLM_MODEL` 任一非空时，AI 设置页显示提示「部分配置由环境变量覆盖，保存后仅对未被覆盖的项生效」；保存仍写入用户输入的值，环境变量不写入配置文件。
- **状态一致性**：应用内对话的工具执行器与界面手动调整共用同一个 `SharedSession`（`Arc<Mutex<Option<EditSession>>>`）；AI 设置参数后，手动控件读取同一会话参数；手动调整后再次发送对话，模型看到的 `get_image_state` 为最新参数。
- **离线验证**：以假模型 + 真实 `SessionToolExecutor` + 共享会话驱动 `ChatController`，验证「自然语言 → 工具调用 → 编辑会话参数变化 → 渲染结果变化 → 步骤与回复」全链路，不访问外网。

### 2.9 DSH MCP 注册与端到端测试（v0.0.8）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-DSHE2E-01 | DSH 注册端到端测试 | 离线假模型驱动 DSH headless 会话，经 stdio MCP 调用 RustPS 工具完成修图并保存 | P0 |
| F-DSHE2E-02 | DSH 注册示例与说明 | 提供可复制的补丁 YAML 与注册/运行说明文档 | P1 |

**DSH 注册端到端测试（v0.0.8）**

- **目的**：验证 RustPS MCP 服务可被 DeepSeek Harness（`dsh` CLI，`headless` profile）作为 stdio MCP 服务器注册，并在真实 DSH 会话中通过工具调用完成修图（打开 → 曝光 → 保存）。
- **测试入口**：`tests/dsh_mcp_e2e.rs` 中测试 `dsh_registers_rustps_mcp_and_edits_image`；仅当环境变量 `RUSTPS_DSH_E2E=1` 时真实执行，否则直接返回并通过（默认 `cargo test` 不依赖 dsh、不联网）。`dsh` 可执行文件优先取环境变量 `RUSTPS_DSH_BIN`，否则从 `PATH` 查找；找不到时提前返回并在 stdout 打印「跳过：…」。
- **离线模型**：测试内置假 OpenAI 兼容服务（`127.0.0.1` 随机端口，SSE 流式响应），按对话中已回传的工具结果数量推进脚本：第 1 轮返回工具调用 `mcp__rustps__open_image`，第 2 轮 `mcp__rustps__adjust_exposure`（`ev=1.0`），第 3 轮 `mcp__rustps__save_image`，第 4 轮返回文本；`tools` 为空的辅助请求（如标题生成）返回普通文本且不推进脚本。
- **临时注册方式**：测试写临时 DSH 补丁 YAML（`llm-pi-ai` 的 fake provider 指向假服务、`agent-default-model` 指向 fake/fake-model、`insert` 一条 `@deepseek-ai/dsh-mcp-client` 行：`serverName: rustps`、`transport: stdio`、`command: <测试构建的 rustps 可执行文件>`、`args: ["--mcp"]`、`failOnStartupError: true`），以临时 `DSH_HOME`（软链真实 `~/.dsh/profiles` 与存在的 `~/.dsh/skills`，会话写入临时目录，不污染真实 `~/.dsh/sessions`）执行：
  `dsh --profile headless --patch <补丁 YAML> --json "<修图任务>"`，超时 120 秒。
- **断言**：
  1. dsh 退出码为 0，NDJSON 最后的 `final` 事件 `reason.kind == "completed"`，`text` 为假模型返回的文本；
  2. 输出中至少各出现一次 `mcp__rustps__open_image` / `mcp__rustps__adjust_exposure` / `mcp__rustps__save_image` 的 `tool_call`，对应 `tool_result` 的 `status == "completed"` 且 `result` 含 `"ok":true`；
  3. 假服务收到的 `tools` 数组包含全部 7 个 `mcp__rustps__<工具名>`；
  4. 保存的输出文件存在、可解码，尺寸与输入一致（16x16），像素亮度显著高于输入（如输出 R 通道 > 输入 100）；
  5. 测试结束（含失败）清理临时目录、假服务线程与子进程。
- **示例与文档**：`docs/dsh/rustps-mcp.patch.yml` 为可复制的注册补丁模板（`command` 用占位说明）；`docs/dsh-mcp.md` 说明如何用 `--patch` 临时注册、工具名前缀 `mcp__rustps__`、在 DSH 会话中修图的示例与测试运行方式（`RUSTPS_DSH_E2E=1 cargo test --test dsh_mcp_e2e -- --nocapture`）。
- **范围外**：真实 LLM API 调用（测试只用假模型）；不修改 DSH 自身配置或安装目录；不修改 RustPS `src/` 生产代码（除非测试暴露 MCP 缺陷，见报告说明）。

### 2.10 模型档案与模型选择（v0.0.9）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-MODEL-01 | 模型档案存储 | `settings.json` 的 `models` 对象保存多套模型档案（档案 id、名称、Base URL、模型、API Key）与当前选中档案；缺省时由既有 `llm` 配置迁移生成「默认」档案 | P0 |
| F-MODEL-02 | 生效配置 | 当前选中档案 + 环境变量覆盖得到生效配置，对话控制器使用该配置；保存档案时同步写入 `llm` 键（兼容旧版与既有测试） | P0 |
| F-MODEL-03 | 模型列表拉取 | 从 OpenAI 兼容 `GET {base_url}/models` 拉取账号可用模型 id 列表，给出明确错误信息 | P1 |
| F-MODEL-04 | 对话面板模型选择 | 对话面板标题行右侧显示当前模型按钮，点击展开档案菜单，可切换档案；切换后立即生效并持久化 | P0 |
| F-MODEL-05 | 设置页档案管理 | 设置「AI」页可编辑当前档案名称、在档案列表间切换、新建档案、删除档案（至少保留一个） | P1 |
| F-MODEL-06 | 设置页模型列表 | 设置「AI」页可「获取模型列表」并在结果列表中点击选择模型，填入模型输入框 | P1 |

**模型档案与模型选择（v0.0.9）**

- **存储结构**：`settings.json` 新增 `models` 对象：`{"profiles": [{"id": "...", "name": "...", "base_url": "...", "model": "...", "api_key": "..."}], "active_id": "..."}`；其他键（`theme`、`llm`）保留。`llm` 键与当前选中档案同步（保存时写入选中档案的配置）。
- **默认与迁移**：`models` 缺失或无效时，由 `llm` 配置迁移生成单个档案：`id = "default"`、`name = "默认"`、其 `base_url`/`model`/`api_key` 取自 `llm`（`llm` 缺失则取默认配置 `https://api.openai.com/v1` / `gpt-4o-mini` / 空 Key）。`active_id` 悬空或为空但有档案时回退到第一个档案；档案列表为空时视为未选中。
- **档案操作**：切换选中档案（不存在的 id 不生效）；按 id 新增或替换档案；按 id 删除档案（删除当前选中档案时回退到剩余第一个档案，删光后无选中）；新建档案 id 取最小未占用的 `profile-1`、`profile-2`…；档案名称校验：去首尾空白后非空、字符数不超过 40（错误文案「档案名称不能为空」「档案名称不能超过 40 个字符」）；档案展示文本为「名称 · 模型 id」。
- **生效配置**：`effective_model_config(settings, env)` = 选中档案的 `LlmConfig` 再应用 `RUSTPS_LLM_API_KEY` / `RUSTPS_LLM_BASE_URL` / `RUSTPS_LLM_MODEL` 覆盖；应用启动、保存设置、切换档案后都会重新解析并更新对话控制器；有环境变量覆盖时设置页继续显示原有提示。
- **模型列表**：`GET {base_url.trim_end_matches('/')}/models`，头 `Authorization: Bearer {api_key}`；响应解析 `data` 数组中的非空字符串 `id`（保持顺序，跳过非字符串或空 id）。非法 JSON 返回以「模型列表响应不是合法 JSON：」开头的错误，缺少 `data` 数组返回「模型列表响应缺少 data 数组」，HTTP 非 2xx 返回以「获取模型列表失败：HTTP 状态码 {code}」开头的错误（有正文时附截断后的响应片段），网络错误以「获取模型列表网络请求失败：」开头；API Key 空白时直接返回未配置错误且不发请求。
- **对话面板**：标题行右侧模型按钮（元素 id `chat-model-button`）显示当前档案的「名称 · 模型 id」与下拉指示；点击展开/收起菜单；菜单列出全部档案（每项 id `chat-model-option-<档案id>`，文本为档案展示文本）；点击某项切换该档案，立即保存、更新控制器配置、刷新设置页输入框并收起菜单；无档案时不显示按钮文字以外的内容。
- **设置「AI」页**：新增「档案名称」输入框（id `ai-profile-name-input`）、档案列表（每项 id `ai-profile-option-<档案id>`，点击切换并重载全部输入框）、「新建档案」按钮（id `ai-profile-new`，以当前输入框的值复制新档案，名称「新档案」）、「删除档案」按钮（id `ai-profile-delete`，仅剩一个档案时不删除并提示「至少保留一个模型档案」）、「获取模型列表」按钮（id `ai-models-fetch`，用当前输入值校验并解析生效配置后后台请求；加载中显示「加载中…」；失败在页面显示错误；成功后显示可点击的模型 id 列表，每项 id `ai-model-option-<序号>`，点击填入模型输入框）。「保存」（id `ai-settings-save`）校验三字段与档案名称后写回当前选中档案并立即生效。
- **离线验证**：模型档案存储/迁移/切换/增删与名称校验用临时目录的 `settings.json` 验证；模型列表用 `127.0.0.1` 假 HTTP 服务验证请求方法、路径、`Authorization` 头与错误分支，不访问外网。

---

### 2.11 流式调用与取消（v0.0.10）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-STREAM-01 | SSE 流式响应解析 | 解析 `data:` 行、`[DONE]`、文本增量与工具调用分片合并 | P0 |
| F-STREAM-02 | 流式请求 | OpenAI 兼容 chat/completions 带 `stream: true`，逐行读取 SSE | P0 |
| F-STREAM-03 | 模型接口兼容 | `ChatModel` 增加带默认实现的 `complete_stream`，旧实现自动回退到非流式 | P0 |
| F-STREAM-04 | 控制器流式发送 | `send_stream` 提供文本增量回调与取消检查；`send` 行为保持不变 | P0 |
| F-STREAM-05 | 取消生成 | 请求前、流读取中、工具执行前检查取消；取消时回滚本轮历史与步骤并返回「已取消生成」 | P0 |
| F-STREAM-06 | 界面流式显示 | 等待回复时显示流式文本增量（无增量时仍显示「思考中…」），底部显示「停止」按钮 | P0 |
| F-STREAM-07 | 停止与恢复 | 点击「停止」置取消标志；回复结束（成功/失败/取消）后恢复输入框与发送按钮 | P1 |

**流式调用与取消（v0.0.10）**

- **SSE 解析**：`sse_data_payload(line)` 识别 `data:` 行（去行尾空白后以 `data:` 开头，返回 trim 后的载荷）；注释行、`event:`、`id:`、空行忽略。载荷为 `[DONE]` 时标记流结束；其它载荷必须是合法 JSON：载荷含 `error` 时透传为「LLM 流式响应错误：…」（v0.2.4 起，见 §2.30）；`choices` 为空数组或为 `null` 时视为用量/保活控制帧，忽略并继续；`choices` 缺失或首项不是对象时报「SSE 响应缺少 choices[0]」。`choices[0].delta.content` 非空时作为文本增量追加并回调；`choices[0].delta.tool_calls` 按 `index` 合并 `id`、`function.name`、`function.arguments` 分片；流结束未解析到任何 choices 时报「流式响应为空」。
- **流式请求**：`chat_completion_stream(config, messages, tools, on_delta, should_cancel)` 与 `chat_completion` 相同的请求与错误文案，请求体增加 `"stream": true`；用 `response.into_reader()` 逐行读取并喂给解析器；每行前后检查 `should_cancel()`，为真立即返回「已取消生成」并停止读取。
- **模型接口兼容**：`ChatModel::complete_stream(...)` 默认检查取消后调用 `complete`（`on_delta` 忽略），因此既有只实现 `complete` 的测试假模型无需改动。
- **控制器**：`send_stream(user_text, on_delta, should_cancel)` 在未配置、请求前、响应返回后、每个工具执行前检查取消；取消时 `history.truncate(turn_start)` 并清空 `steps`，不写出半截 assistant 消息；`send` 等价于无回调、永不取消的 `send_stream`。
- **界面**：`ChatState` 增加 `streaming: String` 与 `begin_streaming/append_streaming/take_streaming`；等待回复时流式文本显示为 AI 块（角色标签「AI」+ 正文），无增量时显示「思考中…」；底部按钮在等待回复时变为「停止」（id `chat-cancel`），点击置取消标志；完成后输入框重新启用并恢复焦点。
- **后台线程与界面线程通信**：后台任务通过 `std::sync::mpsc::channel` 发送 `Delta(String)` / `Done(Result<(String, Vec<ExecutedStep>), String>)` 事件，界面线程用 `BackgroundExecutor::timer` 每 30ms 轮询排空通道并刷新；不改 GPUI 事件循环模型。
- **离线验证**：SSE 解析与流式 HTTP 客户端用 `127.0.0.1` 假服务与假 `ChatModel` 验证；不访问外网。

---

---

### 2.12 会话管理与上下文（v0.0.11）

> v0.1.2 起：内置对话改为「一张图片即一个会话」，移除手动多会话管理，会话模型与迁移见 §2.20。以下 v0.0.11 记录保留作历史。

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-SESSION-01 | 多会话管理 | 对话面板可新建、切换、重命名、删除会话；至少保留一个会话；会话标题随首条消息自动生成 | P0 |
| F-SESSION-02 | 会话持久化 | 会话列表、消息与执行步骤保存到配置目录 `sessions.json`，重启后恢复当前会话与历史 | P0 |
| F-SESSION-03 | 会话切换与控制器历史同步 | 新建 / 切换 / 删除会话时，对话面板消息与控制器历史同步；控制器历史始终以系统提示开头 | P0 |
| F-SESSION-04 | 工具结果截断 | 超过 12,000 字符的工具结果在写入上下文前保留头 4,000 字符与尾 4,000 字符，中间以截断标记说明 | P0 |
| F-SESSION-05 | 上下文预算裁剪 | 每次模型请求前，若历史（不含系统提示）超过 24,000 字符，从最新消息向前保留并丢弃最旧消息；切点落在用户消息边界 | P0 |
| F-SESSION-06 | 取消回滚兼容裁剪 | 取消本轮时从历史末尾逐条弹出直到移除本轮用户消息；不恢复已被裁剪的旧消息 | P1 |
| F-SESSION-07 | 会话菜单界面 | 对话面板标题栏显示当前会话标题并可展开菜单：会话列表、新建、重命名（输入框 + 确认）、删除 | P1 |

**会话管理与上下文（v0.0.11）**

- **会话模型**（新模块 `src/chat_sessions.rs`，`lib.rs` 导出）：
  - `SessionRole { User, Assistant, System }`（serde 小写）；`SessionStep { tool: String, arguments: serde_json::Value, ok: bool, error: Option<String> }`；`SessionMessage { role: SessionRole, content: String, steps: Vec<SessionStep> }`；`ChatSession { id: String, title: String, messages: Vec<SessionMessage> }`；`ChatSessions { sessions: Vec<ChatSession>, active_id: Option<String> }`（均 `#[serde(default)]` 容错）。
  - `ChatSessions` 方法：`Default` → 一个 id `session-1`、标题「新会话」的会话且 active；`active() -> Option<&ChatSession>`；`active_id() -> Option<&str>`；`set_active(&mut self, id: &str) -> bool`（未知 id 返回 false 且不变）；`new_session(&mut self) -> String`（取最小未占用的 `session-<n>`，标题「新会话」，追加后设为 active，返回 id）；`upsert(&mut self, session: ChatSession)`（同 id 替换，否则追加）；`remove(&mut self, id: &str) -> bool`（删除后若为空则补一个默认会话；若删的是 active 则 active 落到第一个会话）；`rename(&mut self, id: &str, title: &str) -> bool`（trim 后为空按「新会话」处理？否：空标题拒绝返回 false 且不改；成功返回 true）；`normalize(&mut self)`（保证至少一个会话、active_id 指向存在的会话，否则取第一个）；`auto_title(text: &str) -> String`（trim，取前 20 个字符，超出加「…」；空文本返回「新会话」）。
  - 类型转换：`session_messages_from_chat(&[crate::ui::chat::ChatMessage]) -> Vec<SessionMessage>`；`chat_messages_from_session(&[SessionMessage]) -> Vec<crate::ui::chat::ChatMessage>`（`ExecutedStep` 与 `SessionStep` 互转，保留 tool/arguments/ok/error）；`llm_history_from_session(&[SessionMessage]) -> Vec<crate::llm::client::ChatMessage>`（跳过 System，User → `ChatMessage::user`，Assistant → `ChatMessage::assistant_text`，不重放工具步骤）。
  - 持久化：`sessions_path_for(platform: crate::settings::SettingsPlatform, env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf>`（与 `settings.json` 同目录的 `sessions.json`）；`load_chat_sessions_from(&Path) -> ChatSessions`（缺失或非法 JSON 返回默认单会话）；`load_chat_sessions() -> ChatSessions`；`save_chat_sessions_to(&Path, &ChatSessions) -> io::Result<()>`（`serde_json::to_string_pretty`，自动建目录）；`save_chat_sessions(&ChatSessions) -> io::Result<()>`。
- **上下文预算**（新模块 `src/llm/context.rs`）：
  - 常量：`MAX_HISTORY_CHARS = 24_000`、`MAX_TOOL_RESULT_CHARS = 12_000`、`TOOL_RESULT_HEAD_CHARS = 4_000`、`TOOL_RESULT_TAIL_CHARS = 4_000`。
  - `estimate_message_chars(&ChatMessage) -> usize`：按字符数估算（`chars().count()`），System/User 计 content + 8；Assistant 计 content 字符 + 每个 tool_call 的 id/name/arguments 字符 + 每条 8 共 8；Tool 计 content + tool_call_id + 8。
  - `estimate_history_chars(&[ChatMessage]) -> usize`：各消息估算之和。
  - `compact_tool_result(tool: &str, content: &str) -> String`：字符数 ≤ `MAX_TOOL_RESULT_CHARS` 原样返回；否则保留前 `TOOL_RESULT_HEAD_CHARS` 字符 + 换行 + 标记行 `[TOOL RESULT COMPACTED FOR CONTEXT] 原始 {total} 字符，已省略 {omitted} 字符（工具 {tool}）` + 换行 + 末 `TOOL_RESULT_TAIL_CHARS` 字符。
  - `trim_history(history: &mut Vec<ChatMessage>, budget_chars: usize) -> usize`：返回移除的消息条数。规则：① 若总估算 ≤ budget 返回 0；② 若首条为 System 则永不移除它；③ 从末尾向前累加估算，保留不超过 budget 的最长后缀；④ 将后缀起点前移到最近的 User 消息（若起点消息不是 User，向后移动到下一条 User；找不到 User 则只保留最后一条消息）；⑤ `drain` 移除被丢弃的消息；若移除后只剩 System，则保留最后一条消息。
- **控制器**（`src/llm/controller.rs`）：
  - 每次 `complete_stream` 调用前调用 `trim_context()`（`trim_history(&mut self.history, MAX_HISTORY_CHARS)`）。
  - 工具结果写入历史前经 `compact_tool_result(&call.name, &result.to_string())` 截断；`steps` 仍记录原始参数与 ok/error。
  - `pub fn trim_context(&mut self) -> usize`（返回移除条数）；`pub fn set_history(&mut self, messages: Vec<ChatMessage>)`（`history = [system(SYSTEM_PROMPT)] + 传入的非 System 消息`，清空 `steps`）；`pub fn clear_history(&mut self)`（`history = [system(SYSTEM_PROMPT)]`，清空 `steps`）。
  - 取消回滚：`send_stream` 不再依赖 `turn_start` 下标，改为从 `history` 末尾逐条弹出，直到弹出 content 等于本轮 `user_text` 的 User 消息为止（找不到该 User 消息则弹到只剩系统提示为止），并清空 `steps`。
- **界面与 App 集成**（`src/ui/chat.rs`、`src/app.rs`）：
  - `render` 增加会话标题栏：按钮 id `chat-session-button`，文本「{当前会话标题} ▾」；点击 `App::toggle_session_menu`。菜单展开时在标题下方渲染：每个会话项 `chat-session-option-<id>`（当前会话高亮 `active_bg`）、新建按钮 `chat-session-new`、重命名按钮 `chat-session-rename`、重命名输入框（`TextInput`，id `chat-session-rename-input`，预填当前标题，Enter 提交）与确认按钮 `chat-session-rename-confirm`、删除按钮 `chat-session-delete`。等待回复期间（`is_busy`）以上会话操作忽略。
  - `App` 新增字段：`chat_sessions: ChatSessions`、`session_menu_open: bool`、`renaming_session: bool`、`session_name_input: Entity<TextInput>`。
  - 启动：`load_chat_sessions()`；`ChatState.messages = chat_messages_from_session(active.messages)`；`chat_controller.set_history(llm_history_from_session(active.messages))`。
  - `send_chat`：推送用户消息后，若当前会话 `messages` 为空则设标题 `auto_title(&text)`；把当前消息写回当前会话并 `save_chat_sessions`（保存失败仅忽略，不阻塞对话）。
  - `finish_chat`（成功/失败/取消后）同样把当前消息写回当前会话并保存。
  - `select_session(id)`：若 `is_busy` 或 id 等于当前则关闭菜单返回；先把当前消息写回当前会话，`set_active`，装载目标会话消息与控制器历史，清空流式文本与 `renaming_session`，关闭菜单，`save_chat_sessions`。
  - `new_chat_session()`：若 `is_busy` 忽略；保存当前消息 → `new_session()` → 清空 `ChatState.messages`、`clear_history()`、清 `streaming`、关闭菜单与重命名、保存。
  - `delete_chat_session()`：若 `is_busy` 忽略；删除当前会话 → 装载新的 active 会话消息与控制器历史 → 清空流式文本 → 关闭菜单 → 保存。
  - `confirm_rename_session()`：取 `session_name_input` 值 trim，非空则 `rename(active_id, name)` 并保存、关闭重命名；为空则仅关闭重命名不修改。
- **离线验证**：会话存储与预算纯逻辑用临时文件 / 内存数据验证；控制器裁剪用假 `ChatModel` 捕获请求中的 `messages` 验证，不访问外网。

### 2.13 技能与记忆（v0.0.12）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-SKILL-01 | 技能目录加载 | 从配置目录 `skills/<id>/SKILL.md` 加载技能（可选 front matter 提供 name/description），按 id 排序；目录缺失为空 | P0 |
| F-SKILL-02 | 技能索引注入 | 系统提示中只列出技能 id 与描述，不注入正文；正文按需通过工具读取 | P0 |
| F-SKILL-03 | 按需加载工具 | 存在技能时模型工具列表额外包含 `use_skill`（参数 `{"name": "<技能 id 或名称>"}`），返回技能正文；未知技能返回错误并记录失败步骤；无技能时工具仍为 7 个 | P0 |
| F-MEM-01 | 长期记忆存储 | 用户偏好文本保存到配置目录 `memory.json`（`{"notes": "..."}`），按行拆条注入系统提示 | P0 |
| F-MEM-02 | 记忆编辑界面 | 设置弹窗 AI 页新增「长期记忆」输入框（id `ai-memory-input`），随保存 AI 设置一并持久化并立即作用于下一次请求 | P1 |
| F-SKILL-04 | 技能格式说明 | 在 README 或 docs 中说明 `skills/<id>/SKILL.md` 与 front matter 格式（由文档记录，不强制测试） | P2 |

**技能与记忆（v0.0.12）**

- **技能解析**（`src/llm/skills.rs`）：
  - `Skill { id: String, name: String, description: String, body: String }`。
  - `parse_skill(id: &str, content: &str) -> Skill`：内容（trim 后）以 `---` 开头时解析 front matter：第一条 `---` 行与下一条 `---` 行之间为 `key: value`（支持 `name`、`description`，值 trim）；其余为正文（trim）；缺 `name` 用 `id`，缺 `description` 用正文第一条非空行。无 front matter 时 `name = id`、`description = 正文第一条非空行`、`body = content.trim()`。
  - `load_skills_from(dir: &Path) -> Vec<Skill>`：读取每个子目录的 `SKILL.md`（不存在跳过；目录缺失返回空）；按 `id` 升序排序。
  - `skills_dir() -> Option<PathBuf>`（配置目录下的 `skills`：Windows `%APPDATA%/RustPS/skills`，Unix `$XDG_CONFIG_HOME|~/.config/rustps/skills`）；`load_skills() -> Vec<Skill>`。
  - `find_skill<'a>(skills: &'a [Skill], name: &str) -> Option<&'a Skill>`：先精确匹配 `id`，否则忽略大小写匹配 `id` 或 `name`。
  - `skills_index_prompt(skills: &[Skill]) -> String`：空返回空串；否则以两个换行开头，含「可用技能（需要时调用 use_skill 工具读取正文）：」标题，每项一行 `- {id}：{description}`。
  - `USE_SKILL_TOOL_NAME = "use_skill"`；`skill_tool_definitions() -> Vec<Value>`：一个 OpenAI 函数工具定义，`name`、`description`（中文说明如何读取技能正文）、`parameters = {"type":"object","properties":{"name":{"type":"string","description":"技能 id"}},"required":["name"]}`。
  - `execute_skill_tool(skills: &[Skill], name: &str, arguments: &Value) -> Value`：`arguments["name"]` 缺失或非字符串 → `{"ok":false,"error":"use_skill 缺少技能名"}`；找不到技能 → `{"ok":false,"error":"未知技能：{name}"}`；成功 → `{"ok":true,"skill": id, "name": ..., "description": ..., "body": ...}`。
- **记忆**（`src/llm/memory.rs`）：
  - `MEMORY_PROMPT_PREFIX = "用户长期偏好与约定（请在修图时遵循）："`。
  - `normalize_memory_notes(text: &str) -> Vec<String>`：按 `
` 拆分、trim、丢弃空行（保留重复条目）。
  - `memory_prompt(notes: &str) -> String`：无有效条目返回空串；否则 `"

" + 前缀 + "
" + 每行 "- {entry}"`（行间 `
`）。
  - `memory_path_for(platform, env) -> Option<PathBuf>`（配置目录 `memory.json`）；`load_memory_from(path) -> String`（JSON `{"notes": "..."}`，缺失/非法 JSON → 空串）；`load_memory() -> String`；`save_memory_to(path, notes) -> io::Result<()>`（pretty JSON，自动建目录）；`save_memory(notes) -> io::Result<()>`。
- **控制器**（`src/llm/controller.rs`）：
  - 字段 `skills: Vec<Skill>`、`memory: String`（默认空）；`set_skills(&mut self, skills: Vec<Skill>)`、`set_memory(&mut self, notes: impl Into<String>)`；`system_prompt(&self) -> String` 返回 `SYSTEM_PROMPT + skills_index_prompt(&skills) + memory_prompt(&memory)`；设置时若 `history[0]` 为 System 则替换其内容，并保留其它消息。
  - 工具列表 = `llm_tools()` + 存在技能时追加 `skill_tool_definitions()`；请求与 `run_tool_call` 使用该列表。
  - `run_tool_call`：`call.name == USE_SKILL_TOOL_NAME` 时走 `execute_skill_tool`（不调用 `ToolExecutor`），结果经 `compact_tool_result` 后写入历史，并记录 `ExecutedStep`（成功/失败判定与 MCP 工具一致）。
  - `set_history` / `clear_history` 的系统提示使用 `system_prompt()`（保留技能与记忆注入）。
- **界面与 App**（`src/ui/settings.rs`、`src/app.rs`）：
  - AI 设置页新增「长期记忆」输入框（`TextInput`，id `ai-memory-input`，提示文本可含「每行一条」），预填 `load_memory()`。
  - `save_ai_settings`：保存 LLM 配置成功后，`memory::save_memory(memory 输入值.trim())`，成功后 `chat_controller.set_memory(...)`；失败则 `ai_save_status = Err("保存记忆失败：…")`。
  - `App::new`：启动时 `load_skills()` 与 `load_memory()` 传入控制器（构造后 `set_skills` / `set_memory`）。
- **文档**：`docs/skills.md` 说明 `skills/<id>/SKILL.md` 与 front matter 格式、`use_skill` 工具、`memory.json` 位置（本任务交付物）。
- **离线验证**：技能解析、加载、提示与工具纯逻辑测试；控制器用假 `ChatModel` 验证 `use_skill` 流程与工具数量；记忆文件读写用临时目录。
### 2.14 撤销与重做（v0.0.13）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-UNDO-01 | 参数级撤销/重做 | 手动调整与 AI 工具调用对编辑参数的修改都可撤销、重做；每次撤销恢复上一组编辑参数并重新渲染预览 | P0 |
| F-UNDO-02 | 拖拽合并 | 一次连续滑块拖拽只产生一条历史记录，不逐帧记录 | P0 |
| F-UNDO-03 | 快捷键与按钮 | Ctrl+Z 撤销、Ctrl+Shift+Z / Ctrl+Y 重做（macOS 同时支持 Cmd）；工具栏提供撤销/重做按钮，无可用历史时禁用灰显 | P0 |
| F-UNDO-04 | 历史边界 | 历史最多保留 50 条，超出丢弃最旧；撤销后做新的编辑会清空重做栈 | P1 |

**撤销与重做（v0.0.13）**

- **范围**：所有写入 `EditParams` 的操作——手动曝光、旋转、裁剪确认、色温/色调、重置、自动白平衡，以及 AI/MCP 工具执行（`adjust_exposure`、`rotate`、`crop`、`adjust_white_balance`）。打开新图片或切换图片属于新会话，历史为空（不跨图片撤销）。
- **历史单位**：每次参数集合发生变化记一条（`before` 参数快照，`after` 不存，撤销时把当前参数压入重做栈）。参数无变化（无操作）不记历史。
- **拖拽合并**：一次连续拖拽（曝光、角度、色温、色调滑块从按下到松开）合并为一条记录：按下时记录交互前参数，拖动过程中的多次写入不单独记，松开时如与交互前不同则记一条。交互期间点「重置」/「自动」等非拖拽操作仍各自记条。
- **撤销/重做语义**：撤销弹出最近一条 `before` 快照恢复为当前参数，并把撤销前参数压入重做栈；重做反之。撤销/重做后按新参数重新渲染，替换共享预览文档并递增文档修订号，界面控件（曝光栏、白平衡栏、旋转角度、裁剪状态）随之同步；若渲染尺寸变化（裁剪/旋转被撤销或重做）则重置视图并退出裁剪模式。撤销/重做期间如果对话正在生成（`is_busy`），忽略本次操作。
- **状态提示**：撤销成功状态栏显示「已撤销」，重做显示「已重做」，无可撤销/重做时无提示且不修改任何状态。
- **快捷键**：`ctrl-z` 撤销、`ctrl-shift-z` 与 `ctrl-y` 重做，另绑 `cmd-z`、`cmd-shift-z`、`cmd-y`（macOS）。焦点在文本输入框内时不拦截（由输入框自行处理）。
- **按钮**：工具栏左侧新增「撤销」「重做」两个按钮（id `undo-button`、`redo-button`），有对应历史时可点击，否则禁用（降低不透明度且不响应点击）。

### 2.15 滤镜预设（v0.0.14）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-FILTER-01 | 滤镜预设 | 提供 6 种预设：原图、黑白、怀旧、暖调、冷调、鲜艳，作用于渲染后的最终像素 | P0 |
| F-FILTER-02 | 手动选择 | 调整栏新增「滤镜」页签，点击预设按钮立即应用并刷新预览，选中项高亮 | P0 |
| F-FILTER-03 | 状态与撤销 | 滤镜属于编辑参数：可撤销/重做、随渲染结果保存，AI 可见可改 | P0 |
| F-FILTER-04 | MCP 工具 | 新增 `apply_filter` 工具（参数 `preset`），返回 `before`/`after` 参数 | P0 |

**滤镜预设（v0.0.14）**

- **预设标识与名称**：`none` 原图、`black_white` 黑白、`sepia` 怀旧、`warm` 暖调、`cool` 冷调、`vivid` 鲜艳。
- **应用顺序**：旋转 → 裁剪 → 曝光 → 白平衡 → 滤镜。滤镜不改变图像尺寸与 alpha 通道。
- **像素公式**：对每个像素的 R/G/B 计算，结果四舍五入并钳制到 0..=255；`luma = 0.299r + 0.587g + 0.114b`：
  - `none`：不变
  - `black_white`：三通道均设为 `luma`
  - `sepia`：`r' = 0.393r + 0.769g + 0.189b`；`g' = 0.349r + 0.686g + 0.168b`；`b' = 0.272r + 0.534g + 0.131b`
  - `warm`：`r' = 1.08r + 8`；`g' = g`；`b' = 0.92b`
  - `cool`：`r' = 0.92r`；`g' = g`；`b' = 1.08b + 8`
  - `vivid`：`c' = luma + (c - luma) × 1.35`
- **参数与工具**：`params` JSON 增加 `"filter": "<id>"`（`get_image_state` 的 `params`、`before`/`after` 都包含）；`apply_filter` 参数 `{"preset": "<id>"}`，缺参数/非字符串按参数解析错误返回，未知预设返回「应用滤镜失败：未知滤镜 {id}」，未打开图片返回「尚未打开图片」。
- **界面**：调整栏页签「曝光 / 白平衡 / 滤镜」（id `adjust-tab-filter`）；滤镜页签为横向排列的 6 个预设按钮（id `filter-none`、`filter-black_white` 等），文字为中文名称；当前选中项强调色高亮；点击后立即应用并刷新预览，不弹窗。最小窗口 1024×768 下页签与 6 个按钮总宽不超过预览列宽。
- **撤销**：切换滤镜走与其他手动调整相同的历史记录（一次点击一条记录）；撤销/重做后选中高亮与预览同步恢复。

### 2.16 色阶（v0.0.15）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-LEVELS-01 | 色阶调整 | 黑场（0..254）、白场（1..255）、伽马（0.1..10）三个参数作用于 RGB 通道 | P0 |
| F-LEVELS-02 | 手动交互 | 调整栏新增「色阶」页签：黑场/白场/伽马滑块、「自动」「重置」按钮，拖动实时预览 | P0 |
| F-LEVELS-03 | 自动色阶 | 按原图 RGB 通道最小/最大值自动设置黑场与白场（对比度过低时报错） | P1 |
| F-LEVELS-04 | 状态与撤销 | 色阶属于编辑参数：可撤销/重做、随渲染结果保存，AI 可经 MCP 工具修改 | P0 |
| F-LEVELS-05 | MCP 工具 | 新增 `adjust_levels` 工具（`black_point`、`white_point`、`gamma`），返回 `before`/`after` | P0 |

**色阶（v0.0.15）**

- **参数与校验**：`black_point ∈ [0, 254]`、`white_point ∈ [1, 255]`、`gamma ∈ [0.1, 10]`，三者都必须是有限数，且 `white_point - black_point >= 1`；不满足时返回错误（错误消息说明具体字段或「白场必须大于黑场」）。
- **像素公式**：对每个像素的 R/G/B 通道值 `v`（0..=255）：`x = clamp((v - black_point) / (white_point - black_point), 0, 1)`；`y = x^(1 / gamma)`；`out = round(y × 255)` 钳制到 0..=255；alpha 通道保持不变；默认值 `(0, 255, 1.0)` 时结果逐字节不变。
- **渲染顺序**：旋转 → 裁剪 → 曝光 → 白平衡 → 色阶 → 滤镜。
- **自动色阶**：取原图全部像素 R/G/B 通道的最小值与最大值作为 `black_point` 与 `white_point`（`gamma = 1.0`）；若 `max - min < 1` 返回错误「无法自动计算色阶：图像对比度过低」，参数保持不变。
- **参数与工具**：`params` JSON 增加 `"levels": {"black_point": f32, "white_point": f32, "gamma": f32}`（`get_image_state`、`before`/`after` 均包含）；`adjust_levels` 三个参数均为必填，缺字段/类型错按参数解析错误返回，校验失败返回「色阶调整失败：…」，未打开图片返回「尚未打开图片」。
- **界面**：调整栏页签顺序 曝光 / 白平衡 / 滤镜 / 色阶（id `adjust-tab-levels`）；色阶页签下调整栏高度 84px（两行），其余页签维持 48px。第一行：黑场滑块（id `levels-black-slider`，显示 0..254 整数）、白场滑块（id `levels-white-slider`）；第二行：伽马滑块（id `levels-gamma-slider`，显示两位小数）、「自动」（id `levels-auto`）、「重置」（id `levels-reset`，恢复 0 / 255 / 1.0）。滑块轨道宽 64px、数值宽 44px；拖动实时预览并在松开时合并为一条历史记录。

### 2.17 细节（降噪与锐化）（v0.0.16）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-DETAIL-01 | 降噪 | 降噪强度 0..1，3×3 邻域均值按强度混合平滑 | P0 |
| F-DETAIL-02 | 锐化 | 锐化强度 0..3，基于 3×3 邻域均值的反锐化掩膜（USM） | P0 |
| F-DETAIL-03 | 手动交互 | 调整栏新增「细节」页签：锐化/降噪滑块与「重置」按钮，拖动实时预览 | P0 |
| F-DETAIL-04 | 状态与撤销 | 细节属于编辑参数：可撤销/重做、随渲染结果保存，AI 可经 MCP 工具修改 | P0 |
| F-DETAIL-05 | MCP 工具 | 新增 `adjust_detail` 工具（`sharpen_amount`、`denoise_strength`），返回 `before`/`after` | P0 |

**细节（v0.0.16）**

- **参数与校验**：`sharpen_amount ∈ [0, 3]`、`denoise_strength ∈ [0, 1]`，都为有限数；非有限数返回「细节参数必须是有限数值」；`sharpen_amount` 越界返回「锐化强度 {v} 超出允许范围 [0, 3]」；`denoise_strength` 越界返回「降噪强度 {v} 超出允许范围 [0, 1]」。
- **像素公式**：对每个像素取 3×3 邻域（越界坐标按边缘复制）的 R/G/B 均值 `m`。
  - 降噪（先执行）：`out_d = round(v + (m - v) × denoise_strength)`，其中 `m` 为输入图的邻域均值；`denoise_strength = 0` 时降噪后逐字节不变。
  - 锐化（后执行）：对降噪后的图像重新计算 3×3 邻域均值 `m_d`，`out = round(d + sharpen_amount × (d - m_d))`；`sharpen_amount = 0` 时逐字节不变。
  - 结果钳制到 0..=255，alpha 通道原样保留，尺寸不变；默认值 `(0, 0)` 逐字节不变。
- **渲染顺序**：旋转 → 裁剪 → 曝光 → 白平衡 → 色阶 → 滤镜 → 降噪 → 锐化。
- **参数与工具**：`params` JSON 增加 `"detail": {"sharpen_amount": f32, "denoise_strength": f32}`（`get_image_state`、`before`/`after` 均包含）；`adjust_detail` 两个参数均为必填，缺字段/类型错按参数解析错误返回，校验失败返回「细节调整失败：…」，未打开图片返回「尚未打开图片」。
- **界面**：调整栏页签顺序 曝光 / 白平衡 / 滤镜 / 色阶 / 细节（id `adjust-tab-detail`）；细节页签为单行（高 48px）：「锐化」滑块（id `detail-sharpen-slider`，范围 0..3，步进 0.05，显示两位小数）、「降噪」滑块（id `detail-denoise-slider`，范围 0..1，步进 0.01，显示两位小数）、「重置」按钮（id `detail-reset`，恢复 0 / 0）。轨道宽 56px、数值宽 44px；拖动实时预览并在松开时合并为一条历史记录。


### 2.18 曲线（v0.0.17）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-CURVE-01 | 曲线调整 | 色调曲线 5 个锚点（0 与 255 固定，暗部 64、中间调 128、高光 192 三点的输出值 0..255 可调） | P0 |
| F-CURVE-02 | 手动交互 | 调整栏新增「曲线」页签：暗部/中间调/高光滑块与「重置」按钮，拖动实时预览 | P0 |
| F-CURVE-03 | 状态与撤销 | 曲线属于编辑参数：可撤销/重做、随渲染结果保存，AI 可经 MCP 修改 | P0 |
| F-CURVE-04 | MCP 工具 | 新增 `adjust_curve` 工具（`shadows`、`midtones`、`highlights`），返回 `before`/`after` | P0 |

**曲线（v0.0.17）**

- **参数与校验**：`shadows ∈ [0, 255]`、`midtones ∈ [0, 255]`、`highlights ∈ [0, 255]`，都为有限数；非有限数返回「曲线参数必须是有限数值」；`shadows` 越界返回「暗部点 {v} 超出允许范围 [0, 255]」；`midtones` 越界返回「中间调点 {v} 超出允许范围 [0, 255]」；`highlights` 越界返回「高光点 {v} 超出允许范围 [0, 255]」。
- **像素映射**：用 256 项 LUT 对 R/G/B 三通道做同一映射（alpha 原样、尺寸不变）。锚点为 `(0, 0)`、`(64, shadows)`、`(128, midtones)`、`(192, highlights)`、`(255, 255)`；对每个输入 `x ∈ 0..=255`，找到所在锚点区间 `[x0, x1]`，按 `y = y0 + (y1 - y0) × (x - x0) / (x1 - x0)` 线性插值，四舍五入并钳制到 0..=255 得到 `lut[x]`。默认值 `(64, 128, 192)` 时 LUT 为恒等映射、结果逐字节不变。
- **渲染顺序**：旋转 → 裁剪 → 曝光 → 白平衡 → 色阶 → 曲线 → 滤镜 → 降噪 → 锐化。
- **参数与工具**：`params` JSON 增加 `"curve": {"shadows": f32, "midtones": f32, "highlights": f32}`（`get_image_state`、`before`/`after` 均包含）；`adjust_curve` 三个参数均为必填，缺字段/类型错按参数解析错误返回，校验失败返回「曲线调整失败：…」，未打开图片返回「尚未打开图片」。
- **界面**：调整栏页签顺序 曝光 / 白平衡 / 滤镜 / 色阶 / 曲线 / 细节（id `adjust-tab-curve`）；曲线页签下调整栏高度 84px（两行），其余页签维持原高度。第一行：暗部滑块（id `curve-shadows-slider`，0..255 整数）、中间调滑块（id `curve-midtones-slider`）；第二行：高光滑块（id `curve-highlights-slider`）、「重置」按钮（id `curve-reset`，恢复 64 / 128 / 192）。滑块轨道宽 64px、数值宽 44px；拖动实时预览并在松开时合并为一条历史记录。


### 2.19 操作历史面板与历史跳转（v0.1.1）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-HIST-01 | 历史条目与标签 | 编辑会话按“从旧到新”列出所有历史状态（含当前状态），每个状态带人类可读的操作标签（如「曝光 +1.00 EV」「滤镜 黑白」） | P0 |
| F-HIST-02 | 历史面板 | 工具栏新增「历史」按钮，打开历史面板列出全部条目，当前状态高亮 | P0 |
| F-HIST-03 | 任意跳转 | 点击历史条目可跳转到该状态（批量撤销/重做），预览、调整栏、工具条与状态栏立即同步 | P0 |
| F-HIST-04 | 标签推导 | 标签由相邻前后参数自动推导，不单独存储；撤销/重做/跳转后标签保持不变 | P0 |
| F-HIST-05 | 历史视图与撤销栈一致 | 历史面板条目与撤销/重做共用同一历史栈；拖拽合并为一条、上限 50 条、跳转不产生新记录 | P0 |

**操作历史面板与历史跳转（v0.1.1）**

- **历史条目视图**：状态序列 = 撤销栈（从最旧到最新）+ 当前参数 + 重做栈（从最近到最远，即从旧到新排）。每个条目包含 `label`（可读标签）、`params`（该状态的参数快照）、`is_current`（是否为当前状态）。序列最早的状态标签：参数等于 `EditParams::default()` 时为「原始」，否则为「更早状态」；其余状态 `label = describe_change(前一个状态, 该状态)`。新会话（无编辑）只有一条「原始」条目且为当前。
- **标签规则**（`describe_change(before, after)`，按以下固定顺序收集发生变化的项，用「、」连接；无任何变化返回空串）：
  - `exposure_ev` 变化：`曝光 {ev:+.2} EV`（如 `曝光 +1.00 EV`、`曝光 -0.25 EV`）
  - `rotation_degrees` 变化：`旋转 {deg:.1}°`（如 `旋转 90.0°`）
  - `crop` 变化：有值 → `裁剪 {width}×{height}`（旋转后像素尺寸），变为 `None` → `取消裁剪`
  - `temperature_k` 变化：`色温 {k:.0}K`；`tint` 变化：`色调 {tint:+.2}`
  - `filter` 变化：`滤镜 {display_name}`（如 `滤镜 黑白`、`滤镜 原图`）
  - `levels` 变化：`色阶`；`curve` 变化：`曲线`；`detail` 变化：`细节`
- **跳转**：`EditSession::jump_to(index)` 把当前参数切换为条目索引 `index` 对应的状态：索引等于当前、或越界时返回 `false` 且不修改任何状态；否则连续撤销/重做到达目标并返回 `true`，不产生新的历史记录。`history_index()` 返回当前状态在条目序列中的下标（= 撤销栈长度）。
- **历史面板**：应用渲染时若 `history_open` 为真，在窗口上叠加居中弹窗（半透明遮罩样式与设置弹窗一致），宽度 380px、最大高度 460px；标题「编辑历史」，右上关闭按钮（id `history-close`）；列表可滚动，第 `i` 条按钮 id `history-entry-{i}`，显示标签文本，当前条目以 `accent` 文字与边框高亮；空会话显示提示「暂无编辑记录」；底部提示「点击条目可跳转到该状态」。按 Esc 关闭（优先于裁剪模式：历史面板打开时 Esc 先关面板）。
- **工具栏按钮**：普通模式工具条（文档已打开时）在撤销/重做之后新增「历史」按钮（id `history-button`），点击切换历史面板；裁剪模式工具条不显示该按钮。
- **跳转后的界面同步**：跳转成功时与撤销/重做相同——用会话重新渲染结果替换共享文档、递增 `document_revision`、尺寸变化时重置视图并退出裁剪模式、状态栏显示「已跳转到「{label}」」；跳转到当前条目无操作；对话生成中忽略（与撤销/重做一致）。




### 2.20 按图片单会话与图片上下文（v0.1.2）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-PERIMG-01 | 图片即会话 | 对话历史按图片路径保存与恢复：打开图片自动载入该图片的对话历史；未打开图片时使用空路径会话 | P0 |
| F-PERIMG-02 | 移除手动多会话管理 | 对话面板不再提供会话切换、新建、删除、重命名入口，只保留「AI 助手」标题与模型选择 | P0 |
| F-PERIMG-03 | 会话持久化与旧数据迁移 | sessions.json 按图片路径索引会话；旧版（`id`/`active_id`）文件把原当前会话迁移为空路径会话 | P0 |
| F-VISION-01 | 模型视觉能力标记 | 模型档案新增 `supports_vision`（缺失时 `true`）；AI 设置页可开关（`ai-vision-toggle`） | P0 |
| F-VISION-02 | 图片上下文 | 发送消息时若当前图片存在且选中档案支持视觉，附带当前渲染结果的缩略图（JPEG，最长边 ≤ 768） | P0 |
| F-VISION-03 | 图片消息与脱水 | 用户图片消息以 OpenAI content 数组（text + image_url data URL）发送；每轮结束后历史中的图片消息脱水为纯文本用户消息 | P0 |
| F-VISION-04 | get_image_preview 工具 | 新增工具返回当前渲染结果缩略图的 base64 与尺寸；MCP 响应另附 image 内容块；对话中模型收到图片消息 | P0 |

**按图片单会话与图片上下文（v0.1.2）**

- **会话模型**（重写 `src/chat_sessions.rs`）：`ChatSession { image_path: String, title: String, messages: Vec<SessionMessage> }`；`ChatSessions { sessions: Vec<ChatSession> }`，`Default` 为空列表；移除 `id`、`active_id` 与 `active`/`active_id`/`set_active`/`new_session`/`rename`。
- **方法**：`session_for(&self, image_path: &str) -> Option<&ChatSession>`；`session_for_mut(&mut self, image_path: &str) -> Option<&mut ChatSession>`；`ensure_session(&mut self, image_path: &str) -> &mut ChatSession`（不存在时追加 `ChatSession { image_path, title: "新会话", messages: vec![] }`）；`upsert(&mut self, session: ChatSession)`（同 `image_path` 替换，否则追加）；`remove(&mut self, image_path: &str) -> bool`；`normalize(&mut self)`（按 `image_path` 去重保留第一条、空标题改为「新会话」）；`auto_title(text: &str) -> String` 保留（trim 后前 20 字符，超出加「…」，空文本「新会话」）。
- **旧格式迁移**：`load_chat_sessions_from` 解析 JSON 时，若顶层含 `active_id` 或 `sessions` 项含 `id` 且不含 `image_path`，视为旧格式：取 `active_id` 指向的会话（找不到取第一条）转换为 `image_path` 为空串的会话，丢弃其余旧会话；新格式直接解析；缺失、非法或空文件返回空 `ChatSessions`。持久化路径与函数名不变（`sessions_path_for`、`load_chat_sessions_from`、`load_chat_sessions`、`save_chat_sessions_to`、`save_chat_sessions`，`sessions.json` 与 `settings.json` 同目录）。
- **类型转换**：`session_messages_from_chat`、`chat_messages_from_session`、`llm_history_from_session` 保持原语义。
- **App 集成**：新增 `chat_session_key: String`（默认空串，当前图片路径字符串键）。启动时载入空路径会话的消息与控制器历史。`finish_open` 成功后：先把当前面板消息写回旧键会话并保存 → `chat_session_key` 设为打开图片的路径字符串（无路径为空串）→ 从该键会话装载消息到面板并 `set_history` 到控制器 → 保存。`send_chat`：推送用户消息后，若当前键会话不存在或其消息列表原为空，则以 `auto_title` 设标题并创建/更新该键会话；把面板消息写回当前键会话并保存。`finish_chat`（成功/失败/取消）同样写回并保存。写回只在面板消息非空时创建会话记录；保存失败忽略不阻塞对话。删除 `session_menu_open`、`renaming_session`、`session_name_input` 字段与 `toggle_session_menu`/`select_session`/`new_chat_session`/`delete_chat_session`/`begin_rename_session`/`confirm_rename_session` 方法；`ui::chat::render` 不再接收会话相关参数。
- **模型档案**：`ModelProfile` 新增 `#[serde(default = "default_supports_vision")] pub supports_vision: bool`（缺失字段时 `true`），`from_llm_config` 设为 `true`。App 新增 `ai_vision_enabled: bool`：启动与 `reload_ai_inputs`/切换档案时取当前档案值；`save_ai_settings` 写回 `profile.supports_vision = ai_vision_enabled`；`new_model_profile` 继承当前开关；新增 `toggle_vision` 切换并刷新。AI 设置页新增开关行 `ai-vision-toggle`（文字「支持图片输入（视觉）」，显示开/关状态，点击切换）。
- **视觉模块**（新 `src/llm/vision.rs`）：常量 `PREVIEW_MAX_EDGE: u32 = 768`、`PREVIEW_JPEG_QUALITY: u8 = 80`、`PREVIEW_MEDIA_TYPE: &str = "image/jpeg"`；`preview_jpeg(&ImageDocument) -> Result<(Vec<u8>, u32, u32), String>`：最长边缩到 768（不超过保持原尺寸），等比缩放另一维（四舍五入、至少 1），转 RGB8 后按质量 80 编码 JPEG，返回 `(字节, 宽, 高)`；失败错误前缀「生成预览图失败：」；`preview_base64(&ImageDocument) -> Result<(String, u32, u32), String>`（标准 base64 无换行）；`preview_data_url(&ImageDocument) -> Result<String, String>`（`data:image/jpeg;base64,{b64}`）。`Cargo.toml` 增加 `base64 = "0.22"`。
- **消息**：`ChatMessage::UserWithImage { content: String, image_url: String }` 与 `ChatMessage::user_with_image(content, image_url)`；序列化为 `{"role":"user","content":[{"type":"text","text":content},{"type":"image_url","image_url":{"url": image_url}}]}`。`estimate_message_chars` 对该变体按 `content` 字符数 + 64 + 8 计（不计 data URL 长度）；`trim_history` 把 `UserWithImage` 视同用户消息边界。
- **控制器**：`send_stream_with_image(&mut self, user_text: &str, image_url: Option<&str>, on_delta, should_cancel) -> Result<String, String>`：`Some` 时压入 `user_with_image`，`None` 时压入 `user`；`send_stream` 委托为 `None`。本轮所有返回路径（成功、达到上限、模型错误、取消）在返回前把历史中所有 `UserWithImage` 脱水为 `ChatMessage::user(content)`。处理工具调用时：若工具为 `get_image_preview` 且结果 `ok == true` 含 `image_base64`/`media_type`/`width`/`height`，则入历史的工具结果 JSON 移除 `image_base64` 字段（保留其余字段），并在其后再压入一条 `UserWithImage`（`content` 为「当前图片预览（{width}x{height}）」，`image_url` 为 `data:{media_type};base64,{image_base64}`）；其它工具行为不变。系统提示补充 `get_image_preview` 说明（查看当前渲染结果的缩略预览图）。
- **MCP**：`TOOL_NAMES` 增至 12 个，新增 `get_image_preview`（`TOOL_GET_IMAGE_PREVIEW = "get_image_preview"`，参数 schema 为空对象）。执行器：未打开图片 → `{"ok":false,"error":"尚未打开图片"}`；成功 → `{"ok":true,"media_type":"image/jpeg","width":W,"height":H,"image_base64":"..."}`（W/H 为缩略图尺寸）；失败 → `{"ok":false,"error":"生成预览图失败：..."}`。`RustPsServer` 对该工具成功结果：文本内容为移除 `image_base64` 后的 JSON，并追加 `ContentBlock::Image`（`ImageContent::new(base64, "image/jpeg")`）；失败仍为错误文本。
- **App 发送**：`send_chat` 读当前档案 `supports_vision`；为真且共享图片存在时，在后台线程克隆当前共享文档并用 `preview_data_url` 生成 data URL（失败则不带图片），调用 `send_stream_with_image(&text, image_url.as_deref(), …)`；为假或无图时不带图片。
- **离线验证**：新增测试不访问外网；假 `ChatModel` 捕获请求中的 `messages` 验证图片消息 JSON、脱水与工具图片注入；预览图用内存生成的小图验证尺寸、JPEG 解码与 base64；MCP 工具校验 `get_image_preview` 返回字段与 MCP stdio 的 image 内容块。

### 2.21 摘要式上下文压缩（v0.1.3）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-COMPACT-01 | 超阈值触发摘要 | 每次模型请求前若历史估算超过预算（24000 字符），先用当前模型客户端把较早的消息压缩成结构化中文摘要，再发正式请求 | P0 |
| F-COMPACT-02 | 摘要替换旧轮次 | 摘要以系统消息（带固定前缀）插在系统提示之后，替换被压缩的旧消息；保留最近消息（目标约 14000 字符）与完整工具调用对 | P0 |
| F-COMPACT-03 | 摘要失败与取消回退 | 摘要请求失败或返回空文本时退回直接裁剪（trim_history），不中断本轮；取消时按既有取消语义回滚本轮 | P0 |
| F-COMPACT-04 | 系统提示保护 | 历史开头连续的系统消息（系统提示与摘要）在裁剪时被保留，不被当作普通消息删除 | P1 |

**摘要式上下文压缩（v0.1.3）**

- **提示词与序列化**（`src/llm/context.rs`）：
  - `pub const COMPACT_TARGET_CHARS: usize = 14_000;`、`pub const SUMMARY_MAX_CHARS: usize = 4_000;`、`pub const SUMMARY_PREFIX: &str = "[较早对话的自动摘要]";`、`pub const COMPACT_SYSTEM_PROMPT: &str = "你负责把较早的对话历史压缩成简洁的中文摘要。请保留：用户的要求与偏好、已执行的修图操作及其参数、尚未完成的请求。不要编造，不要调用工具，只输出摘要正文。";`
  - `pub fn leading_system_count(history: &[ChatMessage]) -> usize`：从开头数连续 `System` 消息的条数。
  - `pub fn serialize_messages_for_summary(messages: &[ChatMessage]) -> String`：按行拼接，规则：`System{content}` → `系统：{content}`；`User{content}` → `用户：{content}`；`UserWithImage{content,..}` → `用户（含图片）：{content}`；`Assistant` 的 `content` 非空时先一行 `助手：{content}`，每条 tool_call 一行 `助手调用工具：{name}({arguments})`；`Assistant` 无内容且无调用时一行 `助手：`；`Tool{content,..}` → `工具结果：{content}`。行之间用 `\n` 连接。
  - `pub fn compaction_request(dropped: &[ChatMessage]) -> Vec<ChatMessage>`：返回 `vec![ChatMessage::system(COMPACT_SYSTEM_PROMPT), ChatMessage::user(format!("请把以下对话历史压缩成摘要：\n\n{}", serialize_messages_for_summary(dropped)))]`。
  - `pub fn clamp_summary(summary: &str) -> String`：trim 后不超过 `SUMMARY_MAX_CHARS` 字符则原样返回；超出则取前 `SUMMARY_MAX_CHARS - 1` 字符再加 `…`。
  - `pub fn summary_message(summary: &str) -> ChatMessage`：`ChatMessage::system(format!("{SUMMARY_PREFIX}\n{}", clamp_summary(summary)))`。
  - `pub fn compaction_cut_index(history: &[ChatMessage], target_chars: usize) -> Option<usize>`：`head = leading_system_count(history)`；若 `history.len() <= head + 1` 返回 `None`；从尾部向前累加估算字符直到超过 `target_chars`（或到 `head`），得到切点 `start`；若 `start <= head` 返回 `None`；否则从 `start` 向后找第一条 `User` 或 `UserWithImage`，找到则返回其下标（`> head`），找不到返回 `None`。由此保证被保留的后缀以用户消息开头（不会留下孤立工具结果）。
  - `trim_history` 的 `sys_len` 改为 `leading_system_count(history)`（开头连续系统消息全部保留）。
- **控制器**（`src/llm/controller.rs`）：
  - 新增 `pub fn compact_context(&mut self) -> Result<bool, String>`：若 `estimate_history_chars(&self.history) <= MAX_HISTORY_CHARS` 返回 `Ok(false)`；否则 `cut = compaction_cut_index(&self.history, COMPACT_TARGET_CHARS)`，`None` 返回 `Ok(false)`；`head = leading_system_count(&self.history)`；取 `dropped = history[head..cut]`，构造 `compaction_request(&dropped)`，调用 `self.model.complete(&self.config, &request, &[])`（无工具）；成功且 `content` trim 非空时用 `summary_message(&summary)` 替换 `history[head..cut]`（`splice`），再调用 `self.trim_context()`，返回 `Ok(true)`；模型返回 `Err` 原样向上返回 `Err`；摘要为空返回 `Ok(false)`（历史不变）。
  - `send_stream_with_image` 循环中在每次请求前：若 `estimate_history_chars(&self.history) > MAX_HISTORY_CHARS` 则检查 `should_cancel()`（为真则回滚本轮、脱水并返回 `Err(CANCELED_MESSAGE)`），调用 `self.compact_context()`：`Err(error) if error == CANCELED_MESSAGE` → 回滚、脱水、返回该错误；其它 `Err` 或 `Ok(_)` → 继续；随后仍调用 `self.trim_context()` 兜底。压缩后再次检查 `should_cancel()`（为真则回滚、脱水、返回 `CANCELED_MESSAGE`）。
- **离线验证**：假 `ChatModel` 按系统提示是否为 `COMPACT_SYSTEM_PROMPT` 区分摘要请求与正式请求，捕获消息断言；不访问外网。

### 2.22 智能抠图（背景移除）（v0.1.4）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-CUTOUT-01 | 背景移除 | 启用后按边框参考色做连通区域判定，把背景像素 alpha 置 0，输出透明背景 | P0 |
| F-CUTOUT-02 | 容差与羽化 | 容差 0..100（颜色相似阈值）、羽化 0..10（边缘 alpha 平滑半径，像素） | P0 |
| F-CUTOUT-03 | 手动交互 | 调整栏新增「抠图」页签：启用/关闭按钮、容差滑块、羽化滑块、「重置」按钮，拖动实时预览 | P0 |
| F-CUTOUT-04 | 状态与撤销 | 抠图属于编辑参数：可撤销/重做、随渲染结果保存，AI 可经 MCP 工具修改 | P0 |
| F-CUTOUT-05 | MCP 工具 | 新增 `adjust_cutout` 工具（`enabled`、`tolerance`、`feather`），返回 `before`/`after` | P0 |

**智能抠图（背景移除）（v0.1.4）**

- **参数与校验**：`Cutout { enabled: bool, tolerance: f32, feather: f32 }`，默认 `enabled = false`、`tolerance = 30.0`、`feather = 0.0`；`tolerance ∈ [0, 100]`、`feather ∈ [0, 10]`，必须为有限数。非有限数返回「抠图参数必须是有限数值」；`tolerance` 越界返回「抠图容差 {v} 超出允许范围 [0, 100]」；`feather` 越界返回「抠图羽化 {v} 超出允许范围 [0, 10]」。`enabled = false` 时为恒等操作（`is_identity()` 为真，结果逐字节不变）。
- **算法（背景判定）**：
  1. 参考色：取图像 1 像素边框（首行、末行、首列、末列，角像素只计一次）全部像素 RGB 的算术平均值（f32）。
  2. 颜色距离：像素与参考色各通道绝对差的最大值（`max(|dr|, |dg|, |db|)`，范围 0..255）；阈值 `threshold = tolerance / 100.0 * 255.0`。
  3. 背景掩码：以所有到参考色距离 ≤ 阈值 的边框像素为种子，做 4 邻域（上下左右）连通扩散；仅与边框连通且距离 ≤ 阈值的像素算背景（被前景包围的同色孔洞不算背景）。
  4. alpha：背景掩码内 alpha 置 0，其余保持原 alpha；RGB 三个通道在所有像素上保持不变（含被置透明的像素）。
  5. 羽化：`feather > 0` 时把二值前景 alpha（背景 0 / 前景 255）做可分离盒式模糊（先水平后垂直，半径 `r = feather.round() as usize`，窗口为 `[x-r, x+r]` 并按图像边界裁剪，取窗口内像素均值），最终 alpha = `round(blurred * original_alpha / 255)` 钳制到 0..=255；`feather = 0` 时不模糊（alpha 精确为 0 或原值）。
  6. 尺寸不变；`enabled = false` 时返回逐字节相同的副本。
- **渲染顺序**：旋转 → 裁剪 → 曝光 → 白平衡 → 色阶 → 曲线 → 滤镜 → 降噪 → 锐化 → 抠图（RGB 逐字节不变，仅 alpha 可能变化）。
- **保存**：PNG / WebP 保留透明 alpha；JPEG 不支持 alpha（既有保存逻辑转 RGB8，背景像素保留原 RGB 颜色）。
- **参数与工具**：`params` JSON 增加 `"cutout": {"enabled": bool, "tolerance": f32, "feather": f32}`（`get_image_state`、`before`/`after` 均包含）；`adjust_cutout` 三个参数均为必填，缺字段/类型错按参数解析错误返回，校验失败返回「抠图调整失败：…」，未打开图片返回「尚未打开图片」；系统提示工具说明补充 `adjust_cutout`。
- **界面**：调整栏页签顺序 曝光 / 白平衡 / 滤镜 / 色阶 / 曲线 / 细节 / 抠图（id `adjust-tab-cutout`）；抠图页签两行布局（高 `CUTOUT_BAR_HEIGHT = 84.0`）：第一行「启用抠图/关闭抠图」切换按钮（id `cutout-toggle`，启用后文案变为「关闭抠图」）与「重置」按钮（id `cutout-reset`，恢复默认：未启用、容差 30、羽化 0）；第二行「容差」滑块（id `cutout-tolerance-slider`，0..100 整数显示）+「羽化」滑块（id `cutout-feather-slider`，0..10 整数显示）。滑块轨道宽 `CUTOUT_TRACK_WIDTH = 48.0`、数值宽 `CUTOUT_VALUE_WIDTH = 36.0`；拖动实时预览并在松开时合并为一条历史记录。容差/羽化滑块在未启用时仍可调整（参数保留，启用后生效）。
- **历史标签**：`describe_change` 中 `cutout` 变化时，`after.cutout.enabled == true` 输出「抠图」，否则输出「关闭抠图」。

### 2.23 AI 擦除/修复（v0.1.5）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-ERASE-01 | 区域擦除修复 | 选中矩形区域后按周围像素逐层扩散填充，去除小物体或瑕疵 | P0 |
| F-ERASE-02 | 手动交互 | 工具条「修复」按钮进入擦除模式，画布拖拽选区，确认后应用、取消退出 | P0 |
| F-ERASE-03 | 状态与撤销 | 擦除属于编辑参数，可撤销/重做、随渲染结果保存；旋转或裁剪变化时清除 | P0 |
| F-ERASE-04 | MCP 工具 | 新增 `erase_region` 工具（`x`、`y`、`width`、`height`），返回 `before`/`after` | P0 |

**AI 擦除/修复（v0.1.5）**

- **参数与校验**：`EraseRegion { x: u32, y: u32, width: u32, height: u32 }`（矩形，单位像素，坐标为当前渲染结果即旋转并裁剪后的图像坐标）；`EditParams.erase: Option<EraseRegion>`，默认 `None`。校验：宽或高为 0 返回「擦除区域宽高必须大于 0」；`x + width` 超过图宽或 `y + height` 超过图高（按当前渲染尺寸，使用 64 位运算防溢出）返回「擦除区域超出图像范围」。校验失败不改动参数、不记历史。
- **扩散修复算法**：
  1. 区域外像素视为已知，保持原值不变。
  2. 分层：区域像素按到区域外的最小 4 邻域（上下左右）步数分层，与区域外 4 邻接的区域像素为第 1 层，依此类推。
  3. 按层号从小到大处理：每个像素的 R、G、B、A 四个通道分别取「其 4 邻域中已知像素（区域外或更小层）」的算术平均值，四舍五入 `(sum + count / 2) / count`；同一层的像素互不影响（按处理前快照取值）。
  4. 区域覆盖整幅图像（没有任何区域外像素）时结果逐字节不变；区域越界、零宽高时返回原图副本（防御）。
  5. 输出尺寸不变；区域外像素逐字节不变。
- **渲染顺序**：旋转 → 裁剪 → 擦除修复 → 曝光 → 白平衡 → 色阶 → 曲线 → 滤镜 → 降噪 → 锐化 → 抠图。
- **会话与历史**：`EditSession::set_erase(Option<EraseRegion>)`：`None` 表示清除擦除区域；`Some` 按当前渲染尺寸校验后写入；值相同直接返回且不记历史；变化时记录一条历史（交互中按交互合并规则）。旋转角度变化时清空裁剪与擦除区域；裁剪变化时清空擦除区域。`describe_change` 中 `erase` 变化时：`Some` 输出「擦除 {宽}×{高}」，`None` 输出「清除擦除」。
- **MCP 工具**：`erase_region` 参数 `x`、`y`、`width`、`height`（均为必填 `u32`）；成功返回 `{"ok": true, "before": …, "after": …}`；未打开图片返回「尚未打开图片」；参数缺失或类型错误沿用「参数解析失败：…」；校验失败返回 `{"ok": false, "error": "擦除失败：{错误}"}`。`params` JSON 增加 `"erase": {"x", "y", "width", "height"} | null`（`get_image_state` 与 `before`/`after` 均包含）；系统提示工具说明补充 `erase_region`。
- **界面**：工具条普通模式在「裁剪」按钮之后新增「修复」按钮（id `toolbar-erase`），点击进入擦除模式（同时退出裁剪模式并清空裁剪选区与擦除选区）。擦除模式工具条显示撤销、重做、「确认擦除」按钮（id `toolbar-erase-confirm`）、「取消」按钮（id `toolbar-erase-cancel`）与提示「在画布上拖拽选择要擦除的区域」。画布上按住左键拖拽出自由矩形选区（与裁剪自由比例同一选区算法与遮罩样式），拖拽期间不平移画布。确认时无选区在状态栏提示「请先在画布上拖拽选择擦除区域」；有选区则写入擦除区域并重渲染，退出擦除模式、清空选区，状态栏提示「擦除修复已应用」，失败提示「擦除失败：{错误}」；擦除不改变图像尺寸，不重置缩放与平移。取消则退出擦除模式并清空选区，不改变参数。Esc 优先级：设置弹窗 → 历史面板 → 裁剪模式 → 擦除模式。打开新图片时退出擦除模式。

### 2.24 色调映射（阴影/高光）（v0.2.0）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-TONE-01 | 阴影/高光映射 | 按亮度权重提亮/压暗阴影与高光，保持色相与 alpha | P0 |
| F-TONE-02 | 调整栏页签 | 调整栏新增「影调」页签（曝光/白平衡/滤镜/色阶/曲线/细节/抠图/影调），两行滑块与重置 | P0 |
| F-TONE-03 | 状态与撤销 | 影调属于编辑参数，可撤销/重做、随渲染结果保存、AI 可见可改 | P0 |
| F-TONE-04 | MCP 工具 | 新增 `adjust_tone_mapping` 工具（`shadows`、`highlights`），返回 `before`/`after` | P0 |

**色调映射（阴影/高光）（v0.2.0）**

- **参数与校验**：`ToneMapping { shadows: f32, highlights: f32 }`，两者范围均为 -1.0..=1.0，默认 0.0；`EditParams.tone: ToneMapping`，默认全 0。校验：任一非有限 → 「影调参数必须是有限数值」；`shadows` 越界 → 「阴影 {值} 超出允许范围 [-1, 1]」；`highlights` 越界 → 「高光 {值} 超出允许范围 [-1, 1]」。校验失败不改动参数、不记历史。
- **像素公式**（对每个像素的 R/G/B，先归一化 `r, g, b ∈ [0, 1]`，`Y = 0.299r + 0.587g + 0.114b`）：
  1. `Y1 = clamp(Y + shadows × 0.5 × (1 − Y)², 0, 1)`
  2. `Y2 = clamp(Y1 + highlights × 0.5 × Y1², 0, 1)`
  3. `Y > 0` 时按比例缩放通道：`scale = Y2 / Y`，各通道 `c' = clamp(c × scale, 0, 1)`；`Y == 0` 时三通道均设为 `Y2`。
  4. 输出 `round(c' × 255)` 并钳制到 0..=255；alpha 通道不变；尺寸不变。
  5. 两个参数均为 0（恒等）时输出与输入逐字节相同。
- **渲染顺序**：旋转 → 裁剪 → 擦除 → 曝光 → 白平衡 → 影调 → 色阶 → 曲线 → 滤镜 → 细节 → 抠图。
- **会话与历史**：`EditSession::set_tone_mapping(&mut self, tone: ToneMapping) -> Result<(), String>`（先校验；值相同直接返回且不记历史；变化时记录一条历史，交互中按交互合并规则）。`describe_change` 中 `tone` 变化时输出「影调」。
- **MCP 工具**：`adjust_tone_mapping` 参数 `shadows`、`highlights`（均为必填 `f32`）；成功返回 `{"ok": true, "before": …, "after": …}`；未打开图片返回「尚未打开图片」；参数缺失或类型错误沿用「参数解析失败：…」；校验失败返回 `{"ok": false, "error": "影调调整失败：{错误}"}`。`params` JSON 增加 `"tone": {"shadows": …, "highlights": …}`（`get_image_state` 与 `before`/`after` 均包含）；系统提示工具说明补充 `adjust_tone_mapping`。
- **界面**：调整栏新增第 8 个页签「影调」（id `adjust-tab-tone`，排在「抠图」之后），页签下两行控件、栏高 84px（`TONE_BAR_HEIGHT`）：第一行「阴影」标签 + 滑块（id `tone-shadows-slider`）+ 数值（id `tone-shadows-value`，`0.00` / `+0.50` / `-0.25` 两位小数带符号）；第二行「高光」标签 + 滑块（id `tone-highlights-slider`）+ 数值（id `tone-highlights-value`，同格式）+「重置」按钮（id `tone-reset`，恢复 0/0）。滑块范围 -1..1、步进 0.05；拖动实时预览并合并为一条历史（与其他滑块一致）。最小窗口下宽度预算：页签 8 个合计 410px，内容按第二行 160px 计，总宽 614px ≤ 644px。

### 2.25 输入框剪贴板与选区（v0.2.0）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-CLIP-01 | 文本选区 | 单行输入框支持全选（Ctrl/Cmd+A）、Shift+左右/Home/End 扩展选区、鼠标点击定位与拖拽选择，选中文本高亮 | P0 |
| F-CLIP-02 | 复制/剪切/粘贴 | Ctrl/Cmd+C 复制、Ctrl/Cmd+X 剪切、Ctrl/Cmd+V 粘贴；设置页全部输入框与对话输入框共用该组件，一处支持全局生效 | P0 |
| F-CLIP-03 | 编辑与撤销一致 | 有选区时输入/粘贴替换选区、退格/删除删除选区；替换/剪切/粘贴进入文本撤销栈，Ctrl+Z 可撤销；遮罩输入框复制/剪切得到真实文本、显示仍为圆点 | P0 |

**输入框剪贴板与选区（v0.2.0）**

- **根因与实现方式**：GPUI 不会自动为自定义输入框提供剪贴板行为，当前 `TextInput` 未处理全选/复制/剪切/粘贴，因此设置页输入框无法复制粘贴。本版在 `TextInput` 中自行处理快捷键，使用 GPUI 内置剪贴板 API（`cx.read_from_clipboard()` / `cx.write_to_clipboard(ClipboardItem::new_string(...))`），不新增第三方依赖。
- **选区模型**：`TextInputState` 增加锚点 `anchor`（字节下标，始终在字符边界）；选区为 `anchor` 与 `cursor` 之间的升序区间，无选区时 `anchor == cursor`。无 Shift 的光标定位/移动（`set_cursor`、鼠标点击、`Home/End`、`move_left/move_right`）把 `anchor` 收拢到 `cursor`；Shift 组合（`extend_selection_to`、`extend_left`、`extend_right`）保持 `anchor` 不动。
- **快捷键**（禁用态忽略；遮罩输入框同样支持）：
  - `Ctrl/Cmd+A` 全选；
  - `Ctrl/Cmd+C` 复制选中的真实文本（无选区时不写剪贴板）；
  - `Ctrl/Cmd+X` 复制到剪贴板并删除选区（记一条文本撤销）；
  - `Ctrl/Cmd+V` 读取剪贴板文本，经单行清洗后替换选区（记一条文本撤销）；剪贴板无文本时不动。
  - `Shift+Left/Right/Home/End` 扩展选区。
- **单行清洗**：`\r\n`、`\r`、`\n` 各替换为一个空格，其余控制字符（`char::is_control`，含制表符）移除；清洗结果为空则不做修改。
- **选区编辑**：`insert` 有选区时替换选区；`backspace`/`delete` 有选区时删除选区（只记一条撤销快照）；`text_range()` 返回当前选区（无选区时为 `cursor..cursor`）；`replace_range` 等 IME 路径行为不变且 `anchor` 同步到新光标。
- **渲染**：选中文本以强调色半透明背景高亮（遮罩输入框按圆点显示位置换算范围）；光标照常绘制。
- **不改变**：无选区时既有文本测试行为（插入、退格、移动、替换、删除多字节字符）。

### 2.26 应用图标（v0.2.0）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-ICON-01 | 应用图标设计 | 提供矢量源 `assets/icon.svg`、256×256 PNG `assets/icon.png` 与多尺寸 `assets/icon.ico`（16/24/32/48/64/128/256） | P0 |
| F-ICON-02 | 界面显示 | 标题栏左侧显示应用图标；主窗口设置图标（任务栏/窗口切换可见） | P0 |
| F-ICON-03 | Windows 可执行文件图标 | Windows 构建把 `assets/icon.ico` 作为可执行文件图标资源嵌入（交叉编译产物带 `.rsrc` 节） | P1 |

**应用图标（v0.2.0）**

- **设计**：圆角方形底（深蓝→青蓝渐变），中心为白色相片轮廓（山形与太阳）与右上角四角星（代表 AI）；矢量源 `assets/icon.svg`；PNG/ICO 由 `tools/gen_icon.py`（仅 Python 标准库）生成并提交入库；图标在 16px 下仍可辨识主体。
- **加载与显示**：新增 `src/ui/app_icon.rs` 内嵌 PNG（`include_bytes!("../../assets/icon.png")`），提供 `app_icon_rgba()`、`window_icon()` 与标题栏渲染；标题栏在标题文字左侧显示 18×18 图标（不拦截点击、不改变既有按钮 id 与顺序）；主窗口 `WindowOptions.icon` 设为解码后的 RGBA 图像。
- **Windows 资源**：新增 `build.rs`，仅当目标为 Windows 且能找到 windres（优先 `WINDRES` 环境变量，其次 `x86_64-w64-mingw32-windres`，再次 `windres`）时，把 `assets/app.rc`（引用 `icon.ico`，且图标组必须声明为数字 ID 1，见 §2.30）编译为目标文件并以 `cargo:rustc-link-arg-bins` 链接；找不到工具链时输出 `cargo:warning` 跳过、不阻断构建；非 Windows 目标不做任何事。

### 2.27 区域蒙版与分层（v0.2.1）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-REGION-01 | 区域蒙版图层 | 最多 4 个区域图层，每层支持矩形/椭圆形状、羽化、反选与单独启停 | P0 |
| F-REGION-02 | 局部调整 | 每层可设置局部曝光、色温、色调，只作用在蒙版范围内，其余像素逐字节不变 | P0 |
| F-REGION-03 | 手动交互 | 调整栏新增「区域」页签（图层选择、形状、启停、反选、清除、曝光与羽化滑块）；工具条「区域」按钮进入选区模式，画布拖拽选区并确认后写入当前图层 | P0 |
| F-REGION-04 | 状态与撤销 | 区域层属于编辑参数：可撤销/重做、随渲染结果保存、AI 可见可改；旋转或裁剪变化时清空 | P0 |
| F-REGION-05 | MCP 工具 | 新增 `adjust_region` 工具（`index`、`enabled`、`shape`、`x`、`y`、`width`、`height`、`feather`、`exposure_ev`、`temperature_k`、`tint`、`invert`），返回 `before`/`after` | P0 |

**区域蒙版与分层（v0.2.1）**

- **参数与校验**：`MAX_REGION_LAYERS = 4`，`MAX_REGION_FEATHER = 50.0`。`RegionShape { Rect, Ellipse }`（id `rect`/`ellipse`，显示名「矩形」/「椭圆」）。`RegionLayer { enabled: bool, shape: RegionShape, x: u32, y: u32, width: u32, height: u32, feather: f32, exposure_ev: f32, temperature_k: f32, tint: f32, invert: bool }`，默认 `enabled = false`、`shape = Rect`、`x = y = width = height = 0`、`feather = 0.0`、`exposure_ev = 0.0`、`temperature_k = 6500.0`、`tint = 0.0`、`invert = false`；`EditParams.regions: [RegionLayer; 4]` 默认全为默认层。校验：任一数值非有限 → 「区域参数必须是有限数值」；`enabled = true` 时 `width == 0 || height == 0` → 「区域宽高必须大于 0」；`enabled = true` 时 `x + width` 超过图宽或 `y + height` 超过图高（64 位运算防溢出）→ 「区域超出图像范围」；`feather` 不在 [0, 50] → 「区域羽化 {值} 超出允许范围 [0, 50]」；`exposure_ev` 不在 [-5, 5] → 「区域曝光 {值} 超出允许范围 [-5, 5]」；`temperature_k` 不在 [2000, 50000] → 「区域色温 {值} 超出允许范围 [2000, 50000]」；`tint` 不在 [-1, 1] → 「区域色调 {值} 超出允许范围 [-1, 1]」；`index >= 4` → 「区域层索引超出范围」。校验失败不改动参数、不记历史。
- **蒙版（alpha）算法**：对当前渲染尺寸的每个像素取像素中心 `(px + 0.5, py + 0.5)`，设 `H = height`、`W = width`：
  - 矩形：`d = min(px - x, (x + W) - px, py - y, (y + H) - py)`。
  - 椭圆：`rx = W / 2`、`ry = H / 2`、`cx = x + rx`、`cy = y + ry`、`r = sqrt(((px - cx) / rx)^2 + ((py - cy) / ry)^2)`、`d = (1 - r) * min(rx, ry)`。
  - 覆盖率 `alpha`：`feather <= 0` 时 `d >= 0` 取 1.0 否则 0.0；`feather > 0` 时 `alpha = clamp(d / feather + 0.5, 0.0, 1.0)`。
  - `invert = true` 时 `alpha = 1.0 - alpha`。
- **像素算法**：按索引 0 → 3 依次处理启用的区域层（`is_identity()` 为 `!enabled` 或三个调整量均为中性：`exposure_ev == 0 && temperature_k == 6500 && tint == 0`；不满足时跳过该层）。每层先取当前图像副本，对副本按既有曝光公式（`exposure_ev != 0` 时）与既有白平衡公式（`temperature_k != 6500 || tint != 0` 时）整体调整；再对每个像素按蒙版 alpha 混合：`out = round(src + (adj - src) * alpha)` 并钳制到 0..=255（R/G/B 分别混合；`alpha == 0` 时逐字节保持原值，`alpha == 1` 时取调整值）；alpha 通道保持原值。引擎对蒙版坐标做防御：`width == 0 || height == 0` 或区域越界的图层直接跳过，输出尺寸不变。
- **渲染顺序**：旋转 → 裁剪 → 擦除 → 曝光 → 白平衡 → 影调 → 色阶 → 曲线 → 滤镜 → 区域 → 细节 → 抠图。
- **会话与历史**：`EditParams.regions`；`EditSession::set_region_layer(index: usize, layer: RegionLayer) -> Result<(), String>`（先查索引，再按当前渲染尺寸校验；值相同直接返回且不记历史；变化时记录一条历史，交互中按交互合并规则）；`EditSession::clear_regions(&mut self)`（四层恢复默认；全默认时直接返回且不记历史；变化时记录一条历史）；旋转角度变化或裁剪变化时清空全部区域层（与擦除一致）。`describe_change` 中 `regions` 变化时：变化后全部为默认层 → 「清除区域」，否则 → 「区域调整」；标签位置在滤镜之后。
- **MCP 工具**：`adjust_region`，参数 `AdjustRegionParams { index: u32（默认 0）, enabled: bool（默认 true）, shape: Option<String>（默认 None 即 `rect`）, x: u32, y: u32, width: u32, height: u32（四个必填）, feather: f32（默认 0.0）, exposure_ev: f32（默认 0.0）, temperature_k: f32（默认 6500.0）, tint: f32（默认 0.0）, invert: bool（默认 false）}`。shape 非 `rect`/`ellipse` 返回「区域调整失败：未知区域形状 {值}」；其余校验失败返回「区域调整失败：{error}」；未打开图片沿用「尚未打开图片，请先调用 open_image」；成功返回 `before`/`after` 参数快照。`params` JSON 增加 `"regions"` 数组（4 个对象，含上述所有字段，`shape` 为字符串 `rect`/`ellipse`）。
- **界面**：调整栏新增第 9 个页签「区域」（id `adjust-tab-region`，位于「影调」之后）；为满足最小窗口 1024px 的预览列 644px 预算，调整栏页签按钮内边距收紧为 `px_1()`（2 字页签约 38px、3 字「白平衡」约 52px；9 个页签合计 388px）。「区域」页签三行布局，调整栏高度 `REGION_BAR_HEIGHT = 112.0`（其它页签不变），每行 24px、行间距 4px：
  - 第 1 行：图层按钮「1」「2」「3」「4」（id `region-layer-0`..`region-layer-3`，当前编辑层强调色高亮）、形状按钮 `region-shape-rect`（「矩」）/`region-shape-ellipse`（「椭」，当前形状高亮），总宽 212px。
  - 第 2 行：启停按钮 `region-toggle`（「启用」/「停用」）、反选 `region-invert`（「反选」/当前高亮）、清除 `region-clear`（「清除」）。
  - 第 3 行：曝光滑块 `region-exposure-slider` 与数值 `region-exposure-value`（范围 -5..5，步进 0.05，格式 `0.00` / `+0.50` / `-0.25`）、羽化滑块 `region-feather-slider` 与数值 `region-feather-value`（范围 0..50，步进 1，格式 `0`）；轨道宽 `REGION_TRACK_WIDTH = 30.0`、数值宽 `REGION_VALUE_WIDTH = 36.0`；滑块拖动实时预览并合并为一条历史（`begin_interaction`/`end_interaction`）。
  - 工具条 Normal 模式新增「区域」按钮（id `toolbar-region`，位于「修复」之后）；区域模式（`ToolbarMode::Region`）显示「确认区域」（`toolbar-region-confirm`）、「取消」（`toolbar-region-cancel`）与提示文本「在画布上拖拽选择区域」；画布拖拽复用裁剪选区逻辑（自由比例），确认时把选区写入当前选中图层（`enabled = true`、`shape` 保持当前层、其余调整值保持），失败状态消息「区域设置失败：{error}」，成功状态消息「区域已应用」且不重置视图；切换图层仅改界面状态不记历史。Esc 顺序：关闭设置 → 关闭历史 → 取消裁剪 → 取消擦除 → 取消区域。打开新图片时退出区域模式并复位当前图层索引为 0。

### 2.28 人脸定位与美颜基础设施（v0.2.2）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-FACE-01 | 本机离线推理 | 内嵌 ONNX 模型（YuNet 人脸检测、MediaPipe 自拍分割），使用纯 Rust 的 tract-onnx 在本机 CPU 推理，不访问外网 | P0 |
| F-FACE-02 | 人脸检测与关键点 | 检测当前渲染结果中的多人脸，返回人脸框、置信度与 5 个关键点（右眼、左眼、鼻尖、右嘴角、左嘴角） | P0 |
| F-FACE-03 | 人像与皮肤蒙版 | 提供人像分割概率蒙版（0..1，与图像同尺寸）与基于 YCbCr 颜色规则的皮肤蒙版（0/255） | P0 |
| F-FACE-04 | MCP 工具 | 新增 `detect_faces` 工具（无参数），返回人脸列表；不修改编辑参数 | P0 |

**人脸定位与美颜基础设施（v0.2.2）**

- **模型内嵌**：`assets/models/face_detection_yunet_2023mar.onnx`（人脸检测）与 `assets/models/selfie_segmentation.onnx`（人像分割）通过 `include_bytes!` 编译进二进制；来源、SHA-256 与许可证（均 Apache-2.0）见 `assets/models/README.md`。推理使用 `tract-onnx`，失败返回中文错误，不 panic、不联网。
- **人脸检测**：
  - 输入：当前渲染结果（RGBA）双线性缩放到 640×640，转 RGB 后按 BGR 组织为 NCHW f32，取值 0..255（不做均值/归一化）。
  - 解码（YuNet 输出 12 个张量：`cls_s/obj_s/bbox_s/kps_s`，stride `s ∈ {8, 16, 32}`，网格 `cols = 640 / s`、`rows = 640 / s`）：对网格行 `r`、列 `c` 的位置 `i = r * cols + c`，`cls = clamp(cls_s[i], 0, 1)`、`obj = clamp(obj_s[i], 0, 1)`，`score = sqrt(cls * obj)`；`score < 0.9` 丢弃；`cx = (c + bbox_s[4i]) * s`、`cy = (r + bbox_s[4i+1]) * s`、`w = exp(bbox_s[4i+2]) * s`、`h = exp(bbox_s[4i+3]) * s`，`x = cx - w / 2`、`y = cy - h / 2`；5 个关键点依次为右眼、左眼、鼻尖、右嘴角、左嘴角，坐标 `((kps_s[10i + 2n] + c) * s, (kps_s[10i + 2n + 1] + r) * s)`（`n = 0..4`）。
  - 合并三个 stride 的候选后做 NMS：按置信度从高到低保留，与已保留框的 IoU > 0.3 的丢弃。
  - 坐标换算：`sx = 原图宽 / 640`、`sy = 原图高 / 640`，`x`、`width`、关键点 `x` 乘 `sx`，`y`、`height`、关键点 `y` 乘 `sy`；再钳制到图像范围（人脸框的 `x` 与 `x + width` 钳制到 `[0, 宽]`、`y` 与 `y + height` 钳制到 `[0, 高]` 后重算宽度与高度；关键点钳制到 `[0, 宽]` 与 `[0, 高]`）；最终按置信度从高到低排序。
  - 空白或过小图像不报错，返回空列表。
  - 所有坐标相对当前渲染结果（旋转、裁剪、擦除、各项调整、抠图之后的图像）像素坐标。
- **人像分割**：输入为当前渲染结果缩放到 256×256 的 RGB NCHW f32（值 × 1/255），模型输出 256×256 人像概率 `alphas`；按双线性上采样回原尺寸：目标像素中心 `(dx + 0.5, dy + 0.5)`，源坐标 `sx = (dx + 0.5) * 256 / 宽 - 0.5`、`sy = (dy + 0.5) * 256 / 高 - 0.5`，钳制到 `[0, 255]` 后双线性插值，结果钳制到 0..1。
- **皮肤蒙版**（纯颜色规则，不依赖模型）：对每个像素取 R、G、B（0..255）：`Y = 0.299R + 0.587G + 0.114B`、`Cb = 128 - 0.168736R - 0.331264G + 0.5B`、`Cr = 128 + 0.5R - 0.418688G - 0.081312B`；满足 `Y ≥ 60` 且 `77 ≤ Cb ≤ 127` 且 `133 ≤ Cr ≤ 173` 输出 255，否则 0；返回 `Vec<u8>`（与图像同尺寸，索引 `y * 宽 + x`）。
- **MCP 工具**：新增 `detect_faces()`（无参数）；未打开图片返回「尚未打开图片，请先调用 open_image」；成功返回 `{"ok": true, "faces": [{"x": 整数, "y": 整数, "width": 整数, "height": 整数, "confidence": f32, "landmarks": [[x, y], [x, y], [x, y], [x, y], [x, y]]}, ...]}`，坐标四舍五入为整数、置信度四舍五入到 4 位小数，顺序为置信度从高到低；失败返回 `{"ok": false, "error": "..."}`；不修改编辑参数、不记录历史。
- **边界**：本版不改界面、不修改渲染流水线、不为 `EditParams` 增加字段（后续 v0.2.3+ 的肤质、变形、美体、妆容功能在此基础设施之上实现）。

### 2.29 肤质美颜（v0.2.3）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-SKIN-01 | 肤质美颜 | 磨皮、美白、肤色（冷暖）、祛斑祛痘四个参数，仅作用于皮肤像素 | P0 |
| F-SKIN-02 | 一键美颜 | 一键套用预设（磨皮 0.50、美白 0.30、肤色 +0.10、祛斑 0.40），可重置 | P0 |
| F-SKIN-03 | 调整栏页签 | 调整栏新增「美颜」页签（第 10 个），两列三行布局，滑块拖动实时预览 | P0 |
| F-SKIN-04 | 状态与撤销 | 美颜属于编辑参数：可撤销/重做、随渲染结果保存，AI 可见可改 | P0 |
| F-SKIN-05 | MCP 工具 | 新增 `adjust_beauty` 工具（`smooth`、`whiten`、`tone`、`blemish`），返回 `before`/`after` | P0 |

**肤质美颜（v0.2.3）**

- **参数与校验**：`SkinBeauty { smooth: f32, whiten: f32, tone: f32, blemish: f32 }`，`smooth`/`whiten`/`blemish` 范围 0.0..=1.0、`tone` 范围 -1.0..=1.0，默认全 0；`EditParams.beauty: SkinBeauty`。校验：任一非有限 → 「美颜参数必须是有限数值」；越界消息分别为「磨皮强度 {v} 超出允许范围 [0, 1]」「美白强度 {v} 超出允许范围 [0, 1]」「肤色 {v} 超出允许范围 [-1, 1]」「祛斑强度 {v} 超出允许范围 [0, 1]」。四个参数均为 0 时为恒等操作（逐字节不变）。
- **皮肤蒙版**：复用 `portrait::skin_mask`（YCbCr 规则，输出 0/255，长度 `宽×高`）；仅 `mask == 255` 的像素参与调整，其余像素与 alpha 全程不变。
- **算法（按 pass 顺序平滑→祛斑→美白→肤色，每个 pass 读取上一 pass 输出，只写回皮肤像素）**：
  1. 磨皮（`smooth > 0`）：对每个皮肤像素，取其半径 2（5×5，越界按图像边界裁剪）窗口内所有 `mask == 255` 邻居（含中心）的 R/G/B 均值 `m`（f32），`c' = round(c + (m - c) × smooth)` 钳制 0..=255。
  2. 祛斑（`blemish > 0`）：对每个皮肤像素，取其半径 3（7×7，越界裁剪）窗口内 `mask == 255` 且非中心邻居的 R/G/B 均值 `m`（无邻居则跳过）；亮度 `Y = 0.299r + 0.587g + 0.114b`（0..255 量纲），若 `Y(p) < Y(m) - 24.0` 则 `c' = round(c + (m - c) × blemish)` 钳制 0..=255，否则不变。
  3. 美白（`whiten > 0`）：每个皮肤像素各通道 `c' = round(c + (255 - c) × whiten × 0.5)` 钳制 0..=255。
  4. 肤色（`tone != 0`）：`r' = clamp(round(r + tone × 12), 0, 255)`、`g' = clamp(round(g + tone × 4), 0, 255)`、`b' = clamp(round(b - tone × 8), 0, 255)`。
  5. 尺寸不变；非皮肤像素与 alpha 逐字节不变；恒等时返回与输入逐字节相同的副本。
- **渲染顺序**：旋转 → 裁剪 → 擦除 → 曝光 → 白平衡 → 影调 → 色阶 → 曲线 → 滤镜 → 区域 → 细节 → 美颜 → 抠图。
- **会话与历史**：`EditSession::set_beauty(&mut self, beauty: SkinBeauty) -> Result<(), String>`：先校验；值相同直接返回 `Ok(())` 不记历史；变化时记录一条历史（交互中按交互合并规则）。`describe_change` 在 `beauty` 变化时追加标签「美颜」。
- **保存**：随渲染结果保存，无额外交互。
- **参数与工具**：`params` JSON 增加 `"beauty": {"smooth":…,"whiten":…,"tone":…,"blemish":…}`；新增 `adjust_beauty` 工具（四个字段必填，数值类型），校验失败返回「美颜调整失败：{error}」，成功返回 `before`/`after`；未打开图片沿用既有 NO_IMAGE 错误。系统提示补充 `adjust_beauty` 一句（磨皮/美白/祛斑 0–1、肤色 -1–1；一键美颜参考值 0.50/0.30/0.10/0.40）。
- **界面**：调整栏新增第 10 个页签「美颜」（id `adjust-tab-beauty`），三行两列布局、高 112px。第 1 行：磨皮滑块组（`beauty-smooth-slider` / `beauty-smooth-value`）与美白滑块组（`beauty-whiten-slider` / `beauty-whiten-value`）；第 2 行：肤色滑块组（`beauty-tone-slider` / `beauty-tone-value`）与祛斑滑块组（`beauty-blemish-slider` / `beauty-blemish-value`）；第 3 行：「一键美颜」按钮（id `beauty-preset`）与「重置」按钮（id `beauty-reset`）。滑块拖动实时预览并合并为一条历史；数值显示：磨皮/美白/祛斑两位小数（`0.00`），肤色带符号两位小数（`0.00`/`+0.50`/`-0.25`）。为容纳 10 个页签，页签按钮水平内边距由 4px 收紧到 2px；最小窗口宽度预算：页签 `9×34 + 48 + 9×4 = 390`，内容 `2×(28 + 4 + 28 + 4 + 36) + 8 = 208`，总宽 `32 + 390 + 12 + 208 = 642 ≤ 644`。
- **一键美颜**：点击后把四个参数设为预设值（0.50、0.30、+0.10、0.40）并记一条历史；状态提示「已套用一键美颜」；重置把四个参数归零并记一条历史。

### 2.30 流式健壮性与任务栏图标修复（v0.2.4）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-FIX-01 | SSE 帧容错 | 忽略不含增量的控制帧（`choices` 为空数组或为 `null`，如 usage/保活帧），不再中断整条流 | P0 |
| F-FIX-02 | 服务端错误透传 | 流式载荷含 `error` 时报「LLM 流式响应错误：{摘要}」，不再误报「SSE 响应缺少 choices[0]」 | P0 |
| F-FIX-03 | 图片上下文失败提示 | 本轮附带图片上下文且失败源于模型响应时，提示可在模型档案中关闭「支持视觉」后重试 | P1 |
| F-FIX-04 | 任务栏图标 | Windows 图标资源改用数字 ID 1，使 GPUI 能加载并写入窗口类，任务栏与标题栏显示应用图标 | P0 |

**修复细则（v0.2.4）**

- **SSE 帧分类**（`src/llm/client.rs` 的 `SseAccumulator::push_line`）：
  1. `data:` 载荷不是合法 JSON → 「SSE 行不是合法 JSON：{error}」（不变）。
  2. 载荷为对象且含 `error` 字段 → 立即返回错误「LLM 流式响应错误：{摘要}」；摘要依次取 `error.message`（字符串）、`error` 本身为字符串时的该字符串，否则为截断到 200 字符的原始载荷片段。
  3. `choices` 是空数组，或 `choices` 为 `null` → 视为用量/保活控制帧：忽略该帧、返回成功、不计入「已出现 choices」、不触发增量回调。
  4. 载荷不含 `choices` 键，或 `choices` 为非空数组但首项不是对象 → 报错「SSE 响应缺少 choices[0]」（保留既有文案便于诊断）。
  5. `[DONE]`、`choices[0].finish_reason`、`choices[0].delta.content`、`choices[0].delta.tool_calls` 合并逻辑不变；整条流未出现任何有效 choice 时 `finish()` 仍报「流式响应为空」。
- **图片失败提示**（`src/llm/vision.rs` 新增纯函数 `pub fn failure_hint(error: &str, sent_image: bool) -> Option<String>`）：`sent_image` 为假返回 `None`；错误文案以「LLM 请求失败」或「LLM 流式响应错误」开头，或包含「SSE」「流式响应」时返回 `Some("（本轮包含图片上下文；若该模型不支持图片输入，请在模型档案中关闭「支持视觉」后重试）")`；网络类错误（以「LLM 网络请求失败」「读取 LLM 响应失败」开头）返回 `None`。`src/app.rs` 在展示对话失败消息时把该提示追加到错误文本末尾（仅本轮实际发送了图片时）。
- **任务栏图标**：GPUI 的 Windows 平台创建窗口时用 `LoadImageW(模块, MAKEINTRESOURCE(1), IMAGE_ICON, …)` 读取可执行文件资源里的图标，并写入窗口类 `hIcon`（任务栏与标题栏图标来源），因此图标组资源**必须以数字 ID 1 命名**。修复方式：`assets/app.rc` 由 `IDI_APP_ICON ICON "icon.ico"` 改为 `1 ICON "icon.ico"`；`build.rs`、`assets/icon.ico`、`src/ui/app_icon.rs` 与 `WindowOptions.icon` 设置均保持不变。
- **验收**：Windows 交叉编译产物用 `x86_64-w64-mingw32-objdump -p rustps.exe` 查看 `.rsrc` 资源目录，类型 14（RT_GROUP_ICON）下应出现 `Entry: ID: 0x000001`（而不是仅有字符串名 `IDI_APP_ICON`）；用真实模型对话不再出现「SSE 响应缺少 choices[0]」，若服务端返回错误则显示服务端错误摘要。

### 2.31 脸型五官（v0.2.5）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-SHAPE-01 | 关键点液化变形 | 基于人脸检测的 5 个关键点，对瘦脸、大眼、瘦鼻、下巴四个参数做位移场变形，保持尺寸与 alpha | P0 |
| F-SHAPE-02 | 调整栏页签 | 调整栏新增「脸型」页签（第 11 位），两行两列滑块与重置按钮，拖动实时预览 | P0 |
| F-SHAPE-03 | 状态与撤销 | 脸型参数属于编辑参数：可撤销/重做、随渲染结果保存，AI 可见可改 | P0 |
| F-SHAPE-04 | MCP 工具 | 新增 `adjust_face_shape` 工具（`slim_face`、`big_eyes`、`slim_nose`、`chin`），返回 `before`/`after` | P0 |

**脸型五官（v0.2.5）**

- **参数与校验**：`FaceShape { slim_face: f32, big_eyes: f32, slim_nose: f32, chin: f32 }`，`slim_face`/`big_eyes`/`slim_nose` ∈ [0, 1]，`chin` ∈ [-1, 1]，默认全 0；`EditParams.face_shape: FaceShape`。非有限数返回「脸型参数必须是有限数值」；越界返回「瘦脸强度 {v} 超出允许范围 [0, 1]」「大眼强度 {v} 超出允许范围 [0, 1]」「瘦鼻强度 {v} 超出允许范围 [0, 1]」「下巴 {v} 超出允许范围 [-1, 1]」。校验失败不改动参数、不记历史。
- **变形算法（位移场 + 整图双线性重采样；v0.2.9 起按 §2.35 重写位移场，旧坐标与系数不再使用）**：
  - 输入为当前渲染像素与 `detect_faces` 得到的人脸列表（每张脸含框 `x, y, w, h` 与 5 个关键点：右眼、左眼、鼻尖、右嘴角、左嘴角）。
  - 衰减函数：`falloff(d, r) = (1 − (d/r)²)²`（`d < r` 时），否则 0。
  - 位移场 D 对每个像素初始化为 (0, 0)，对人脸列表中的每张脸的每个控制累加：
    - 瘦脸：左脸颊控制点 `(x + 0.05w, y + 0.60h)` 位移 `(+0.10w · slim_face, 0)`，右脸颊控制点 `(x + 0.95w, y + 0.60h)` 位移 `(−0.10w · slim_face, 0)`，半径均为 `0.40w`。
    - 大眼：对左右眼关键点 c，半径 `0.16w`，位移 `(p − c) · 0.30 · big_eyes · falloff`（p 为当前像素坐标）。
    - 瘦鼻：对鼻尖关键点 c，半径 `0.12w`，水平位移 `sign(c.x − p.x) · 0.07w · slim_nose · falloff`，垂直位移 0。
    - 下巴：控制点 `(x + 0.5w, y + 0.95h)` 位移 `(0, chin · 0.08h · falloff)`，半径 `0.25h`。
  - 输出像素 `(px, py)` 取源坐标 `(px − D.x, py − D.y)`，四通道（RGBA）双线性插值并四舍五入回 u8，采样坐标钳制到 `[0, w−1] × [0, h−1]`。
  - 四个参数全为 0（恒等）、无人脸或检测失败时输出逐字节不变；尺寸不变；不新增外部依赖。
- **渲染顺序**：旋转 → 裁剪 → 擦除 → 曝光 → 白平衡 → 影调 → 色阶 → 曲线 → 滤镜 → 区域 → 细节 → 美颜 → 脸型 → 抠图。渲染时对当前像素调用 `detect_faces`（失败或无人脸则跳过变形，不报错）。
- **会话与历史**：`EditSession::set_face_shape(FaceShape) -> Result<(), String>`：值相同直接返回且不记历史；变化时记录一条历史；`describe_change` 增加「脸型」标签。
- **参数与工具**：`params` JSON 增加 `"face_shape": {"slim_face":…,"big_eyes":…,"slim_nose":…,"chin":…}`；新增 `adjust_face_shape` 工具（四个字段必填 f32），校验失败返回「脸型调整失败：{error}」，成功返回 `before`/`after`；未打开图片沿用既有 NO_IMAGE 错误；系统提示补充 `adjust_face_shape` 一句。
- **界面**：调整栏新增页签「脸型」（id `adjust-tab-face`，位于「美颜」之后第 11 位）；所有页签按钮内边距由 2px 改为 0px（`px_0()`）：页签总宽 `10×30 + 44 + 10×4 = 384`，脸型页签内容 `2×(28 + 4 + 28 + 4 + 36) + 8 = 208`，总宽 `32 + 384 + 12 + 208 = 636 ≤ 644`。脸型页签三行布局（112px）：第 1 行瘦脸（`face-slim-slider`/`face-slim-value`）与大眼（`face-eyes-slider`/`face-eyes-value`）；第 2 行瘦鼻（`face-nose-slider`/`face-nose-value`）与下巴（`face-chin-slider`/`face-chin-value`）；第 3 行「重置」（`face-reset`）。滑块轨道 28px、数值宽 36px；步进 0.05；数值格式：瘦脸/大眼/瘦鼻为 `0.00`，下巴为 `0.00`/`+0.50`/`-0.25`；拖动与历史合并规则同其它滑块；重置归零并记一条历史，状态提示「已重置脸型」。最小窗口下页签与内容总宽不超过预览列宽。

### 2.32 界面与交互梳理（v0.2.6）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-UI-01 | 显式保存 | 标题栏新增保存按钮（有图时显示），点击弹出另存为对话框；不自动保存；Ctrl/Cmd+S 触发 | P0 |
| F-UI-02 | 标题栏整合 | 撤销/重做图标按钮移至标题栏左侧；移除顶部工具条与「历史」按钮及历史面板 | P0 |
| F-UI-03 | 左侧分类栏 | 左侧图标分类栏（基础/调色/细节/人像/区域/修复/裁剪）+ 类别面板（宽 340），编辑控件全部迁入左侧栏 | P0 |
| F-UI-04 | 模式与面板 | 裁剪/修复/区域类别进入对应画布模式，面板展示确认/取消与提示；普通类别面板内为子页签+控件 | P0 |
| F-UI-05 | 视觉统一 | 标题栏与分类栏统一为图形按钮或图形+文字，统一样式与 hover，去掉重复按钮 | P1 |

**界面与交互梳理（v0.2.6）**

- **显式保存（F-UI-01）**：
  - 不自动保存、不写原文件；用户预览满意后手动保存当前渲染结果。
  - 纯函数（`src/ui/save.rs`）：`suggested_save_name(original_name: &str) -> String`：取文件名主干（去掉最后一个扩展名，空主干用 `image`），返回 `{stem}-edited.png`。示例：`photo.jpg` → `photo-edited.png`、`photo` → `photo-edited.png`、`a.b.png` → `a.b-edited.png`、`.hidden` → `.hidden-edited.png`。`save_dialog_defaults(original_path: Option<&Path>, fallback_dir: &Path) -> (PathBuf, String)`：目录 = 原图父目录（非空）否则 `fallback_dir`；名称 = `suggested_save_name(原图文件名或 "image")`。无原图路径时默认名 `image-edited.png`。
  - 引擎（`src/engine/image.rs`）：新增 `pub fn save_rgba(image: &RgbaImage, path: &Path) -> Result<(), String>`：扩展名为 `jpg`/`jpeg`（忽略大小写）时以 RGB 保存（丢弃 alpha），其它扩展名按 RGBA 保存；失败消息「保存图片失败：{error}」。`src/mcp/executor.rs` 的 `save_rendered_image` 改为调用它（行为与既有测试一致）。失败消息「保存图片失败：{error}」。
  - App：保存按钮 `titlebar-save`（无图时不显示）；无图不弹框；点击或 Ctrl/Cmd+S 调 `save_image_dialog(window, cx)`：通过 `cx.prompt_for_new_path(&dir, Some(&name))` 询问路径（取消静默）；选定后在后台线程 `session.render()` + `save_rgba`；成功状态栏「已保存到 {path}」，失败「保存失败：{error}」；不修改原图，不更改当前文档的 path/name。
  - 快捷键：`src/main.rs` 的 `bind_keys` 增加 `ctrl-s` 与 `cmd-s` → `SaveImage` action；`App` 根元素绑定 `.on_action(cx.listener(Self::on_save_image))`。
- **标题栏（F-UI-02）**：
  - 左组：应用图标(18px)、标题（截断）、撤销 `titlebar-undo`、重做 `titlebar-redo`（32×32 图标按钮，内联 SVG 左/右弯箭头；不可用时 opacity 0.4 且不绑定点击）；中间拖拽区；右组：打开 `titlebar-open`（图标按钮）、保存 `titlebar-save`（图标按钮，仅 `has_image` 时显示）、设置 `titlebar-settings`（图标按钮）、窗口最小化/最大化/关闭（保持原样）。
  - `title_bar::render(title: &str, palette: &'static Theme, is_maximized: bool, has_image: bool, can_undo: bool, can_redo: bool, cx: &mut Context<App>)`。
  - 移除 `history-button` 按钮、`src/ui/history_panel.rs` 模块与 App 的 `history_open` 字段及 `toggle_history`/`close_history`/`jump_to_history` 渲染路径（引擎层 `EditSession::history_entries/history_index/jump_to` 保留，不删）。Esc 顺序：设置 → 裁剪 → 擦除 → 区域。
  - 移除顶部工具条那一排按钮：App 不再渲染 `toolbar::render`；原工具条中的按钮与控件迁入左侧面板（见下）。
- **左侧分类栏（F-UI-03）**：新增 `src/ui/sidebar.rs`：
  - 常量：`pub const SIDEBAR_RAIL_WIDTH: f32 = 68.0`、`pub const SIDEBAR_PANEL_WIDTH: f32 = 340.0`。
  - `pub enum SidebarCategory { Basic, Color, Detail, Portrait, Region, Repair, Crop }`（derive Debug, Clone, Copy, PartialEq, Eq）。
  - `SidebarCategory::ALL: [SidebarCategory; 7]`，顺序 Basic, Color, Detail, Portrait, Region, Repair, Crop。
  - `id()`：basic / color / detail / portrait / region / repair / crop；`label()`：基础 / 调色 / 细节 / 人像 / 区域 / 修复 / 裁剪。
  - `tabs(self) -> &'static [AdjustTab]`：Basic → `[Exposure, WhiteBalance, Tone]`；Color → `[Filter, Levels, Curve]`；Detail → `[Detail]`；Portrait → `[Cutout, Beauty, Face]`；Region/Repair/Crop → 空。`default_tab(self) -> Option<AdjustTab>`：`tabs().first().copied()`。
  - `pub fn category_for_tab(tab: AdjustTab) -> SidebarCategory`：Exposure/WhiteBalance/Tone → Basic；Filter/Levels/Curve → Color；Detail → Detail；Cutout/Beauty/Face → Portrait；Region → Region。
  - `pub fn category_button_id(category: SidebarCategory) -> String`：`sidebar-cat-{id}`。
  - `pub fn render_rail(active: SidebarCategory, palette: &'static Theme, cx: &mut Context<App>) -> impl IntoElement`：垂直 7 个类别按钮（宽 68、高 60，内联 SVG 图标 20px + 文字 `text_xs`），选中项背景 `surface`、图标与文字 `accent` 色并带左侧 2px 指示条；点击调用 `App::select_sidebar_category(category, cx)`。
  - `pub fn panel(content: impl IntoElement, palette: &'static Theme) -> impl IntoElement`：宽 340、全高、`bg(palette.panel)`、右边框 `border_r_1`、`p_3`、`flex_col`、`gap_2`、`overflow_hidden`。
  - App 状态：`sidebar_category: SidebarCategory`（默认 Basic）；`select_sidebar_category(category, cx)`：Crop → `enter_crop_mode`；Repair → `enter_erase_mode`；Region → `enter_region_mode`；其余退出三种模式，设置 `sidebar_category`，把 `adjust_tab` 设为该类别默认页签（若当前页签不属于该类别）。进入模式时 `sidebar_category` 同步设为对应类别以高亮。
  - 布局：body 行 = 左栏（rail + 面板，仅 `document.is_some()` 时显示）+ 预览列（画布，移除底部 adjust 栏）+ 聊天面板（380 宽）。最小窗口 1024 下 `1024 - 68 - 340 - 380 = 236px` 留给预览。
- **面板内容（F-UI-04）**：
  - 普通类别（Basic / Color / Detail / Portrait）：面板顶部为类别子页签按钮（沿用现有 id `adjust-tab-exposure`/`adjust-tab-white-balance`/`adjust-tab-filter`/`adjust-tab-levels`/`adjust-tab-curve`/`adjust-tab-detail`/`adjust-tab-cutout`/`adjust-tab-tone`/`adjust-tab-beauty`/`adjust-tab-face`，点击 `App::set_adjust_tab`），下方为对应控件（复用现有各 bar 的 `render`）；控件应在 340 宽面板内完整显示（曝光行按面板宽度调整轨道/数值宽度即可，不改 `EXPOSURE_MIN_EV/MAX_EV/STEP` 与纯函数）。
  - 裁剪类别：旋转控件（`toolbar-rotate-ccw`「↺ 90°」、`toolbar-rotate-cw`「↻ 90°」、`toolbar-rotate-180`「180°」、角度滑块 `toolbar-angle-slider` 与角度数值）、裁剪比例按钮（id `toolbar-ratio-free`/`toolbar-ratio-square`/`toolbar-ratio-four-three`/`toolbar-ratio-sixteen-nine`/`toolbar-ratio-three-two`）、确认 `toolbar-crop-confirm`「确认裁剪」、取消 `toolbar-crop-cancel`「取消」、提示「在画布上拖拽选择裁剪区域」。按钮在 340 宽面板内自动换行或不溢出。
  - 修复类别：提示「在画布上拖拽选择要擦除的区域」、确认 `toolbar-erase-confirm`「确认擦除」、取消 `toolbar-erase-cancel`。
  - 区域类别：区域控件（`region_bar::render`）、提示「在画布上拖拽选择区域」、确认 `toolbar-region-confirm`「确认区域」、取消 `toolbar-region-cancel`。
  - 原工具条按钮的 id 与行为保持不变（`enter_crop_mode`/`enter_erase_mode`/`enter_region_mode`/`set_crop_ratio`/旋转/角度滑块等）。
- **视觉统一（F-UI-05）**：标题栏图标按钮 32×32、圆角 `rounded_md`、hover `surface`；分类栏选中高亮；面板子页签为圆角小按钮；去掉重复按钮（顶部工具条整排移除）；不新增第三方依赖；不联网。

### 2.33 界面与交互完善（v0.2.7）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-UX-01 | 标题栏提示 | 标题栏图形按钮 hover 显示 tooltip；有快捷键的同时显示快捷键 | P0 |
| F-UX-02 | 侧栏收折 | 左侧分类栏与右侧 AI 面板各自可收折/展开，收折后画布自动扩展 | P0 |
| F-UX-03 | 面板单列 | 操作面板每行只放一个动作，滑块用足面板宽度，行尾数值可点击手动输入 | P0 |
| F-UX-04 | AI 面板 | 消息区可滚动、文本可复制；用户消息靠右且去掉「你/AI」标签；显示思考与工具调用过程；用户消息可撤回（连带回退期间图片修改） | P0 |
| F-UX-05 | 设置窗口与文本框 | 设置窗口标题栏（含关闭按钮）固定不随内容滚动；文本框支持鼠标定位/拖选/双击选词/三击全选/右键菜单 | P0 |
| F-UX-06 | 请求上限可配置 | 每条用户消息的模型请求次数上限（现固定 8）改为设置项并持久化 | P1 |

**标题栏提示（F-UX-01）**

- 新增 `src/ui/tooltip.rs`：
  - `pub fn tooltip_label(label: &str, shortcut: Option<&str>) -> String`：有快捷键时 `{label} ({shortcut})`，否则 `{label}`。示例：`tooltip_label("撤销", Some("Ctrl+Z")) == "撤销 (Ctrl+Z)"`。
  - `pub fn shortcut_text(canonical: &str) -> String`：非 macOS 原样返回；macOS 下把前缀 `Ctrl+` 替换为 `⌘`（如 `Ctrl+Z` → `⌘Z`）。纯函数、不读运行时平台以外的状态。
  - `pub fn build_tooltip(text: impl Into<SharedString>, palette: &'static Theme) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static`：构造浮层视图（深色/浅色跟随 palette：背景 `panel`、边框 `border`、文字 `text`、`text_xs`、`px_2 py_1`、`rounded_md`、阴影）。
- 标题栏的图标按钮（撤销/重做/打开/保存/设置）与窗口控制按钮（最小化/最大化或还原/关闭）全部挂 tooltip，文案与快捷键：
  - 撤销 `Ctrl+Z`、重做 `Ctrl+Y`、打开 `Ctrl+O`、保存 `Ctrl+S`、设置（无快捷键，仅「设置」）；窗口按钮仅名称（最小化/最大化或还原/关闭）。
  - 左侧分类栏的 7 个类别按钮同样挂 tooltip（仅名称，无快捷键）。
- 禁用状态（如无图时的撤销/重做/保存）仍显示 tooltip。

**侧栏收折（F-UX-02）**

- 标题栏左组新增两个图标按钮：`titlebar-toggle-sidebar`（收起/展开左侧栏）、`titlebar-toggle-chat`（收起/展开右侧 AI 面板），均带 tooltip（收起左侧栏/展开左侧栏、收起助手面板/展开助手面板）。
- 新增 `src/ui/layout.rs` 纯函数（不依赖 gpui 状态）：
  - `pub const SIDEBAR_RAIL_WIDTH: f32`、`SIDEBAR_PANEL_WIDTH: f32`、`CHAT_PANEL_WIDTH: f32 = 380.0` 由 sidebar/chat 模块导出或在此声明（保持既有 68/340/380 数值不变）。
  - `pub fn left_column_width(sidebar_collapsed: bool) -> f32`：收折为 `0.0`，否则 `SIDEBAR_RAIL_WIDTH + SIDEBAR_PANEL_WIDTH`。
  - `pub fn right_column_width(chat_collapsed: bool) -> f32`：收折为 `0.0`，否则 `CHAT_PANEL_WIDTH`。
  - `pub fn canvas_width(window_width: f32, sidebar_collapsed: bool, chat_collapsed: bool) -> f32`：`window_width - left - right`，下限 `0.0`。
  - `pub fn toggle_hint(collapsed: bool, label: &str) -> String`：收折时「展开{label}」、否则「收起{label}」。
- App 新增状态 `sidebar_collapsed: bool`、`chat_collapsed: bool`（默认 false）与方法 `toggle_sidebar(cx)`、`toggle_chat(cx)`；收折时不渲染对应列，画布列 `flex_1` 自动扩展；状态不持久化。

**面板单列与数值输入（F-UX-03）**

- 新增 `src/ui/control_row.rs`（左侧面板通用行控件，所有 bar 复用）：
  - 常量：`pub const PANEL_INNER_WIDTH: f32 = 316.0`（340 − 左右内边距 12×2）；`pub const ROW_LABEL_WIDTH: f32 = 56.0`；`pub const ROW_VALUE_WIDTH: f32 = 56.0`；`pub const ROW_GAP: f32 = 8.0`；`pub const ROW_TRACK_WIDTH: f32 = PANEL_INNER_WIDTH − ROW_LABEL_WIDTH − ROW_VALUE_WIDTH − 2.0 * ROW_GAP`（=188.0）；`pub const ROW_HEIGHT: f32 = 32.0`；`pub const BUTTON_ROW_HEIGHT: f32 = 30.0`。
  - `pub fn row_total_width() -> f32`：`ROW_LABEL_WIDTH + ROW_GAP + ROW_TRACK_WIDTH + ROW_GAP + ROW_VALUE_WIDTH`，必须等于 `PANEL_INNER_WIDTH`。
  - `pub fn panel_height(rows: usize) -> f32`：`rows as f32 * ROW_HEIGHT + (rows.saturating_sub(1)) as f32 * ROW_GAP`（面板内容高度由行数决定，取代旧的 `*_BAR_HEIGHT` 常量）。
  - `pub fn fraction_in_bounds(bounds: Bounds<Pixels>, mouse_x: Pixels) -> f32`：`(mouse_x − bounds.origin.x) / bounds.size.width`，钳制 `0.0..=1.0`；宽度非正时返回 `0.0`。滑块轨道铺满自身 bounds，不再按「固定轨道宽居中」反推偏移。
  - `pub fn parse_number(text: &str, min: f32, max: f32, step: f32) -> Option<f32>`：`trim` 后解析十进制浮点（允许前导 `+`/`-`），拒绝空串、NaN、无穷；钳制到 `min..=max`；`step > 0` 时按 `step` 量化（四舍五入）；不合法返回 `None`。示例：`parse_number("1.5", -5.0, 5.0, 0.05) == Some(1.5)`、`parse_number("abc", ...) == None`、`parse_number(" 90 ", -5.0, 5.0, 0.05) == Some(5.0)`。
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum ValueField`：被编辑参数的标识 — `Exposure`、`Temperature`、`Tint`、`LevelsBlack`、`LevelsWhite`、`LevelsGamma`、`CurveShadows`、`CurveMidtones`、`CurveHighlights`、`DetailSharpen`、`DetailDenoise`、`CutoutTolerance`、`CutoutFeather`、`ToneShadows`、`ToneHighlights`、`RegionExposure`、`RegionFeather`、`BeautySmooth`、`BeautyWhiten`、`BeautyTone`、`BeautyBlemish`、`FaceSlim`、`FaceEyes`、`FaceNose`、`FaceChin`；`impl ValueField { pub fn id(self) -> &'static str }`（kebab-case，如 `region-exposure`）。
- 布局规则（所有类别面板统一）：
  - 每行只放一个可调参数：`标签(56) + 滑块轨道(188，弹性铺满) + 数值(56)`；不再并排两个参数。
  - 按钮（重置/自动/一键美颜/确认/取消/开关等）各占独立整行，左对齐、可一行多个按钮，但不得与滑块同行。
  - 面板内容宽度不超过 `PANEL_INNER_WIDTH`，取消旧的横向滚动容器（`scrollable_row`）。
  - 各 bar 的 `*_TRACK_WIDTH`/`*_VALUE_WIDTH`/`*_BAR_HEIGHT` 常量与 adjust_bar 的 `ADJUST_BAR_HEIGHT`/`LEVELS_BAR_HEIGHT`/`CURVE_BAR_HEIGHT`/`CUTOUT_BAR_HEIGHT`/`TONE_BAR_HEIGHT`/`REGION_BAR_HEIGHT` 随之删除，统一改用 `control_row` 常量与 `panel_height(rows)`；参数映射与格式化纯函数（`fraction_from_*`/`*_from_fraction`/`format_*`）保持签名与行为不变。
- 数值手动输入：
  - 数值单元格显示 `format_*` 文本，鼠标悬停出现编辑暗示，点击后该行数值区替换为输入框（复用 `TextInput`，id `value-edit-input`），预填**纯数字**（去掉单位与正号，如 `+0.50 EV` → `0.5`、`6500 K` → `6500`），自动全选并聚焦。
  - 回车或失去焦点提交：`parse_number` 成功则调用对应 App setter（等价于拖动滑块到该值，进撤销历史）；失败则提示「请输入 {min}–{max} 之间的数值」并恢复原显示；Esc 取消。
  - 纯函数 `pub fn number_input_text(field: ValueField, value: f32) -> String`（由 `format_*` 去单位得到输入文本）与 `pub fn value_range(field: ValueField) -> (f32, f32, f32)`（返回 min/max/step）由 control_row 提供，便于测试。
  - App 状态：`value_edit_field: Option<ValueField>`；方法 `begin_value_edit(field, cx)`、`commit_value_edit(cx)`、`cancel_value_edit(cx)`；同一时刻最多一个输入框处于编辑态；点击面板其它区域或切换页签时提交或取消（不残留）。

**AI 面板重构（F-UX-04）**

- 消息区可滚动：`chat::render` 接收 `&ScrollHandle`（App 持有 `chat_scroll`），消息容器改为 `.id("chat-messages").flex_1().min_h(px(0.0)).overflow_y_scroll().track_scroll(&scroll)`；新消息产生后调用 `scroll.scroll_to_bottom()`（仅在用户本来位于底部附近时自动跟随，判定纯函数 `pub fn should_follow_scroll(offset_y: f32, content_height: f32, viewport_height: f32) -> bool`：`content_height − offset_y − viewport_height <= 80.0`）。
- 角色呈现：去掉「你/AI」文字标签；用户消息右对齐气泡（背景 `palette.accent.opacity(0.18)`、圆角、`text` 颜色、最大宽度 92%），AI 消息左对齐气泡（背景 `palette.surface`），系统消息居中 `text_xs text_muted`（错误用 `danger`）。
- 文本可复制：鼠标悬停在消息上时，气泡角落显示复制图标按钮 `chat-copy-{index}`（`index` 为消息在 `chat.messages` 中的下标），点击把该条消息正文写入系统剪贴板（`cx.write_to_clipboard(ClipboardItem::new_string(...))`），状态栏提示「已复制消息内容」；输入框本身继续支持既有 Ctrl/Cmd+C/V/X/A 与鼠标选择。
- 思考与工具过程：
  - AI 消息气泡上方渲染「工具调用」折叠条：未展开时一行摘要 `pub fn steps_summary_line(steps: &[ExecutedStep]) -> String`（如 `3 步 · adjust_exposure 等`，无步骤时不显示）；点击 `chat-steps-{index}` 展开为逐行 `ExecutedStep::summary()`（失败行 `danger`）。展开状态由 App 的 `chat_steps_open: HashSet<usize>` 之类集合维护（不要求可测试的纯函数）。
  - 推理内容：若模型返回 `reasoning_content`/`reasoning`（见设计 §3.31），在 AI 正文上方以 `text_xs text_muted` 显示简要思考（单行折叠预览，纯函数 `pub fn brief_preview(text: &str, max_chars: usize) -> String`：把连续空白压成单个空格，超过 `max_chars` 个字符截断并加 `…`），点击 `chat-reasoning-{index}` 展开全文；流式过程中推理文本实时可见。
- 撤回：每条**用户**消息右侧显示撤回按钮 `chat-retract-{index}`（AI 忙时禁用/隐藏），点击 `App::retract_turn(index, cx)`：
  - 回退图片：恢复到该条用户消息发送前的编辑状态快照（`EditSession` 检查点，见设计 §3.31，包含撤销栈），随后同步预览与状态栏「已撤回该轮对话与相关修改」。
  - 回退对话：删除该条用户消息及其后的所有消息（含该轮 AI 回复），重建模型上下文，写回会话文件。
  - 不删除已保存到磁盘的图片；快照仅存在于内存会话（收折/重开图片后失效）。

**设置窗口与文本框（F-UX-05）**

- 设置窗口结构（参考 ViewRS）：弹窗 `settings-dialog` 内部为「左导航 + 右侧列」；右侧列顶部为**固定标题栏**（高 52，含分类标题与 `settings-close` 关闭按钮，下边框），下方为 `settings-content`（`flex_1 min_h_0 overflow_y_scroll`）——只有内容滚动，关闭按钮与标题不随滚动移出。
- 视觉：沿用 ViewRS 的层级与字号（标题 `text_sm` 半粗、说明 `text_xs` 弱化、导航项 30–36 高圆角、hover 背景 `surface`、选中 `accent`），配色继续用 RustPS `Theme`；不新增第三方依赖。
- 文本框鼠标操作（`src/ui/text_input.rs`）：
  - 左键单击定位光标（含行首/行尾空白处映射到 0/末尾）；拖拽扩展选区（保持现有行为）；Shift+单击扩展选区。
  - 双击选中光标处单词（`pub fn word_range_at(text: &str, offset: usize) -> Range<usize>`：以 Unicode 字母数字与 `_` 为词字符，空文本返回 `0..0`；越界偏移钳制）；三击全选。
  - 右键弹出上下文菜单（不依赖系统菜单）：`剪切 / 复制 / 粘贴 / 全选`，禁用项置灰（无选区时剪切/复制禁用，空剪贴板时粘贴不禁用以保持简单）；菜单项 id `ctx-cut`、`ctx-copy`、`ctx-paste`、`ctx-select-all`，快捷键文案 `Ctrl+X/C/V/A`（macOS 由 `shortcut_text` 转换）；点击菜单项执行与键盘等价的动作并在窗口外按下/选择后关闭；密码（遮罩）框禁用剪切/复制项。
  - 设置窗口与对话输入框共用同一组件，修复对两处同时生效；符合 Windows 通用控件习惯（右键菜单、双击选词、拖选）。

**模型请求上限可配置（F-UX-06）**

- `settings.json` 新增顶层键 `max_model_requests`（整数，默认 8，范围 1–100），读写走伴生函数（保留文件内其它键）：`load_max_model_requests_from(&Path) -> usize`、`load_max_model_requests() -> usize`、`save_max_model_requests_to(&Path, usize) -> io::Result<()>`、`save_max_model_requests(usize) -> io::Result<()>`；缺失/非整数/越界回落默认 8 并在保存时写回钳制值。
- `ChatController` 的每轮请求上限由实例字段决定（默认仍为常量 `MAX_MODEL_REQUESTS = 8`，既有断言不变），新增 `set_max_requests(usize)`/`get_max_requests()`；达到上限的提示文案按实际配置生成，仍包含「达到工具调用上限」子串（既有测试断言）。
- 设置页 AI 分类新增数值输入 `ai-max-requests-input`（标签「单次消息模型请求上限」+ 说明「范围 1–100，默认 8」）；保存时校验并持久化，立即对后续对话生效。

### 2.34 交互修复、草稿与美颜算法优化（v0.2.8）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-FIX-01 | AI 面板位置 | 修复 AI 面板展开后出现在主内容行下方（靠左）的问题：展开时固定在预览画布右侧 | P0 |
| F-FIX-02 | 撤回图标 | 用户消息的撤回按钮改为图标按钮，与同位置的复制按钮风格一致 | P0 |
| F-FIX-03 | 草稿与自动保存 | 修图每一步自动保存为草稿（参数 + 对话）；标题栏新增「草稿」入口列出草稿，打开草稿恢复图片、参数与原会话；直接打开图片时对话为空白 | P0 |
| F-FIX-04 | 文本框选区可见 | 文本框选区背景可见（高亮），鼠标拖选可越出输入框边界，在框外松开正确结束拖选 | P0 |
| F-FIX-05 | 美颜算法优化 | 重写美颜算法：保边平滑、软皮肤蒙版、亮度/色度分离的调色，避免抹平五官纹理或把五官当作斑点处理导致「变形」 | P0 |

**AI 面板位置（F-FIX-01）**

- 根因：`App::render` 把 `chat_panel` 加到了根容器（`flex_col`）上，成为主内容行下方的独立一行、靠左显示；应加在主内容行（`flex_row`）的预览列之后。
- 修复后主内容行（`flex_row`）列顺序：左侧栏（未收折时 rail + panel）→ 预览画布 → 右侧 AI 面板（未收折时）；根容器只包含标题栏、主内容行、状态栏。
- 新增纯函数 `layout::body_columns(sidebar_collapsed: bool, chat_collapsed: bool) -> Vec<&'static str>`：按 `sidebar → preview → chat` 顺序返回当前显示的列（收折的列不包含），`render` 的列顺序必须与此一致。

**撤回图标按钮（F-FIX-02）**

- `src/ui/chat.rs` 中用户消息右侧的撤回按钮由文字「撤回」改为 12px SVG 图标（与复制按钮同为 20×20、`rounded_md`、hover `surface` 样式），tooltip 保持「撤回该轮对话并回退期间的图片修改」；id 仍为 `chat-retract-{index}`，点击行为不变。

**草稿与自动保存（F-FIX-03）**

- 新增 `src/drafts.rs`：
  - `pub const DRAFTS_FILE_NAME: &str = "drafts.json";`、`pub const MAX_DRAFTS: usize = 50;`
  - `#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)] #[serde(default)] pub struct Draft { pub id: String, pub title: String, pub image_path: String, pub params: EditParams, pub messages: Vec<SessionMessage>, pub updated_at: u64 }`（同时实现 `Default`）
  - `#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)] #[serde(default)] pub struct DraftStore { pub drafts: Vec<Draft> }`
  - 方法：`next_id(&self) -> String`（`draft-1`、`draft-2`…，取已有同前缀数字最大值 + 1）、`upsert(&mut self, draft: Draft)`（同 id 替换，否则 push；超过 `MAX_DRAFTS` 时丢弃 `updated_at` 最旧的）、`get(&self, id: &str) -> Option<&Draft>`、`remove(&mut self, id: &str) -> bool`、`sorted(&self) -> Vec<&Draft>`（按 `updated_at` 降序，同值时按 id 升序）。
  - 纯函数 `pub fn draft_title(image_path: &str) -> String`：取路径最后一段去掉扩展名；空或取不到时返回 `"草稿"`。
  - 路径与持久化（与 sessions.json 同目录规则）：`pub fn drafts_path_for(platform: SettingsPlatform, env: &impl Fn(&str) -> Option<OsString>) -> Option<PathBuf>`、`pub fn drafts_path() -> Option<PathBuf>`、`pub fn load_from(path: &Path) -> DraftStore`（缺失/损坏/格式不符回落空集合，不 panic）、`pub fn save_to(path: &Path, store: &DraftStore) -> io::Result<()>`。
- 参数可序列化：`EditParams` 与全部子类型（`Crop`、`Levels`、`Curve`、`Detail`、`Cutout`、`EraseRegion`、`ToneMapping`、`RegionLayer`、`RegionShape`、`SkinBeauty`、`FaceShape`、`FilterPreset`、`Exposure`、`WhiteBalance`、`Rotation`）补充 `Serialize`/`Deserialize`（保持 `Copy`；结构体加 `#[serde(default)]`；枚举用默认名称，保证 JSON 往返相等）。
- `EditSession::restore_params(&mut self, params: EditParams) -> Result<(), String>`：按现有校验规则校验全部参数（曝光、白平衡、色阶、曲线、细节、抠图、影调、区域层、美颜、脸型、擦除、裁剪）；失败返回 `Err(...)` 且不改动会话；成功则整体替换 `params`，清空撤销/重做栈与 `interaction_before`，不记历史。
- App 草稿状态与自动保存（`src/app.rs`）：
  - 字段：`draft_store: DraftStore`、`active_draft_id: Option<String>`、`drafts_open: bool`、私有 `draft_snapshot: Option<(EditParams, usize)>`（上次保存的参数与消息数）。
  - `fn autosave_draft(&mut self)`：无图返回；由 `session_params()` 与 `session_messages_from_chat(&self.chat.messages)` 组成快照，与 `draft_snapshot` 相同则跳过；否则取 `active_draft_id` 或 `draft_store.next_id()`，构造 `Draft { id, title: draft_title(&image_path), image_path, params, messages, updated_at: 当前 Unix 秒 }`，`upsert` 后 `save_to(drafts_path(), &store)`（失败静默），写回 `active_draft_id` 与 `draft_snapshot`。
  - 触发点：`finish_history_step` 末尾、`sync_preview_from_session` 末尾、对话流式轮询循环每次 tick（捕获工具逐步修改参数）、`finish_chat` 末尾、`retract_turn` 末尾。
  - 打开图片（`finish_open`）：不再按图片路径从 `sessions.json` 恢复会话——清空 `chat.messages`、流式文本，`chat_controller.set_history(vec![])`，`active_draft_id = None`、`draft_snapshot = None`；该图片的对话窗口为空白。
  - `open_draft(&mut self, id: &str, window, cx)`：草稿不存在 → 状态栏「打开草稿失败：草稿不存在」；按 `image_path` 读取图片（失败 → 「打开草稿失败：{error}」）；`EditSession::new(document)` + `restore_params(draft.params)`（失败 → 「打开草稿失败：{error}」）并 `render()` 更新图片与预览；`chat.messages = chat_messages_from_session(&draft.messages)`、`chat_controller.set_history(llm_history_from_session(&draft.messages))`、`chat_session_key = draft.image_path.clone()`、`active_draft_id = Some(draft.id.clone())`、清空 `turn_checkpoints` 与各模式标志、`drafts_open = false`、状态栏「已打开草稿 {title}」。
  - `delete_draft(&mut self, id: &str)`：从 `draft_store` 移除、若为当前草稿则 `active_draft_id = None`、保存文件。
- 标题栏新增图标按钮 `titlebar-drafts`（位于 `titlebar-open` 与 `titlebar-save` 之间），tooltip「草稿」，点击 `toggle_drafts` 切换 `drafts_open`。
- 新增 `src/ui/drafts_ui.rs`：
  - 常量 `pub const DRAFTS_PANEL_WIDTH: f32 = 420.0`、`pub const DRAFTS_PANEL_MAX_HEIGHT: f32 = 480.0`。
  - 纯函数 `pub fn draft_item_id(id: &str) -> String`（`drafts-item-{id}`）、`pub fn draft_delete_id(id: &str) -> String`（`drafts-item-delete-{id}`）、`pub fn draft_summary(draft: &Draft) -> String`（`{title} · {n} 条消息`）。
  - `pub fn render(store: &DraftStore, palette: &'static Theme, cx: &mut Context<App>) -> impl IntoElement`：全屏遮罩 `drafts-overlay`（点击关闭），面板 `drafts-panel`（宽 420、最大高 480、`rounded_lg`、`bg panel`、`border_1`、`shadow_lg`），头部「草稿」+ 关闭按钮 `drafts-close`，列表 `drafts-list`（`overflow_y_scroll`，空时显示「暂无草稿」）；每条为 `drafts-item-{id}` 行（显示 `draft_summary`，点击 `open_draft`）与删除按钮 `drafts-item-delete-{id}`（点击 `delete_draft`，`stop_propagation`）。
- `sessions.json` 读写函数保留（`chat_sessions.rs` 与既有测试不受影响），App 不再用它决定打开图片后的对话内容。

**文本框选区可见与拖选（F-FIX-04）**

- 根因一：`TextElement::paint` 只调用 `ShapedLine::paint`，GPUI 的 `paint` 不绘制 `TextRun.background_color`，选区高亮从未显示（选区状态本身存在，所以 Ctrl+C 能复制）——需在 `line.paint(...)` 之前调用 `line.paint_background(bounds.origin, px(LINE_HEIGHT), gpui::TextAlign::Left, None, window, cx)`。
- 根因二：`TextInput::index_for_point` 用 `bounds.localize(&position)?` 判定命中，点击落在行框上下留白或拖出输入框时返回 `None`——改为只按 `position.x - bounds.left()` 求 `line.closest_index_for_x(...)`（自带两端钳制），不再因纵坐标越界放弃。
- 拖选越界：`dragging` 为真时在 `TextElement::paint` 中用 `window.on_mouse_event` 注册 `MouseMoveEvent`（按 `index_for_point` 扩展选区）与 `MouseUpEvent`（结束拖选、`notify`）监听；元素上补 `.on_mouse_up_out(MouseButton::Left, ...)` 兜底。
- 菜单、双击选词、三击全选、键盘快捷键保持 v0.2.7 行为不变。

**美颜算法优化（F-FIX-05）**

- 目标：修正「修图后脸部变形/糊成一片」的问题——原实现用硬二值 `skin_mask` + 5×5 盒式均值，把眉毛、眼睛、鼻翼、唇线等高对比细节一起抹平；7×7 祛斑把颜色较暗的五官当作斑点提亮；美白逐通道加亮发灰。
- 参数与接口不变：`SkinBeauty` 字段范围、`validate_beauty` 文案、`preset()`、`is_identity()`、`apply_beauty(&RgbaImage, &SkinBeauty) -> RgbaImage`、`portrait::skin_mask` 均保持原样；不新增依赖、不调用 ONNX 模型（纯像素运算，保证可测试与响应速度）。
- 新算法（`src/engine/beauty.rs`）：
  1. **软皮肤蒙版**：以 `skin_mask` 的 YCbCr 阈值为基础（Y ≥ 60、Cb 77..=127、Cr 133..=173），区间外权重为 0；区间内贴近边界处线性过渡（Cb/Cr 边缘 6、Y 下边缘 10）得到 0..1 权重；再做半径 2 的盒式平滑羽化，避免硬边。
  2. **磨皮（保边）**：对亮度 Y 做双边滤波（空间半径 2，值域 σ ≈ 18，权重 `exp(−ΔY² / (2σ²))`），按 `蒙版 × smooth` 的比例混合回原值；禁止普通均值把边缘糊掉。
  3. **美白**：`Y' = Y + (255 − Y) × whiten × 0.5`，色度 Cb/Cr 按 `Y'/Y` 等比缩放（保持色相关系、避免泛灰），回写 RGB；alpha 不变。
  4. **肤色**：只改色度——`tone > 0` 时 Cr 增大、Cb 减小（暖），`tone < 0` 反向，幅值约 `tone × 6`；不改亮度。
  5. **祛斑**：局部 5×5（或 7×7）均值；仅当像素亮度低于局部均值 20 以上且不超过 60（暗斑范围，避免误伤眼睛、眉毛等大反差区域）时，按 `blemish × 权重` 向局部均值混合；蒙版权重为 0 的像素不动。
  6. **不变量**：非皮肤像素（蒙版权重为 0）逐字节不变；alpha 通道不变；输出尺寸不变；`is_identity()` 时原样返回。
- 验收性质（`tests/beauty_engine_test.rs`、`tests/session_beauty_test.rs` 已由 lead 预改为性质断言）：皮肤噪声方差显著下降、肤色边界对比保留 ≥70%、美白提亮且通道顺序不反转、暖/冷肤色使 `R−B` 增大/减小 4 以上、小暗斑被提亮而远处像素逐字节不变、非皮肤像素与 alpha 不变。

### 2.36 美体塑形（v0.2.10）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-BODY-01 | 美体参数与校验 | 新增 `BodyShape { slim_body, slim_waist, slim_legs, long_legs }`（四个参数范围 [0, 1]，默认全 0 即恒等）并挂到 `EditParams.body`；提供 `is_identity` 与 `validate_body_shape`（中文错误文案）；非有限或越界拒绝且不改状态 | P0 |
| F-BODY-02 | 身体轮廓定位 | 用内嵌人像分割 `portrait::person_mask` 求身体包围框 `BodyBounds`（阈值 0.5，记录首末覆盖像素坐标）；无人像、蒙版为空或尺寸不符时原样返回 | P0 |
| F-BODY-03 | 位移场 | 瘦身/瘦腰/瘦腿为「纵向带门控 + 横向有界衰减」的水平内收；长腿为以下摆为锚点的纵向拉伸；位移有界、光滑、逐行逐列单调（不折叠），头部（身高 10% 以内）位移恒为 0 | P0 |
| F-BODY-04 | 会话、界面与工具接入 | `EditSession::set_body` + 渲染顺序 beauty→face_shape→body→cutout + 历史标签「美体」；调整栏人像分类新增「美体」页签（4 行滑块 + 重置，`adjust-tab-body`）；MCP 新增第 20 个工具 `adjust_body`；草稿自动携带 `body` | P0 |

**参数与校验**

- `pub struct BodyShape { pub slim_body: f32, pub slim_waist: f32, pub slim_legs: f32, pub long_legs: f32 }`（derive `Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize`，`#[serde(default)]`）。
- `BodyShape::is_identity(&self) -> bool`：四个参数均为 0.0。
- `pub fn validate_body_shape(shape: &BodyShape) -> Result<(), String>`：任一参数非有限 →「美体参数必须是有限数值」；`slim_body`/`slim_waist`/`slim_legs`/`long_legs` 不在 [0, 1] →「瘦身强度/瘦腰强度/瘦腿强度/长腿强度 {v} 超出允许范围 [0, 1]」。
- `EditParams` 追加 `pub body: BodyShape`（`#[serde(default)]`，保持 `Copy`）；`restore_params` 校验 `validate_body_shape`。

**身体轮廓定位**

- `pub struct BodyBounds { pub left: f32, pub right: f32, pub top: f32, pub bottom: f32 }`（derive `Debug, Clone, Copy, PartialEq`），单位为人像蒙版对应的像素坐标（首末覆盖像素的索引）。
- `pub fn body_mask_bounds(mask: &[f32], width: u32, height: u32) -> Option<BodyBounds>`：取 `mask[i] >= PERSON_THRESHOLD (0.5)` 的像素，返回其最小/最大 x、y；无满足像素、`mask.len() != width × height`、宽或高为 0 → `None`。
- `EditSession::render` 用 `portrait::person_mask(&rendered.pixels)` 计算蒙版并传给 `apply_body_shape`；分割失败（`Err`）时跳过，不报错。

**位移场（逆映射：输出像素 `p` 采样源坐标 `p − D(p)`）**

- 归一化：`h = bottom − top`、`w = right − left`、`cx = (left + right)/2`；衰减基元 `falloff(v) = (1 − v)²`（`v < 1`，否则 0）；`smoothstep(t) = t²(3 − 2t)`（`t` 钳制到 [0, 1]）。
- 水平特征统一公式：`D.x += −(px − cx) · amount · gate_y(py) · falloff(((px − cx) / rx)²)`，`rx = R · w`。
  - 瘦身：`amount = SLIM_BODY_AMOUNT(0.10) · slim_body`、`rx = TORSO_RADIUS(0.80) · w`；`gate_y` 为平台带门控：`top + TORSO_TOP(0.18)h` 到 `top + TORSO_BOTTOM(0.52)h` 之间为 1，两端各以 `TORSO_RAMP(0.08)h` 的 smoothstep 过渡（支持区间 `0.10h–0.60h`）。
  - 瘦腰：`amount = SLIM_WAIST_AMOUNT(0.12) · slim_waist`、`rx = WAIST_RADIUS(0.70) · w`；`gate_y` 为峰值门控：`WAIST_START(0.30)h → WAIST_PEAK_START(0.37)h` 平滑上升，`0.37h–0.45h`（`WAIST_PEAK_END`）平台 1，`WAIST_PEAK_END → WAIST_END(0.54)h` 平滑下降。
  - 瘦腿：`amount = SLIM_LEG_AMOUNT(0.10) · slim_legs`、`rx = LEG_RADIUS(0.60) · w`；`gate_y`：`LEG_START(0.54)h → LEG_TOP(0.62)h` 平滑上升，平台 1 至 `LEG_BOTTOM(0.94)h`，再降至 `LEG_END(0.99)h` 为 0。
- 长腿：`D.y += −LONG_LEG_AMOUNT(0.20) · long_legs · max(0, bottom − py) · smoothstep((py − hip) / (LONG_LEG_RAMP(0.20)h))`，`hip = top + LONG_LEG_HIP(0.55)h`；`py ≤ hip` 或 `py ≥ bottom` 时该项为 0（下摆脚步锚定、髋部不动、包围框外为 0）。
- 特征隔离：`py ≤ top + 0.10h`（头部）所有分量恒为 0；瘦身/瘦腰/瘦腿不改变垂直坐标；瘦腿仅在 `0.54h` 以下生效；长腿仅改变垂直坐标且在 `0.55h` 以下生效。
- 有界与单调：任意参数组合下 `|D| ≤ 0.10 · max(w, h)`；对样例包围框（left=20、right=60、top=10、bottom=90）以 0.5 像素步长扫描主要行与列，`x − D.x` 与 `y − D.y` 严格递增（相邻采样增量 > 0.05）。
- 公开纯函数 `pub fn body_warp_displacement(px: f32, py: f32, shape: &BodyShape, bounds: &BodyBounds) -> [f32; 2]`。
- `pub fn apply_body_shape(image: &RgbaImage, shape: &BodyShape, mask: &[f32]) -> RgbaImage`：恒等、蒙版长度不符、无 bounds 或包围框过小（宽 < 1 或高 < 4）时返回 `image.clone()`；否则逐像素调用 `body_warp_displacement` 做逆映射、源坐标钳制到 `[0, w−1]`/`[0, h−1]`、RGBA 四通道双线性插值、四舍五入回 u8；输出尺寸与 alpha 语义不变。

**会话、界面与 MCP**

- `EditSession::set_body(&mut self, body: BodyShape) -> Result<(), String>`：校验失败返回 `Err` 不改状态；与当前值相同返回 `Ok(())` 不记历史；变化时 `record_change` 后写入。`render()` 顺序：… → beauty → face_shape → **body** → cutout。
- `history::describe_change` 在「脸型」之后、「抠图」之前追加：`if before.body != after.body { parts.push("美体".to_string()); }`。
- 调整栏：`AdjustTab::Body`，页签 id `adjust-tab-body`、标签「美体」；`SidebarCategory::Portrait.tabs()` 顺序 `[Cutout, Beauty, Face, Body]`；`category_for_tab(AdjustTab::Body) = SidebarCategory::Portrait`。
- 美体页签（`src/ui/body_bar.rs`）：四行滑块依次 `ValueField::BodySlim`（瘦身）/`BodyWaist`（瘦腰）/`BodyLegs`（瘦腿）/`BodyLongLegs`（长腿），元素 id 由 `control_row` 生成（`slider-body-slim`、`value-body-slim` 等，`ValueField::id()` 为 `body-slim`、`body-waist`、`body-legs`、`body-long-legs`）；最后一行 `body-reset`「重置」；值域 0–1、步进 0.05、数值文本两位小数（`0.00`）；`App::reset_body` 归零并记一条历史，状态提示「已重置美体」。
- `ValueField` 追加 4 个变体（`ALL` 末尾、顺序同上；`value_range` 均为 `(0.0, 1.0, 0.05)`；`label()` 瘦身/瘦腰/瘦腿/长腿）；`App::field_value`/`value_from_fraction`/`apply_field` 同步接入，`App::set_body` 错误前缀「美体设置失败：」。
- MCP：`TOOL_ADJUST_BODY = "adjust_body"`，`TOOL_NAMES` 20 项（追加末尾）；`AdjustBodyParams { slim_body, slim_waist, slim_legs, long_legs }` 全必填 f32；工具描述中文说明四个参数及 0–1 范围；`execute_adjust_body` 错误前缀「美体调整失败：」；`get_image_state`、`before`、`after` 的 `params` 增加 `"body": { "slim_body", "slim_waist", "slim_legs", "long_legs" }`。


### 2.37 妆容与立体、背景虚化（v0.2.11）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-MAKEUP-01 | 妆容参数与校验 | 新增 `Makeup { lipstick, blush, eyeshadow, contour, highlight }`（五个参数范围 [0, 1]，默认全 0 即恒等，预设 0.55/0.35/0.30/0.25/0.30）并挂到 `EditParams.makeup`；提供 `is_identity`、`preset` 与 `validate_makeup`（中文错误文案）；非有限或越界拒绝且不改状态 | P0 |
| F-MAKEUP-02 | 妆容叠加 | 基于人脸 5 个关键点与面部几何生成五类椭圆软蒙版（口红在嘴部、腮红在双颊、眼影在双眼上方、修容在脸侧、高光在额头/鼻梁/下巴），乘皮肤权重只在皮肤上叠色；恒等、无人脸或空列表返回 `image.clone()`；输出尺寸与 alpha 不变 | P0 |
| F-MAKEUP-03 | 背景虚化 | 新增 `BackgroundBlur { strength }`（0..1，默认 0）与 `apply_background_blur(image, blur, mask)`：按人像分割软蒙版只虚化背景、人像区域保持逐字节不变；半径为 `0.02 × max(w, h) × strength` 四舍五入并封顶 24；alpha 不变 | P0 |
| F-MAKEUP-04 | 会话、界面与工具接入 | `EditSession::set_makeup`/`set_background_blur`；渲染顺序 `beauty → makeup → face_shape → body → background_blur → cutout`；历史标签「妆容」「背景虚化」；人像分类新增「妆容」「虚化」页签；MCP 新增第 21、22 个工具 `adjust_makeup`、`adjust_background_blur`；草稿自动携带两字段 | P0 |

**妆容参数与校验**

- `pub struct Makeup { pub lipstick: f32, pub blush: f32, pub eyeshadow: f32, pub contour: f32, pub highlight: f32 }`（derive `Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize`，`#[serde(default)]`）。
- `Makeup::is_identity(&self) -> bool`：五个参数均为 0.0。
- `Makeup::preset() -> Self`：`lipstick: 0.55, blush: 0.35, eyeshadow: 0.30, contour: 0.25, highlight: 0.30`。
- `pub fn validate_makeup(makeup: &Makeup) -> Result<(), String>`：任一参数非有限 →「妆容参数必须是有限数值」；越界 →「口红强度/腮红强度/眼影强度/修容强度/高光强度 {v} 超出允许范围 [0, 1]」。

**妆容叠加（`apply_makeup(image, makeup, faces)`）**

- 关键点：`e0 = landmarks[0]`（右眼）、`e1 = landmarks[1]`（左眼）、`nose = landmarks[2]`（鼻尖）、`m0 = landmarks[3]`、`m1 = landmarks[4]`（左右嘴角）；眼距 `d = |e1 − e0|`；嘴角宽 `mw = |m1 − m0|`；脸框 `w = face.width`、`h = face.height`。
- 椭圆权重：`falloff(v) = (1 − v)²`（`v < 1`，否则 0），`v = ((px−cx)/rx)² + ((py−cy)/ry)²`。
- 五类区域：
  - 口红：中心为两嘴角中点 `(m0 + m1)/2`，`rx = 0.62·mw`、`ry = 0.36·mw`。
  - 腮红：左右各一椭圆，中心 `(e0.x − 0.10d, e0.y + 0.90d)` 与 `(e1.x + 0.10d, e1.y + 0.90d)`，`rx = 0.42d`、`ry = 0.30d`。
  - 眼影：左右眼各一椭圆，中心 `(e.x, e.y − 0.16d)`，`rx = 0.36d`、`ry = 0.20d`。
  - 修容：左右脸侧各一椭圆，中心 `(face.x + 0.05w, y_cheek)` 与 `(face.x + 0.95w, y_cheek)`，`y_cheek = (nose.y + mouth_y)/2`（`mouth_y = (m0.y + m1.y)/2`），`rx = 0.12w`、`ry = 0.28h`。
  - 高光：三个椭圆——额头 `(face.x + 0.5w, face.y + 0.20h)`（`rx = 0.18w`、`ry = 0.10h`）、鼻梁 `(nose.x, (e0.y + nose.y)/2)`（`rx = 0.06w`、`ry = 0.12h`）、下巴 `(face.x + 0.5w, face.y + 0.96h)`（`rx = 0.12w`、`ry = 0.06h`）。
- 权重：同一特征多椭圆取最大权重；多张脸累加后钳制到 [0, 1]；再乘 `beauty::soft_skin_weight(r, g, b)`（非皮肤为 0，故背景/牙齿/灰色像素不被染）。
- 叠色顺序与公式（`w` 为最终权重、`s` 为该参数强度）：
  - 口红：向目标色 `[196, 44, 68]` 混合，系数 `0.65`；腮红：向 `[236, 140, 150]` 混合，系数 `0.45`；眼影：向 `[140, 100, 120]` 混合，系数 `0.45`；均为 `out = src + (target − src) · w · s · 系数`。
  - 修容：压暗 `out = src · (1 − w · s · 0.30)`。
  - 高光：提亮 `out = src + (255 − src) · w · s · 0.35`。
- 逐通道四舍五入并钳制到 [0, 255]，alpha 保持源值；恒等、无人脸、空图像返回 `image.clone()`。
- 公开纯函数 `pub fn apply_makeup(image: &RgbaImage, makeup: &Makeup, faces: &[Face]) -> RgbaImage`。

**背景虚化参数与算法**

- `pub struct BackgroundBlur { pub strength: f32 }`（derive `Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize`，`#[serde(default)]`）；`is_identity()`（`strength == 0.0`）。
- `pub fn validate_background_blur(blur: &BackgroundBlur) -> Result<(), String>`：非有限 →「背景虚化参数必须是有限数值」；不在 [0, 1] →「虚化强度 {v} 超出允许范围 [0, 1]」。
- 公开常量：`MAX_BLUR_STRENGTH: f32 = 1.0`、`MAX_BLUR_RADIUS: u32 = 24`、`BLUR_RADIUS_SCALE: f32 = 0.02`。
- `pub fn blur_radius(width: u32, height: u32, strength: f32) -> u32`：`strength` 非有限或 ≤ 0、宽或高为 0 → 0；否则 `strength.clamp(0.0, 1.0) → ((width.max(height) as f32) * BLUR_RADIUS_SCALE * s).round() as u32` 并钳制到 `0..=MAX_BLUR_RADIUS`。例：100×100 强度 1 → 2；1000×1000 强度 1 → 20；1000×1000 强度 0.5 → 10；4000×4000 强度 1 → 24（封顶）；16×16 强度 1 → 0。
- `pub fn apply_background_blur(image: &RgbaImage, blur: &BackgroundBlur, mask: &[f32]) -> RgbaImage`：恒等、蒙版长度不符、蒙版或图像为空、半径 0 → `image.clone()`；否则对整图 RGB 做可分离盒式模糊（先水平后垂直，窗口 `[x−r, x+r]` 越界按边缘截断，滑动窗口均值），再按软蒙版合成 `out = src · m + blurred · (1 − m)`（`m = mask[i].clamp(0.0, 1.0)`），四舍五入钳制；alpha 保持源值；人像（`m = 1`）逐字节不变。
- `EditSession::render` 用 `portrait::person_mask(&rendered.pixels)` 计算蒙版；分割失败时跳过，不报错。

**会话、界面与 MCP**

- `EditParams` 追加 `pub makeup: Makeup` 与 `pub background_blur: BackgroundBlur`（`#[serde(default)]`，保持 `Copy`）；`restore_params` 校验 `validate_makeup` 与 `validate_background_blur`。
- `EditSession::set_makeup(&mut self, makeup: Makeup) -> Result<(), String>`、`EditSession::set_background_blur(&mut self, blur: BackgroundBlur) -> Result<(), String>`：validate → 同值返回 `Ok(())` → `record_change` 后写入。
- `render()` 顺序：… → detail → beauty → **makeup** → **face_shape** → body → **background_blur** → cutout；makeup 与 face_shape 共用一次 `detect_faces(&rendered.pixels)`（`!makeup.is_identity() || !face_shape.is_identity()` 时检测；`Ok` 且非空才依次应用 makeup、face_shape；失败或空列表跳过）。
- `history::describe_change` 在「美体」之后、「抠图」之前追加：`if before.makeup != after.makeup { parts.push("妆容"); }`、`if before.background_blur != after.background_blur { parts.push("背景虚化"); }`。
- 调整栏：`AdjustTab::Makeup`（页签 id `adjust-tab-makeup`、标签「妆容」）与 `AdjustTab::BackgroundBlur`（`adjust-tab-background-blur`、标签「虚化」）；`SidebarCategory::Portrait.tabs()` 顺序 `[Cutout, Beauty, Face, Body, Makeup, BackgroundBlur]`；`category_for_tab` 均归 `SidebarCategory::Portrait`。
- 妆容页签（`src/ui/makeup_bar.rs`）：五行滑块 `ValueField::MakeupLipstick`（口红）/`MakeupBlush`（腮红）/`MakeupEyeshadow`（眼影）/`MakeupContour`（修容）/`MakeupHighlight`（高光），元素 id 由 `control_row` 生成（`makeup-lipstick`、`makeup-blush`、`makeup-eyeshadow`、`makeup-contour`、`makeup-highlight`）；最后一行 `makeup-preset`「一键妆容」（`App::apply_makeup_preset`）与 `makeup-reset`「重置」（`App::reset_makeup`）；值域 0–1、步进 0.05、两位小数；`App::set_makeup` 错误前缀「妆容设置失败：」；套用预设与重置状态提示「已套用一键妆容」「已重置妆容」。
- 虚化页签（`src/ui/background_blur_bar.rs`）：一行滑块 `ValueField::BackgroundBlur`（虚化，id `background-blur`）；最后一行 `blur-reset`「重置」（`App::reset_background_blur`）；值域 0–1、步进 0.05；`App::set_background_blur` 错误前缀「背景虚化设置失败：」；重置状态提示「已重置背景虚化」。
- `ValueField` 追加 6 个变体（`ALL` 末尾按上述顺序；`value_range` 均为 `(0.0, 1.0, 0.05)`）；`App::field_value`/`value_from_fraction`/`apply_field` 同步接入。
- MCP：`TOOL_ADJUST_MAKEUP = "adjust_makeup"`、`TOOL_ADJUST_BACKGROUND_BLUR = "adjust_background_blur"`；`TOOL_NAMES` 22 项（追加末尾）；`AdjustMakeupParams { lipstick, blush, eyeshadow, contour, highlight }`（全必填 f32）、`AdjustBackgroundBlurParams { strength }`（必填 f32）；工具描述中文说明各参数与 0–1 范围；`execute_adjust_makeup` 错误前缀「妆容调整失败：」、`execute_adjust_background_blur` 错误前缀「背景虚化调整失败：」；`params`（`get_image_state`、`before`、`after`）增加 `"makeup": { lipstick, blush, eyeshadow, contour, highlight }` 与 `"background_blur": { strength }`。


### 2.38 美颜配方与一键套用（v0.2.12）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-RECIPE-01 | 配方模型 | 新增 `RecipeId`（5 个内置配方：自然/精致/甜美/立体/影棚）与 `Recipe { beauty, face_shape, body, makeup, background_blur }`；每个配方给出一组人像参数的绝对取值（全部落在 [0, 1]、步进 0.05）；提供 `id`/`label`/`from_id`/`recipe`/`is_identity`/`validate` | P0 |
| F-RECIPE-02 | 一键套用 | `EditSession::apply_recipe(&Recipe)` 校验后一次性写入五项人像参数（美颜、脸型、美体、妆容、背景虚化）并记一条历史（标签由 `describe_change` 生成）；相同配方重复套用不记历史；其余参数（曝光、裁剪、旋转、色调、色阶、曲线、滤镜、区域、细节、抠图、擦除）不受影响 | P0 |
| F-RECIPE-03 | 配方页签与重置 | 人像分类新增「配方」页签：5 个全宽配方按钮（`recipe-natural`/`recipe-refined`/`recipe-sweet`/`recipe-contour`/`recipe-studio`）+「重置人像」按钮（`recipe-reset`，把五项人像参数恢复默认）；状态提示「已套用配方：{名称}」「已重置人像」；错误前缀「配方设置失败：」 | P0 |
| F-RECIPE-04 | 配方 MCP 工具 | 新增第 23 个工具 `apply_recipe`（参数 `recipe` 为配方标识字符串：natural/refined/sweet/contour/studio）；成功返回 `recipe: { id, label }` 与 `before`/`after` 参数快照；未知配方返回「未知配方：{recipe}（可选 natural、refined、sweet、contour、studio）」 | P0 |

**配方模型（`src/engine/recipe.rs`）**

- `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum RecipeId { Natural, Refined, Sweet, Contour, Studio }`。
- `RecipeId::ALL: &'static [RecipeId]`，顺序 `[Natural, Refined, Sweet, Contour, Studio]`。
- `id(self) -> &'static str`：`natural` / `refined` / `sweet` / `contour` / `studio`；`label(self) -> &'static str`：`自然` / `精致` / `甜美` / `立体` / `影棚`；`from_id(id: &str) -> Option<RecipeId>`（未知返回 `None`）；`recipe(self) -> Recipe`。
- `#[derive(Debug, Clone, Copy, PartialEq, Default)] pub struct Recipe { pub beauty: SkinBeauty, pub face_shape: FaceShape, pub body: BodyShape, pub makeup: Makeup, pub background_blur: BackgroundBlur }`；`Recipe::is_identity(&self) -> bool`（五项均为默认/恒等）；`Recipe::validate(&self) -> Result<(), String>` 依次调用 `validate_beauty`、`validate_face_shape`、`validate_body_shape`、`validate_makeup`、`validate_background_blur`，首个错误原样返回。
- 内置配方参数（均为绝对参数，字段顺序同各自结构体）：

| 标识 | 名称 | 美颜（磨皮/美白/肤色/祛斑） | 脸型（瘦脸/大眼/瘦鼻/下巴） | 美体（瘦身/瘦腰/瘦腿/长腿） | 妆容（口红/腮红/眼影/修容/高光） | 虚化 |
|---|---|---|---|---|---|---|
| natural | 自然 | 0.30 / 0.15 / 0.05 / 0.20 | 0.20 / 0.15 / 0.10 / 0.00 | 0.15 / 0.15 / 0.10 / 0.05 | 0.20 / 0.15 / 0.10 / 0.10 / 0.10 | 0.15 |
| refined | 精致 | 0.50 / 0.30 / 0.10 / 0.40 | 0.35 / 0.30 / 0.20 / 0.10 | 0.25 / 0.30 / 0.20 / 0.15 | 0.40 / 0.30 / 0.25 / 0.25 / 0.25 | 0.35 |
| sweet | 甜美 | 0.45 / 0.40 / 0.20 / 0.30 | 0.25 / 0.35 / 0.15 / 0.05 | 0.20 / 0.25 / 0.15 / 0.10 | 0.55 / 0.50 / 0.20 / 0.05 / 0.20 | 0.40 |
| contour | 立体 | 0.30 / 0.15 / 0.00 / 0.15 | 0.40 / 0.10 / 0.30 / 0.10 | 0.25 / 0.20 / 0.15 / 0.10 | 0.25 / 0.20 / 0.30 / 0.50 / 0.45 | 0.25 |
| studio | 影棚 | 0.60 / 0.35 / 0.05 / 0.50 | 0.30 / 0.20 / 0.15 / 0.00 | 0.20 / 0.25 / 0.20 / 0.10 | 0.35 / 0.25 / 0.35 / 0.40 / 0.35 | 0.60 |

**会话一键套用**

- `EditSession::apply_recipe(&mut self, recipe: &Recipe) -> Result<(), String>`：先 `recipe.validate()`（失败返回 `Err` 且不改任何状态）；若五项参数与当前 `self.params` 对应字段完全一致则返回 `Ok(())` 且不记历史；否则 `before = self.params`，写入 `beauty`/`face_shape`/`body`/`makeup`/`background_blur` 五项后 `record_change(before)`，返回 `Ok(())`。
- 只改上述五项人像参数；其余字段保持原值。渲染顺序不变（… → beauty → makeup → face_shape → body → background_blur → cutout）；历史标签由 `describe_change` 生成（变化项按固定顺序「美颜、脸型、美体、妆容、背景虚化」组合）；撤销/重做、草稿自动保存、对话撤回检查点自动覆盖。

**界面**

- 人像分类页签顺序：抠图 → 美颜 → 脸型 → 美体 → 妆容 → 虚化 → 配方；`AdjustTab::Recipe`（页签 id `adjust-tab-recipe`、标签「配方」），`category_for_tab` 归 `SidebarCategory::Portrait`。
- `src/ui/recipe_bar.rs` 公开：`recipe_button_id(recipe: RecipeId) -> String`（`recipe-{id}`）；`RECIPE_RESET_ID = "recipe-reset"`；`RECIPE_BUTTON_WIDTH = PANEL_INNER_WIDTH`（316）；`RECIPE_PANEL_ROWS = RecipeId::ALL.len() + 1`（6）；`recipe_panel_height() -> f32`（`panel_height(RECIPE_PANEL_ROWS)` = 232）；`render(palette: &'static Theme, cx: &mut Context<App>) -> impl IntoElement + use<>`。
- `render` 结构：单列（`flex flex_col flex_shrink_0 w_full gap(ROW_GAP)`），依次 5 行 `button_row().child(panel_button_selectable(recipe_button_id(id), id.label(), false, Some(RECIPE_BUTTON_WIDTH), palette, cx, move |this, cx| this.apply_recipe(id, cx)))`，最后一行 `button_row().child(panel_button(RECIPE_RESET_ID, "重置人像", palette, cx, App::reset_portrait))`。
- `App::apply_recipe(&mut self, recipe: RecipeId, cx: &mut Context<Self>)`：无会话直接返回；`session.apply_recipe(&recipe.recipe())`；`Ok(())` 且参数确有变化才重渲染并写回 image + `document_revision` + `autosave_draft()`；无论是否有变化都显示状态「已套用配方：{label}」；`Err(error)` 显示「配方设置失败：{error}」。
- `App::reset_portrait(&mut self, cx: &mut Context<Self>)`：套用 `Recipe::default()`；成功显示「已重置人像」，失败显示「配方设置失败：{error}」。
- `adjust_bar::render_panel` 的 `AdjustTab::Recipe` 分支调用 `recipe_bar::render(palette, cx)`（不使用 `params`、`row`）。

**MCP**

- `pub const TOOL_APPLY_RECIPE: &str = "apply_recipe";`；`TOOL_NAMES: [&str; 23]`，`apply_recipe` 排末位。
- `#[derive(Debug, Clone, Deserialize, JsonSchema)] pub struct ApplyRecipeParams { pub recipe: String }`（必填，文档注释：配方标识：natural（自然）、refined（精致）、sweet（甜美）、contour（立体）、studio（影棚））；`tool_definitions()` 末尾追加该工具，描述含「配方」「美颜、脸型、美体、妆容与背景虚化」「natural/refined/sweet/contour/studio」。
- `execute_apply_recipe`：`parse_params::<ApplyRecipeParams>` → 无会话返回 `NO_IMAGE_ERROR` → `RecipeId::from_id(&params.recipe)` 失败返回 `error_result(format!("未知配方：{}（可选 natural、refined、sweet、contour、studio）", params.recipe))` → `before = params_json(...)` → `edit_session.apply_recipe(&id.recipe())` 失败返回 `error_result(format!("配方应用失败：{error}"))` → `after = params_json(...)` → 返回 `{"ok": true, "recipe": {"id": ..., "label": ...}, "before": ..., "after": ...}`。

### 2.39 预览体验打磨（v0.2.13）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-VIEW-01 | 状态栏中文化与缩放控件 | 状态栏全部文案中文化；有图时右侧依次提供「原图」对比切换、缩小、缩放百分比、放大、适应窗口、1:1 与尺寸信息；无图时显示「未打开图片」与「缩放 —」 | P0 |
| F-VIEW-02 | 缩放操作与快捷键 | 以视口中心为锚点步进缩放（每级 1.25 倍，范围 0.01–32 倍）；「适应窗口」与「100% 实际大小」；全局快捷键 Ctrl+= / Ctrl+- / Ctrl+0 / Ctrl+1（macOS 同步 Cmd 键） | P0 |
| F-VIEW-03 | 原图对比 | 状态栏「原图」按钮切换显示编辑前的原图（画布左上角显示「原图」角标），再点返回；对比期间隐藏裁剪/擦除/区域选区；打开图片或打开草稿时自动退出对比 | P1 |
| F-VIEW-04 | 拖放打开图片 | 把图片文件拖进窗口即打开首个受支持的图片；不支持的文件在状态栏提示；同时把文件对话框失败与打开图片失败文案中文化 | P1 |

**状态栏（F-VIEW-01）**

- `src/ui/status_bar.rs` 公开常量：`STATUS_BAR_HEIGHT: f32 = 24.0`、`COMPARE_BUTTON_ID = "status-compare"`、`ZOOM_OUT_BUTTON_ID = "status-zoom-out"`、`ZOOM_IN_BUTTON_ID = "status-zoom-in"`、`ZOOM_FIT_BUTTON_ID = "status-zoom-fit"`、`ZOOM_ACTUAL_BUTTON_ID = "status-zoom-actual"`、`ZOOM_LABEL_ID = "status-zoom-label"`。
- 公开纯函数：
  - `pub fn zoom_text(zoom: f32) -> String`：非有限值返回「缩放 —」；否则 `缩放 {:.0}%`（`zoom` 为比例，如 `1.0` → 「缩放 100%」、`0.25` → 「缩放 25%」）；
  - `pub fn image_size_text(width: u32, height: u32) -> String`：`{width} × {height} 像素`；
  - `pub fn compare_tooltip(active: bool) -> &'static str`：未激活「对比原图」，激活「退出原图对比」。
- 渲染签名改为：`pub fn render(document: Option<&ImageDocument>, zoom: f32, error: Option<&str>, compare_active: bool, palette: &'static Theme, cx: &mut Context<App>) -> impl IntoElement`。
- 左侧：错误（危险色）> 图片路径（无路径时用文件名）> 「未打开图片」。
- 右侧（有文档时，从左到右）：`原图`（`status-compare`，激活时文字 `accent`、背景 `accent` 18% 不透明度，tooltip 用 `compare_tooltip(active)`）、`−`（`status-zoom-out`，tooltip「缩小 (Ctrl+-)」）、缩放文本（`status-zoom-label`，`zoom_text(zoom)`）、`+`（`status-zoom-in`，tooltip「放大 (Ctrl+=)」）、`适应`（`status-zoom-fit`，tooltip「适应窗口 (Ctrl+0)」）、`1:1`（`status-zoom-actual`，tooltip「实际大小 (Ctrl+1)」）、尺寸文本（`image_size_text(w, h)`）。
- 无文档时右侧只显示 `zoom_text(f32::NAN)`（即「缩放 —」），不显示任何按钮。
- 小按钮样式：高 20、水平内边距 8、圆角、`text_xs`、`text_muted`、hover 背景 `surface` 且文字 `text`；tooltip 一律经 `build_tooltip`，快捷键文本经 `tooltip_text` / `SHORTCUT_ZOOM_*`。
- 按钮回调为 `App` 方法：`toggle_compare_original`、`zoom_out`、`zoom_in`、`zoom_fit`、`zoom_actual`。

**缩放操作与快捷键（F-VIEW-02）**

- `src/ui/preview.rs`：新增 `pub const ZOOM_STEP: f32 = 1.25`；`MIN_ZOOM = 0.01`、`MAX_ZOOM = 32.0` 不变。`PreviewState` 新增：
  - `pub fn zoom_in(&mut self, image_size: (u32, u32))`：以视口中心放大 `ZOOM_STEP`；
  - `pub fn zoom_out(&mut self, image_size: (u32, u32))`：以视口中心缩小 `1.0 / ZOOM_STEP`；
  - `pub fn fit_window(&mut self)`：等价 `reset_view()`（`fit_to_window = true`、平移与拖拽状态归零）；
  - `pub fn actual_size(&mut self)`：`zoom = 1.0`、`fit_to_window = false`、平移与拖拽状态归零（100% 实际大小）；
  - `pub fn set_viewport_bounds(&mut self, bounds: Bounds<Pixels>)`：写入视口 bounds（测试与初始化用；渲染时仍由 `viewport_probe` 每帧覆盖）。
- 以视口中心缩放的语义：`cursor = viewport.center()` 后调用既有 `zoom_at`，画面中心点不动（`pan` 按倍率缩放再由 `clamp_pan` 约束）。
- `src/ui/tooltip.rs` 新增常量：`SHORTCUT_ZOOM_IN = "Ctrl+="`、`SHORTCUT_ZOOM_OUT = "Ctrl+-"`、`SHORTCUT_ZOOM_FIT = "Ctrl+0"`、`SHORTCUT_ZOOM_ACTUAL = "Ctrl+1"`。
- `src/app.rs`：`actions!(rustps, [OpenImage, SaveImage, Undo, Redo, ZoomIn, ZoomOut, ZoomFit, ZoomActual]);`；新增方法 `zoom_in`/`zoom_out`/`zoom_fit`/`zoom_actual`（分别调用 `preview.zoom_in(size)` / `preview.zoom_out(size)` / `preview.fit_window()` / `preview.actual_size()` 并 `cx.notify()`；`zoom_in`/`zoom_out` 需要图片尺寸，无图时直接返回；`zoom_fit`/`zoom_actual` 只重置预览状态，不依赖是否已打开图片）；根元素挂四个 `.on_action(cx.listener(...))`（`on_zoom_in` 等，签名 `fn on_zoom_in(&mut self, _: &ZoomIn, _window: &mut Window, cx: &mut Context<Self>)`）。
- `src/main.rs` 新增全局绑定（context 为 `None`）：`ctrl-=`、`cmd-=`、`ctrl-+`、`cmd-+` → `ZoomIn`；`ctrl--`、`cmd--` → `ZoomOut`；`ctrl-0`、`cmd-0` → `ZoomFit`；`ctrl-1`、`cmd-1` → `ZoomActual`。

**原图对比（F-VIEW-03）**

- `App` 新增字段 `compare_original: bool`（`App::new` 初始 `false`）；`pub(crate) fn toggle_compare_original(&mut self, cx: &mut Context<Self>)`：`if self.has_session() { self.compare_original = !self.compare_original; cx.notify(); }`，无会话不动。
- 渲染：
  - 窗口标题与「是否有图」仍按编辑后的文档（`document`）；
  - 显示用文档 `display`：`compare_original` 为真且存在会话时取 `session.original()`，否则取编辑后文档；该引用需以守卫形式持有（先锁 `image` 再锁 `session`，整段渲染期间不释放，且渲染内不得再嵌套加锁）；
  - 纹理缓存 `PreviewTexture` 与指纹元组新增 `compare: bool`（`self.compare_original`），切换对比必须触发纹理重建；
  - `zoom` 按显示文档尺寸计算；
  - 画布在对比状态不绘制裁剪/擦除/区域选区叠加；左上角（`absolute top 12 left 12`）绘制角标（id `preview-compare-badge`，文案 `COMPARE_BADGE_TEXT = "原图"`，`panel` 背景、边框、`text_xs`）；
  - 状态栏以 `display`、`zoom`、`compare_active = self.compare_original` 渲染；
  - `finish_open` 与 `open_draft` 成功后把 `compare_original` 复位为 `false`。
- `src/ui/preview.rs` 公开常量：`COMPARE_BADGE_ID = "preview-compare-badge"`、`COMPARE_BADGE_TEXT = "原图"`。

**拖放打开图片（F-VIEW-04）**

- `src/app.rs` 公开纯函数：
  - `pub fn is_image_path(path: &Path) -> bool`：扩展名小写后属于 `png/jpg/jpeg/bmp/gif/hdr/ico/pnm/qoi/tif/tiff/webp`；
  - `pub fn first_image_path(paths: &[PathBuf]) -> Option<&Path>`：返回首个满足 `is_image_path` 的路径。
- 根元素挂 `.on_drop::<ExternalPaths>(cx.listener(Self::on_external_paths_drop))`：handler 取 `first_image_path(paths.paths())`；`None` → `status_message = Some("拖入的文件不是支持的图片格式".to_string())` 并 `cx.notify()`；`Some(path)` → 用该路径走打开流程。
- 新增 `pub(crate) fn open_image_from_path(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>)`：在 `cx.spawn_in` 中后台执行 `ImageDocument::open(&path)` 并调用 `finish_open`；`open_file_dialog` 选择路径后复用同一函数。
- 打开失败文案中文化：对话框失败「打开文件对话框失败：{error:#}」；打开图片失败「打开图片失败：{error:#}」。
- 拖入多个文件时只打开第一个受支持的图片。

**不变项**：缩放范围 `[0.01, 32]`、滚轮缩放（以鼠标为锚点）与拖拽平移行为不变；`PreviewState` 原有公开方法签名不变；状态栏高度 24；不新增依赖、不新增 MCP 工具（仍 23 个）、不新增引擎参数与历史标签。

### 2.40 批量处理（v0.2.14）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-BATCH-01 | 批量套用编辑参数 | 把一个目录里的受支持图片依次套用同一套编辑参数，渲染后保存到输出目录 | P0 |
| F-BATCH-02 | 参数来源 | 参数来源可选「当前编辑参数」或 5 个内置配方之一 | P0 |
| F-BATCH-03 | 批量对话框 | 标题栏「批量处理」入口；选择输入/输出目录、文件名后缀、进度显示、取消、结果汇总与失败明细 | P1 |

**批量引擎（`src/batch.rs`，纯函数、无 GPUI 依赖）**

- 常量：`DEFAULT_SUFFIX: &str = "_edited"`、`MAX_SUFFIX_CHARS: usize = 32`。
- `pub enum BatchSource { Current, Recipe(RecipeId) }`（derive `Debug, Clone, Copy, PartialEq, Eq`）：
  - `pub fn id(self) -> String`：`Current` → `"current"`，`Recipe(id)` → `"recipe-{id.id()}"`（如 `recipe-natural`）；
  - `pub fn label(self) -> String`：`Current` → `"当前编辑参数"`，`Recipe(id)` → `format!("配方：{}", id.label())`；
  - `pub fn params(self, current: EditParams) -> EditParams`：`Current` 返回 `current`；`Recipe(id)` 返回该配方五项人像参数（`beauty`/`face_shape`/`body`/`makeup`/`background_blur`）加 `..EditParams::default()`。
- `pub fn normalize_suffix(input: &str) -> String`：去首尾空白；控制字符与 `/ \ : * ? " < > |` 替换为 `_`；去尾部 `.` 与空格；截断到 32 个字符；结果为空时回落 `DEFAULT_SUFFIX`。
- `pub fn output_file_name(input: &Path, suffix: &str) -> String`：`{stem}{规范化后缀}.{ext}`；无扩展名用 `png`；取不到文件名主干用 `image`；后缀一律经 `normalize_suffix`。
- `pub fn collect_batch_inputs(dir: &Path) -> Vec<PathBuf>`：非递归读取 `dir`；只保留普通文件且 `crate::app::is_image_path` 为真的路径；按文件名（小写）升序排序；目录不存在或不可读返回空列表。
- `pub struct BatchItemResult { pub input: PathBuf, pub output: Option<PathBuf>, pub ok: bool, pub error: Option<String> }`（derive `Debug, Clone, PartialEq`）。
- `pub struct BatchReport { pub total: usize, pub items: Vec<BatchItemResult>, pub canceled: bool, pub error: Option<String> }`（derive `Debug, Clone, PartialEq, Default`），方法 `pub fn succeeded(&self) -> usize`（`items` 中 `ok` 的数量）、`pub fn failed(&self) -> usize`（`!ok` 的数量）。
- `pub fn run_batch<F, C>(inputs: &[PathBuf], output_dir: &Path, suffix: &str, params: &EditParams, on_progress: F, should_cancel: C) -> BatchReport`，`F: FnMut(usize, usize)`、`C: Fn() -> bool`：
  - `report.total = inputs.len()`；
  - 先 `fs::create_dir_all(output_dir)`，失败时 `report.error = Some(format!("无法创建输出目录：{error}"))` 并直接返回（`items` 为空）；
  - 每张开始前检查 `should_cancel()`，为真则 `report.canceled = true` 并中断循环；
  - 逐张处理：`ImageDocument::open(input)`（失败文案 `打开失败：{error}`）→ `EditSession::new(document)` → `session.restore_params(*params)`（失败文案 `参数不适用：{error}`）→ `let rendered = session.render()` → `save_rgba(&rendered.pixels, &output)`（错误原样透传）；
  - 成功项 `ok = true`、`output = Some(输出路径)`、`error = None`；失败项 `ok = false`、`output = None`、`error = Some(...)`；
  - 每处理完一张调用 `on_progress(已完成张数, inputs.len())`；
  - 取消后剩余图片不再处理；`report.items.len()` 反映实际处理张数。
- 本版不新增 MCP 工具；不改动 `EditSession`、`EditParams` 与引擎算法。

**批量对话框（`src/ui/batch_ui.rs` + `src/app.rs` + `src/ui/title_bar.rs`）**

- 标题栏新增图标按钮 `titlebar-batch`（tooltip「批量处理」，位于 `titlebar-drafts` 之后、保存按钮之前），点击切换批量对话框。
- `src/ui/batch_ui.rs` 公开常量：`BATCH_DIALOG_WIDTH: f32 = 520.0`、`BATCH_DIALOG_MAX_HEIGHT: f32 = 560.0`、`BATCH_SUFFIX_PLACEHOLDER: &str = "_edited"`；id 常量 `BATCH_OVERLAY_ID = "batch-overlay"`、`BATCH_DIALOG_ID = "batch-dialog"`、`BATCH_INPUT_DIR_ID = "batch-input-dir"`、`BATCH_PICK_INPUT_ID = "batch-pick-input"`、`BATCH_OUTPUT_DIR_ID = "batch-output-dir"`、`BATCH_PICK_OUTPUT_ID = "batch-pick-output"`、`BATCH_SUFFIX_INPUT_ID = "batch-suffix-input"`、`BATCH_START_ID = "batch-start"`、`BATCH_CANCEL_ID = "batch-cancel"`、`BATCH_CLOSE_ID = "batch-close"`、`BATCH_PROGRESS_ID = "batch-progress"`、`BATCH_RESULT_ID = "batch-result"`。
- 公开纯函数：
  - `pub fn source_button_id(source: BatchSource) -> String`：`format!("batch-source-{}", source.id())`；
  - `pub fn progress_text(done: usize, total: usize) -> String`：`format!("已处理 {done} / {total}")`；
  - `pub fn report_text(report: &BatchReport) -> String`：`error` 为 `Some` 时原样返回；`canceled` 时 `已取消：成功 {s} 张，失败 {f} 张`；否则 `完成：成功 {s} 张，失败 {f} 张`；
  - `pub fn dir_text(dir: Option<&Path>) -> String`：`None` → `"未选择"`；`Some` → 路径显示（`to_string_lossy`）。
- `pub fn render(input_dir: Option<&Path>, output_dir: Option<&Path>, source: BatchSource, suffix_input: &Entity<TextInput>, running: bool, progress: (usize, usize), report: Option<&BatchReport>, palette: &'static Theme, cx: &mut Context<App>) -> impl IntoElement + use<>`：
  - 遮罩 `batch-overlay`（全窗口、`occlude`、点击关闭，处理中不关闭）；对话框 `batch-dialog`（宽 520、最大高 560、`panel` 背景、`border_1`、`rounded_lg`、纵向排列，点击不穿透）；
  - 标题行「批量处理」+ 关闭按钮 `batch-close`；
  - 「输入目录」：路径文本 `batch-input-dir`（`dir_text`）+ 按钮 `batch-pick-input`「选择…」；
  - 「输出目录」：路径文本 `batch-output-dir` + 按钮 `batch-pick-output`；
  - 「参数来源」：按钮 `batch-source-current`「当前编辑参数」与 5 个配方按钮（`source_button_id`），选中态文字 `accent` 且背景 `accent` 18% 不透明度；
  - 「文件名后缀」：输入框 `batch-suffix-input`（`suffix_input` 实体）+ 说明「输出文件名 = 原文件名 + 后缀，例如 IMG_0001_edited.jpg」；
  - 运行中显示进度 `batch-progress`（`progress_text`）与「取消」按钮 `batch-cancel`；否则显示「开始处理」按钮 `batch-start`，以及有结果时的 `batch-result`（`report_text`）与失败明细（最多 3 条 `文件名：错误`，`text_xs`）。
- `App` 新增字段：`batch_open: bool`、`batch_input_dir: Option<PathBuf>`、`batch_output_dir: Option<PathBuf>`、`batch_source: BatchSource`、`batch_suffix_input: Entity<TextInput>`（id `batch-suffix-input`，初始值 `"_edited"`）、`batch_running: bool`、`batch_progress: (usize, usize)`、`batch_report: Option<BatchReport>`、`batch_cancel_flag: Arc<AtomicBool>`。
- `App` 新增方法：`toggle_batch`、`close_batch`、`pick_batch_input_dir`、`pick_batch_output_dir`、`set_batch_source`、`start_batch`、`finish_batch`、`cancel_batch`。
- 输入目录选定后，若输出目录尚未选择，默认设为 `<输入目录>/edited`。
- `start_batch` 前置校验与状态栏提示：「请先选择输入目录」「输入目录中没有可处理的图片」「请先选择输出目录」「当前没有打开的图片，无法使用当前编辑参数」。
- 后台执行：`cx.spawn_in` 中 `background_executor().spawn` 运行 `run_batch`，通过 channel 回传 `Progress(done, total)` 与 `Done(report)`；前台每 50ms 轮询并更新进度；完成时 `batch_running = false`、`batch_report = Some(report)`、状态栏显示 `report_text`。
- 取消：点击「取消」置 `batch_cancel_flag`，后台在下一张图片开始前停止，结束后报告 `canceled = true` 并显示「已取消：…」。
- 打开设置时关闭批量面板；打开批量面板时关闭设置、草稿与模型菜单；Escape 关闭批量面板（处理中忽略）。

**测试契约**

- 新增 `tests/batch_test.rs` 10 个：`batch_normalize_suffix_handles_empty_and_invalid`、`batch_output_file_name_preserves_extension`、`batch_collect_inputs_filters_and_sorts`、`batch_collect_inputs_missing_dir_is_empty`、`batch_run_applies_params_to_all_images`、`batch_run_collects_item_errors`、`batch_run_reports_invalid_params_per_item`、`batch_run_stops_when_canceled`、`batch_run_output_dir_creation_failure_reports_error`、`batch_source_resolves_current_and_recipe_params`。
- 新增 `tests/ui_batch_test.rs` 6 个：`batch_ui_ids_match_design`、`batch_progress_text_formats_counts`、`batch_report_text_formats_summary`、`batch_dir_text_shows_path_or_placeholder`、`batch_dialog_constants_match_design`、`batch_suffix_placeholder_matches_default`。
- 既有测试零改动；测试基线 706 → 722。

### 2.41 人像修复：妆容定位、美白蒙版、五官力度与下巴变形（v0.2.15）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-FIX-01 | 口红定位 | 口红椭圆优先按嘴部区域实际唇色（Cr 偏高像素）加权拟合中心与半径；无明显唇色时回退几何椭圆 | P0 |
| F-FIX-02 | 美白蒙版 | 软皮肤权重在阈值外扩 10 像素线性过渡并加 Cr−Cb 间隙约束；蒙版羽化半径随图片短边自适应（2–24 px），阴影/去饱和皮肤不再成块跳过 | P0 |
| F-FIX-03 | 五官力度 | 大眼与瘦鼻支撑半径与幅度增强，使 0–1 滑块在 1.0 时效果明显；特征隔离与位移上限不变 | P0 |
| F-FIX-04 | 下巴变形 | 下巴纵向门改为从脸颊下半（0.85h）开始、1.00h 达峰、1.50h 结束，幅度降至 0.04h、横向支撑加宽到 0.55w；嘴线与嘴唇不受影响，逆映射斜率保持在 0.55–1.45 | P0 |

**F-FIX-01 口红定位（`src/engine/makeup.rs`）**

- 新增常量：`LIP_FIT_RX: f32 = 0.95`、`LIP_FIT_TOP: f32 = 0.10`、`LIP_FIT_BOTTOM: f32 = 0.75`、`LIP_FIT_CR_OFFSET: f32 = 4.0`、`LIP_FIT_CR_RANGE: f32 = 12.0`、`LIP_FIT_MIN_COVERAGE: f32 = 0.06`、`LIP_FIT_RX_SCALE: f32 = 2.0`、`LIP_FIT_RY_SCALE: f32 = 2.0`、`LIP_FIT_MIN_RX: f32 = 0.30`、`LIP_FIT_MAX_RX: f32 = 0.90`、`LIP_FIT_MIN_RY: f32 = 0.10`、`LIP_FIT_MAX_RY: f32 = 0.45`。以上 `RX/TOP/BOTTOM/MIN_RX/MAX_RX/MIN_RY/MAX_RY` 均相对嘴角宽 `mw = |m1 − m0|`。
- 对每张脸在嘴部区域搜索唇色（`mouth_x = (m0.x + m1.x)/2`、`mouth_y = (m0.y + m1.y)/2`）：
  1. 搜索区域：`x ∈ [mouth_x − 0.95·mw, mouth_x + 0.95·mw]`、`y ∈ [mouth_y − 0.10·mw, mouth_y + 0.75·mw]`，钳制到图片边界（含端点）。`mw ≤ 1e-3` 或区域为空时回退几何椭圆。
  2. 统计区域内所有像素的 `Cr`（四舍五入到 0..=255）直方图，取中位数 `median_cr`（累计数首次 ≥ 总数一半的桶）。
  3. 每个像素的唇色权重 `score = ((Cr − median_cr − 4.0) / 12.0).clamp(0.0, 1.0)`。
  4. 累计 `sw = Σ score`、`sx = Σ score·x`、`sy = Σ score·y`、`sxx = Σ score·x²`、`syy = Σ score·y²`；`coverage = sw / 区域内像素数`。
  5. `sw ≤ 0` 或 `coverage < 0.06` 时回退几何椭圆 `[mouth_x, mouth_y, LIP_RX·mw, LIP_RY·mw]`（`LIP_RX = 0.62`、`LIP_RY = 0.36` 不变）。
  6. 否则 `cx = sx/sw`、`cy = sy/sw`、`vx = (sxx/sw − cx²).max(0)`、`vy = (syy/sw − cy²).max(0)`；`rx = (2.0·√vx).clamp(0.30·mw, 0.90·mw)`；`ry = (2.0·√vy).clamp(0.10·mw, 0.45·mw)`；口红椭圆为 `[cx, cy, rx, ry]`。
- 其余四类妆容椭圆、颜色/系数、叠加顺序、皮肤权重乘子与参数校验不变；`apply_makeup(image, makeup, faces)` 签名不变；纯肤色或无红唇对比的图与旧版一致（回退几何椭圆）。

**F-FIX-02 美白蒙版（`src/engine/beauty.rs`）**

- 新增常量：`SKIN_EDGE_PAD: f32 = 10.0`、`SKIN_EDGE_RAMP: f32 = 20.0`、`SKIN_GAP_RAMP: f32 = 12.0`、`MIN_FEATHER_RADIUS: i32 = 2`、`MAX_FEATHER_RADIUS: i32 = 24`、`FEATHER_DIVISOR: u32 = 112`。基础肤色阈值（Y 60、Cb 77–127、Cr 133–173）保留。
- `soft_skin_weight(r, g, b) -> f32`（保持 `pub(crate)` 可见性）：
  - 先算 YCbCr；`gap = cr − cb`，`gap ≤ 0` 时返回 0（中性/偏冷色排除）。
  - 六个因子取最小值：`((y − 50)/20).clamp(0,1)`、`((cb − 67)/20).clamp(0,1)`、`((137 − cb)/20).clamp(0,1)`、`((cr − 123)/20).clamp(0,1)`、`((183 − cr)/20).clamp(0,1)`、`(gap/12).clamp(0,1)`；区间外为 0。
  - 结果约定：肤色 `[210,160,140]` = 1；中性灰 `[128,128,128]` 与暗像素 `[45,40,45]` = 0；冷灰 `[110,120,140]` = 0；阴影肤色 `[70,52,55]` ≈ 0.385（旧值为 0）。
- `pub fn feather_radius(width: u32, height: u32) -> i32`：`((width.min(height) / 112) as i32).clamp(2, 24)`；零尺寸返回 2。`feather_mask` 改用该半径，仍保持「原始权重为 0 的像素结果为 0」；非皮肤像素逐字节不变。
- 公开导出：`src/engine/mod.rs` 的 beauty 导出行追加 `feather_radius`：`pub use beauty::{SkinBeauty, apply_beauty, feather_radius, validate_beauty};`。
- 美颜四步顺序、混合公式、`portrait::skin_mask` 与 `portrait::person_mask` 均不变。

**F-FIX-03 五官力度（`src/engine/face_shape.rs`）**

- 大眼：`EYE_RADIUS_X = 0.34`、`EYE_RADIUS_Y = 0.30`、`EYE_AMOUNT = 0.45`（原 0.28 / 0.24 / 0.22）。
- 瘦鼻：`NOSE_RADIUS = 0.34`、`NOSE_AMOUNT = 0.50`（原 0.30 / 0.40）。
- 瘦脸常量与公式不变；位移上限（8% 最大边）、特征隔离（不动眉/鼻梁/嘴线）、恒等/无人脸/零尺寸原样返回、参数校验、历史标签、界面与 MCP 契约不变。

**F-FIX-04 下巴变形（`src/engine/face_shape.rs`）**

- 常量：`CHIN_START = 0.85`（新增，相对 `face.y` 的纵向门起点）、`CHIN_PEAK = 1.00`（原 0.92）、`CHIN_END = 1.50`（原 1.15）、`CHIN_AMOUNT = 0.04`（原 0.06）、`CHIN_HALF_WIDTH = 0.55`（原 0.42）。
- 纵向门 `v(py)` 与横向门：
  - `y_start = face.y + 0.85·h`、`y_peak = face.y + 1.00·h`、`y_end = face.y + 1.50·h`；
  - `py ≤ y_start` 或 `py ≥ y_end` → 0；`y_start < py ≤ y_peak` → `smoothstep((py − y_start)/(y_peak − y_start))`；`y_peak < py < y_end` → `1 − smoothstep((py − y_peak)/(y_end − y_peak))`；
  - 横向门 `h_x = falloff(((px − cx)/(0.55·w))²)`，`cx = face.x + 0.5·w`；
  - `D.y += chin · 0.04·h · v(py) · h_x`。
- 不再使用嘴角关键点 `m0`/`m1`；`y_start` 满足 `face.y + 0.85h > y_mouth`（示例脸 `y_mouth = 38` 时 `y_start = 42`）。
- 根因：旧公式从嘴角线 `y_mouth` 直接起步、0.92h 达峰、1.15h 结束，0.06h 位移挤在 0.15h 的上升带中，逆映射纵向斜率最低 0.47（约 2.1 倍拉伸），嘴线与嘴唇一起被拉伸；新公式起点下移到 0.85h、峰值 1.00h、结束 1.50h、幅度 0.04h，斜率保持在 0.55–1.45（口周最大约 1.67 倍拉伸），振幅 0.04h。
- 瘦脸使用的 `y_bottom = face.y + CHIN_PEAK·h` 随 `CHIN_PEAK` 变为 1.00h，其余不变。

**测试契约**

- 新增 `tests/makeup_lip_fit_test.rs` 3 个：`lipstick_fit_centers_on_detected_lips`、`lipstick_falls_back_to_landmarks_without_lip_contrast`、`lipstick_skips_neutral_pixels_even_with_lips`。
- 新增 `tests/beauty_mask_repair_test.rs` 4 个：`beauty_shadow_skin_is_whitened`、`beauty_neutral_and_dark_pixels_stay_untouched`、`beauty_feather_radius_scales_with_short_side`、`beauty_feather_reaches_far_from_skin_gap`。
- 新增 `tests/face_shape_repair_test.rs` 4 个：`chin_warp_starts_below_mouth_line`、`chin_warp_source_slope_stays_gentle`、`chin_warp_amplitude_within_four_percent`、`big_eyes_and_slim_nose_strength_meets_design`。
- 既有测试仅一处阈值调整：`tests/face_shape_engine_test.rs::face_shape_chin_moves_bottom_center_vertically` 中下巴负值（收短）的渲染质心上移阈值由 `> 1.0` 放宽为 `> 0.5`（新门函数幅度 0.04h 且逆映射压缩，实测上移约 0.82 像素；正值仍要求 > 1.0）；其余既有测试零改动；测试基线 722 → 733。


### 2.42 面部轮廓精修（v0.2.16）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-CONTOUR-01 | 颧骨 | 脸型新增「颧骨」绝对参数（-1..1，正值内收、负值外扩），两侧颧骨区域横向位移 | P0 |
| F-CONTOUR-02 | 人中 | 新增「人中」绝对参数（-1..1，正值缩短、负值拉长），嘴部区域纵向位移 | P0 |
| F-CONTOUR-03 | 下颌线 | 新增「下颌线」绝对参数（-1..1，正值收紧、负值外扩），下颌两侧区域横向位移 | P0 |
| F-CONTOUR-04 | 眉形 | 新增「眉形」绝对参数（-1..1，正值抬高、负值压低），眉眼上方区域纵向位移 | P0 |
| F-CONTOUR-05 | 界面与 MCP | 脸型页签新增 4 行滑块；`adjust_face_shape` 工具扩展为 8 个必填字段；旧草稿/旧参数缺省为 0 | P0 |
| F-CONTOUR-06 | 规划 | 在需求文档附「人像精修扩展规划」，列出后续阶段计划逐步实现 | P1 |

**引擎（`src/engine/face_shape.rs`）**

- `FaceShape` 新增 4 个公开字段：`cheekbones`（颧骨）、`philtrum`（人中）、`jawline`（下颌线）、`brows`（眉形），均为 `f32`，允许范围 `[-1, 1]`，默认 `0.0`；结构继续带 `#[serde(default)]`，`is_identity()` 覆盖全部 8 个字段。
- 新增公开常量（除注明外为相对量）：
  - 颧骨：`CHEEKBONE_OFFSET = 0.09`（脸宽）、`CHEEKBONE_CENTER_Y = 0.42`（脸高）、`CHEEKBONE_RADIUS_X = 0.28`（脸宽）、`CHEEKBONE_RADIUS_Y = 0.12`（脸高）、`CHEEKBONE_AMOUNT = 0.045`（脸宽）。
  - 人中：`PHILTRUM_RADIUS_X = 0.28`（脸宽）、`PHILTRUM_RADIUS_Y = 0.14`（脸高）、`PHILTRUM_AMOUNT = 0.02`（脸高）。
  - 下颌线：`JAWLINE_OFFSET = 0.06`（脸宽）、`JAWLINE_CENTER_Y = 0.72`（脸高）、`JAWLINE_RADIUS_X = 0.26`（脸宽）、`JAWLINE_RADIUS_Y = 0.14`（脸高）、`JAWLINE_AMOUNT = 0.04`（脸宽）。
  - 眉形：`BROW_OFFSET = 0.28`（眼距）、`BROW_RADIUS_X = 0.30`（眼距）、`BROW_RADIUS_Y = 0.30`（眼距）、`BROW_AMOUNT = 0.05`（眼距）。
- 位移规则（在原有 4 项位移之外按脸累加，均以原始像素坐标求值，共用 `falloff(v) = (1 - v)^2`）：
  - 颧骨：左右椭圆中心分别为 `(face.x - CHEEKBONE_OFFSET·w, face.y + CHEEKBONE_CENTER_Y·h)` 与 `(face.x + (1 + CHEEKBONE_OFFSET)·w, 同一 y)`，半径 `rx = CHEEKBONE_RADIUS_X·w`、`ry = CHEEKBONE_RADIUS_Y·h`，`amount = CHEEKBONE_AMOUNT·w·cheekbones`；`out.x += amount·falloff(v_left) - amount·falloff(v_right)`（正值左右向内收）。
  - 下颌线：左右椭圆中心分别为 `(face.x - JAWLINE_OFFSET·w, face.y + JAWLINE_CENTER_Y·h)` 与 `(face.x + (1 + JAWLINE_OFFSET)·w, 同一 y)`，半径 `rx = JAWLINE_RADIUS_X·w`、`ry = JAWLINE_RADIUS_Y·h`，`amount = JAWLINE_AMOUNT·w·jawline`；`out.x += amount·falloff(v_left) - amount·falloff(v_right)`。
  - 人中：中心取嘴两关键点中点 `(mouth_x, mouth_y)`（`landmarks[3]` 与 `landmarks[4]` 的平均），半径 `rx = PHILTRUM_RADIUS_X·w`、`ry = PHILTRUM_RADIUS_Y·h`；`out.y += -philtrum·PHILTRUM_AMOUNT·h·falloff(v)`（正值上移、缩短人中）。
  - 眉形：对每只眼睛取中心 `(eye.x, eye.y - BROW_OFFSET·d)`（`d` 为两眼距离），半径 `rx = BROW_RADIUS_X·d`、`ry = BROW_RADIUS_Y·d`；`out.y += -brows·BROW_AMOUNT·d·falloff(v)`（正值上移、抬高眉形）。
- 校验（`validate_face_shape`）：非有限值仍返回「脸型参数必须是有限数值」；新增字段越界时分别返回：
  - 「颧骨强度 {value} 超出允许范围 [-1, 1]」
  - 「人中强度 {value} 超出允许范围 [-1, 1]」
  - 「下颌线强度 {value} 超出允许范围 [-1, 1]」
  - 「眉形强度 {value} 超出允许范围 [-1, 1]」
- 不变量：与原 4 项相同的位移上界（8% 最大边）、横/纵逆映射单调（源步长 > 0.05）、恒等/无脸/零尺寸原样返回、alpha 保持；新字段为 0 时旧参数得到的结果不变。
- 公开 API：`face_warp_displacement`、`apply_face_shape`、`validate_face_shape` 签名不变，仅字段与常量增加；`src/engine/mod.rs` 既有导出保持可用。

**会话与历史**

- `EditSession::set_face_shape` 校验全部 8 项；值完全相同时不记历史；历史标签仍为「脸型」。
- 草稿、配方、批量参数经 serde 序列化：缺少新字段的旧数据按默认 0 处理；5 个内置配方的新字段保持 0。

**界面（`src/ui/face_shape_bar.rs`、`src/ui/control_row.rs`、`src/app.rs`）**

- `face_shape_bar` 新增公开纯函数：
  - `pub fn fraction_from_signed(value: f32) -> f32`：`(value.clamp(-1.0, 1.0) + 1.0) / 2.0`
  - `pub fn signed_from_fraction(fraction: f32) -> f32`：`((fraction.clamp(0.0, 1.0) * 2.0 - 1.0) / 0.05).round() * 0.05`
  - `pub fn format_signed(value: f32) -> String`：绝对值 < 0.005 时 "0.00"，否则 `{value:+.2}`
  - 既有 `fraction_from_chin`/`chin_from_fraction`/`format_chin` 保留且行为不变。
- `ValueField` 新增 `FaceCheekbones`、`FacePhiltrum`、`FaceJawline`、`FaceBrows`，顺序排在 `FaceChin` 之后、`BodySlim` 之前；id 分别为 `face-cheekbones`、`face-philtrum`、`face-jawline`、`face-brows`；label 为「颧骨」「人中」「下颌线」「眉形」；`value_range` 均为 `(-1.0, 1.0, 0.05)`。
- 脸型页签从上到下依次渲染 8 行滑块：瘦脸、大眼、瘦鼻、下巴、颧骨、人中、下颌线、眉形，末尾「重置」按钮（`face-reset`）不变；新 4 行使用有符号格式（带正负号）。
- `App::field_value`、`App::value_from_fraction`、`App::apply_field` 同步映射新字段，`apply_field` 仍走 `App::set_face_shape`（`FaceShape { <字段>: value, ..params.face_shape }`）。

**MCP（`src/mcp/tools.rs`、`src/mcp/executor.rs`）**

- `AdjustFaceShapeParams` 新增 `cheekbones`、`philtrum`、`jawline`、`brows: f32`，全部必填（不加 `#[serde(default)]`）；`params_json` 的 `face_shape` 对象与 `execute_adjust_face_shape` 构造同步输出/写入 8 个字段。
- `adjust_face_shape` 工具描述补充四参数的方向说明：颧骨（-1–1，正值内收、负值外扩）、人中（-1–1，正值缩短、负值拉长）、下颌线（-1–1，正值收紧、负值外扩）、眉形（-1–1，正值抬高、负值压低）。
- 工具数量保持 23；错误前缀「脸型调整失败：」不变；缺字段仍报「参数解析失败」。

**参数序列化**

- `get_image_state` 与 `adjust_face_shape` 的 `before`/`after` 中 `face_shape` 对象包含全部 8 个键（新键默认 0.0）。

### 2.43 眼部精修（v0.2.17）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-EYE-01 | 眼距 | 脸型新增「眼距」绝对参数（-1..1，正值拉大两眼距离、负值拉近），两眼区域横向反向位移 | P0 |
| F-EYE-02 | 开眼角 | 新增「开眼角」绝对参数（-1..1，正值内眼角向外扩、负值闭合），内眼角区域横向位移 | P0 |
| F-EYE-03 | 眼尾 | 新增「眼尾」绝对参数（-1..1，正值眼尾上扬、负值下垂），外眼角区域纵向位移 | P0 |
| F-EYE-04 | 眼睑下至 | 新增「眼睑下至」绝对参数（-1..1，正值下移、负值上提），下眼睑区域纵向位移 | P0 |
| F-EYE-05 | 卧蚕 | 新增「卧蚕」绝对参数（-1..1，正值加厚、负值减薄），下眼睑下方带状区域径向扩张 | P0 |
| F-EYE-06 | 眼袋 | 新增「眼袋」绝对参数（-1..1，正值收紧、负值加重），下睑袋区径向收缩 | P0 |
| F-EYE-07 | 眉形调参 | 眉形位移支撑上移到真实眉位并加大幅度（`BROW_OFFSET` 0.28→0.22、`BROW_AMOUNT` 0.05→0.07） | P1 |
| F-EYE-08 | 界面与 MCP | 脸型页签扩到 14 行滑块；`adjust_face_shape` 扩到 14 个必填字段；旧草稿/旧参数缺省为 0 | P0 |

**引擎（`src/engine/face_shape.rs`）**

- `FaceShape` 再新增 6 个公开字段：`eye_spacing`（眼距）、`inner_corner`（开眼角）、`outer_corner`（眼尾）、`lower_lid`（眼睑下至）、`aegyo_sal`（卧蚕）、`eye_bags`（眼袋），均为 `f32`，允许范围 `[-1, 1]`，默认 `0.0`；结构继续带 `#[serde(default)]`，`is_identity()` 覆盖全部 14 个字段。
- 新增公开常量（`d` 为两眼距离，即 `landmarks[0]` 与 `landmarks[1]` 的欧氏距离）：
  - 眼距：`EYE_SPACING_AMOUNT = 0.08`（d）、`EYE_SPACING_RADIUS_X = 0.36`（d）、`EYE_SPACING_RADIUS_Y = 0.30`（d）。
  - 开眼角：`INNER_CORNER_OFFSET = 0.24`（d）、`INNER_CORNER_RADIUS = 0.14`（d）、`INNER_CORNER_AMOUNT = 0.05`（d）。
  - 眼尾：`OUTER_CORNER_OFFSET = 0.24`（d）、`OUTER_CORNER_RADIUS = 0.15`（d）、`OUTER_CORNER_AMOUNT = 0.06`（d）。
  - 眼睑下至：`LOWER_LID_OFFSET = 0.22`（d）、`LOWER_LID_RADIUS_X = 0.24`（d）、`LOWER_LID_RADIUS_Y = 0.12`（d）、`LOWER_LID_AMOUNT = 0.05`（d）。
  - 卧蚕：`AEGYO_SAL_OFFSET = 0.20`（d）、`AEGYO_SAL_RADIUS_X = 0.30`（d）、`AEGYO_SAL_RADIUS_Y = 0.09`（d）、`AEGYO_SAL_AMOUNT = 0.45`（d）。
  - 眼袋：`EYE_BAGS_OFFSET = 0.32`（d）、`EYE_BAGS_RADIUS_X = 0.28`（d）、`EYE_BAGS_RADIUS_Y = 0.12`（d）、`EYE_BAGS_AMOUNT = 0.30`（d）。
  - 眉形调参：`BROW_OFFSET` 改为 `0.22`、`BROW_AMOUNT` 改为 `0.07`（半径常量 `BROW_RADIUS_X`/`BROW_RADIUS_Y` 保持 0.30）。
- 位移规则（在原有 8 项位移之外按脸累加，均以原始像素坐标求值，共用 `falloff(v) = (1 - v)^2`；两眼按 x 从小到大记为 `eL`、`eR`，`d` 为两点距离）：
  - 眼距：左右两个椭圆分别以 `eL`、`eR` 为中心，半径 `rx = EYE_SPACING_RADIUS_X·d`、`ry = EYE_SPACING_RADIUS_Y·d`；`amount = EYE_SPACING_AMOUNT·d·eye_spacing`；`out.x += amount·(falloff(v_R) - falloff(v_L))`（正值右眼右移、左眼左移，眼距变大）。
  - 开眼角：内眼角点 `iL = eL + (eR - eL)·INNER_CORNER_OFFSET`、`iR = eR - (eR - eL)·INNER_CORNER_OFFSET`，各自为圆支撑半径 `INNER_CORNER_RADIUS·d`；`amount = INNER_CORNER_AMOUNT·d·inner_corner`；`out.x += amount·(falloff(v_iL) - falloff(v_iR))`（正值 iL 右移、iR 左移，两内眼角向鼻梁方向延伸，眼裂开大）。
  - 眼尾：外眼角点 `oL = eL - (eR - eL)·OUTER_CORNER_OFFSET`、`oR = eR + (eR - eL)·OUTER_CORNER_OFFSET`，各自为圆支撑半径 `OUTER_CORNER_RADIUS·d`；`out.y += -OUTER_CORNER_AMOUNT·d·outer_corner·(falloff(v_oL) + falloff(v_oR))`（正值上移、上扬）。
  - 眼睑下至：每眼椭圆中心 `(eye.x, eye.y + LOWER_LID_OFFSET·d)`，半径 `LOWER_LID_RADIUS_X·d`、`LOWER_LID_RADIUS_Y·d`；`out.y += LOWER_LID_AMOUNT·d·lower_lid·falloff(v_L) + LOWER_LID_AMOUNT·d·lower_lid·falloff(v_R)`（正值下移）。
  - 卧蚕：每眼椭圆中心 `(eye.x, eye.y + AEGYO_SAL_OFFSET·d)`，半径 `AEGYO_SAL_RADIUS_X·d`、`AEGYO_SAL_RADIUS_Y·d`；`k = AEGYO_SAL_AMOUNT·aegyo_sal·falloff(v)`；`out.x += ox·k`、`out.y += oy·k`（`ox`/`oy` 为像素相对该椭圆中心的偏移；正值向外扩张 → 卧蚕加厚）。
  - 眼袋：每眼椭圆中心 `(eye.x, eye.y + EYE_BAGS_OFFSET·d)`，半径 `EYE_BAGS_RADIUS_X·d`、`EYE_BAGS_RADIUS_Y·d`；`k = -EYE_BAGS_AMOUNT·eye_bags·falloff(v)`；`out.x += ox·k`、`out.y += oy·k`（正值向椭圆中心收缩 → 眼袋收紧）。
- 校验（`validate_face_shape`）：非有限值仍返回「脸型参数必须是有限数值」；新增字段越界时分别返回「眼距强度 / 开眼角强度 / 眼尾强度 / 眼睑下至强度 / 卧蚕强度 / 眼袋强度 {value} 超出允许范围 [-1, 1]」。
- 质量不变量（基准脸 `x=16,y=8,w=32,h=40`、`eL=(24,20)`、`eR=(40,20)`、`d=16`、鼻 `(32,26)`、嘴 `(26,38)/(38,38)`）：
  - 眼部 6 项同时取 `+1` 或 `-1` 的 64×64 网格最大位移 `1.28`（出现在眼中心），小于 `0.08·max(w,h)=3.2`；逆映射 0.5 网格最小步长：`+1` 约 `0.0608`（垂直，下睑带）、`-1` 约 `0.0756`（水平，内眼角），均大于 `0.05`（单调性按参数组校验：既有四项、轮廓四项、眼部六项各自成立）。
  - 全部 14 项同时取 `±1` 时最大位移 `2.8485`，上界仍成立（跨组叠加仅保证上界，不保证严格单调）；无脸 / 零尺寸 / 恒等返回原图，alpha 保持。
  - 特征隔离：眼距只影响两眼区域（鼻尖、嘴、下巴、四角位移为 0）；开眼角只影响内眼角；眼尾只影响外眼角；眼睑下至只影响下眼睑；卧蚕与眼袋只影响各自带状区域（眼中心 `(24,20)`、鼻尖、嘴角位移为 0）。新字段为 0 时旧参数结果不变。
  - 眉形（新常量）：`brows=+1` 时 `(24,15.52)`、`(40,15.52)` 位移 `(0, -1.032)`，`(24,16.48)`、`(40,16.48)` 位移 `(0, -1.12)`，眼中心 `(24,20)` 位移 `(0, -0.239)`；鼻尖、嘴角、下巴仍为 0。
  - 幅度参考（脸宽 465px 的自拍照，基准脸宽 32px，缩放 14.5×）：眼距峰值约 18.6px、开眼角约 11.6px、眼尾约 13.9px、眼睑下至约 11.6px；卧蚕约 2.7px、眼袋约 2.4px（细粒度参数）。
- 公开 API：`face_warp_displacement`、`apply_face_shape`、`validate_face_shape` 签名不变；`src/engine/mod.rs` 既有导出保持可用。

**会话与历史**

- `EditSession::set_face_shape` 校验全部 14 项；值完全相同时不记历史；历史标签仍为「脸型」。
- 草稿、配方、批量参数经 serde 序列化：缺少新字段的旧数据按默认 0 处理；5 个内置配方的新字段保持 0。

**界面（`src/ui/face_shape_bar.rs`、`src/ui/control_row.rs`、`src/app.rs`）**

- `ValueField` 新增 `FaceEyeSpacing`、`FaceInnerCorner`、`FaceOuterCorner`、`FaceLowerLid`、`FaceAegyoSal`、`FaceEyeBags`，顺序排在 `FaceBrows` 之后、`BodySlim` 之前；id 分别为 `face-eye-spacing`、`face-inner-corner`、`face-outer-corner`、`face-lower-lid`、`face-aegyo-sal`、`face-eye-bags`；label 为「眼距」「开眼角」「眼尾」「眼睑下至」「卧蚕」「眼袋」；`value_range` 均为 `(-1.0, 1.0, 0.05)`。
- 脸型页签从上到下依次渲染 14 行滑块：瘦脸、大眼、瘦鼻、下巴、颧骨、人中、下颌线、眉形、眼距、开眼角、眼尾、眼睑下至、卧蚕、眼袋，末尾「重置」按钮（`face-reset`）不变；新 6 行使用既有的有符号格式。
- `App::field_value`、`App::value_from_fraction`、`App::apply_field` 同步映射新字段，`apply_field` 仍走 `App::set_face_shape`。

**MCP（`src/mcp/tools.rs`、`src/mcp/executor.rs`）**

- `AdjustFaceShapeParams` 新增 `eye_spacing`、`inner_corner`、`outer_corner`、`lower_lid`、`aegyo_sal`、`eye_bags: f32`，全部必填（不加 `#[serde(default)]`）；`params_json` 的 `face_shape` 对象与 `execute_adjust_face_shape` 构造同步输出/写入 14 个字段。
- `adjust_face_shape` 工具描述补充六参数的方向说明（含范围 -1–1 与正负含义）；8 个旧字段描述不变。
- 工具数量保持 23；错误前缀「脸型调整失败：」不变；缺字段仍报「参数解析失败」。

**参数序列化**

- `get_image_state` 与 `adjust_face_shape` 的 `before`/`after` 中 `face_shape` 对象包含全部 14 个键（新键默认 0.0）。

### 2.44 鼻唇精修（v0.2.18）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-NOSE-01 | 鼻翼 | 脸型新增「鼻翼」绝对参数（-1..1，正值加宽、负值收窄），鼻翼两侧成对椭圆横向反向位移 | P0 |
| F-NOSE-02 | 鼻梁 | 新增「鼻梁」绝对参数（-1..1，正值拉长、负值缩短），鼻尖与鼻梁椭圆纵向位移 | P0 |
| F-NOSE-03 | 嘴角 | 新增「嘴角」绝对参数（-1..1，正值上扬、负值下垂），左右嘴角圆支撑纵向位移 | P0 |
| F-NOSE-04 | 唇厚 | 新增「唇厚」绝对参数（-1..1，正值加厚、负值减薄），唇部椭圆纵向径向伸缩 | P0 |
| F-NOSE-05 | 界面与 MCP | 脸型页签扩到 18 行滑块；`adjust_face_shape` 扩到 18 个必填字段；旧草稿/旧参数缺省为 0 | P0 |

**引擎（`src/engine/face_shape.rs`）**

- `FaceShape` 再新增 4 个公开字段：`nose_width`（鼻翼）、`nose_length`（鼻梁）、`mouth_corner`（嘴角）、`lips`（唇厚），均为 `f32`，允许范围 `[-1, 1]`，默认 `0.0`；结构继续带 `#[serde(default)]`，`is_identity()` 覆盖全部 18 个字段。
- 新增公开常量（`d` 为两眼距离，即 `landmarks[0]` 与 `landmarks[1]` 的欧氏距离）：
  - 鼻翼：`ALAR_OFFSET_X = 0.30`（d）、`ALAR_OFFSET_Y = 0.06`（d）、`ALAR_RADIUS_X = 0.22`（d）、`ALAR_RADIUS_Y = 0.16`（d）、`ALAR_AMOUNT = 0.06`（d）。
  - 鼻梁：`NOSE_LENGTH_RADIUS_X = 0.34`（d）、`NOSE_LENGTH_RADIUS_Y = 0.38`（d）、`NOSE_LENGTH_AMOUNT = 0.05`（d）。
  - 嘴角：`MOUTH_CORNER_RADIUS = 0.20`（d）、`MOUTH_CORNER_AMOUNT = 0.05`（d）。
  - 唇厚：`LIPS_RADIUS_X = 0.45`（d）、`LIPS_RADIUS_Y = 0.14`（d）、`LIPS_AMOUNT = 0.35`（d）。
- 位移规则（在既有 14 项位移之外按脸累加，均以原始像素坐标求值，共用 `falloff(v) = (1 - v)^2`；位于 `eye_distance > 1e-3` 块内，沿用眼距缩放）：
  - 鼻翼：左右两个椭圆中心 `(nose.x - ALAR_OFFSET_X·d, nose.y + ALAR_OFFSET_Y·d)` 与 `(nose.x + ALAR_OFFSET_X·d, nose.y + ALAR_OFFSET_Y·d)`，半径 `rx = ALAR_RADIUS_X·d`、`ry = ALAR_RADIUS_Y·d`；`amount = ALAR_AMOUNT·d·nose_width`；左椭圆 `out.x += -amount·falloff(v_L)`，右椭圆 `out.x += amount·falloff(v_R)`（正值两鼻翼外移 → 加宽）。
  - 鼻梁：椭圆中心 `nose`，半径 `rx = NOSE_LENGTH_RADIUS_X·d`、`ry = NOSE_LENGTH_RADIUS_Y·d`；`v = ((px - nose.x) / rx)^2 + ((py - nose.y) / ry)^2`；`out.y += NOSE_LENGTH_AMOUNT·d·nose_length·falloff(v)`（正值下移 → 鼻尖下拉、鼻梁显得更长）。
  - 嘴角：左右嘴角 `landmarks[3]`、`landmarks[4]` 各一个圆支撑，半径 `MOUTH_CORNER_RADIUS·d`；`amount = -MOUTH_CORNER_AMOUNT·d·mouth_corner`；`v = ((px - c.x)^2 + (py - c.y)^2) / radius^2`；`out.y += amount·falloff(v)`（正值上移 → 上扬）。
  - 唇厚：椭圆中心为嘴中点 `((landmarks[3].x + landmarks[4].x) / 2, (landmarks[3].y + landmarks[4].y) / 2)`，半径 `rx = LIPS_RADIUS_X·d`、`ry = LIPS_RADIUS_Y·d`；`v = (ox / rx)^2 + (oy / ry)^2`（`ox`/`oy` 为像素相对椭圆中心的偏移）；`k = LIPS_AMOUNT·lips·falloff(v)`；`out.y += oy·k`（正值上唇上移、下唇下移 → 加厚）。
- 校验（`validate_face_shape`）：非有限值仍返回「脸型参数必须是有限数值」；新增字段越界时分别返回「鼻翼强度 / 鼻梁强度 / 嘴角强度 / 唇厚强度 {value} 超出允许范围 [-1, 1]」。
- 质量不变量（基准脸 `x=16,y=8,w=32,h=40`、`eL=(24,20)`、`eR=(40,20)`、`d=16`、鼻 `(32,26)`、嘴 `(26,38)/(38,38)`）：
  - 新 4 项同时取 `+1` 或 `-1` 的 64×64 网格最大位移 `0.9533`（鼻翼附近 `(27,27)`），小于 `0.08·max(w,h)=3.2`；逆映射 0.5 网格最小步长：`+1` 横向 `0.2918`（`(29.5,27)`）、纵向 `0.3100`（`(26,40)`）；`-1` 横向 `0.2922`（`(25.5,27)`）、纵向 `0.3100`（`(26,36.5)`），均大于 `0.05`（单调性按参数组校验：既有四项、轮廓四项、眼部六项、鼻唇四项各自成立）。
  - 全部 18 项同时取 `±1` 时最大位移 `2.8485`（与 14 项相同），上界仍成立（跨组叠加仅保证上界，不保证严格单调）；无脸 / 零尺寸 / 恒等返回原图，alpha 保持。
  - 特征隔离：鼻翼只影响两侧鼻翼（鼻尖 `(32,26)`、嘴中点、嘴角、眼、下巴位移为 0）；鼻梁只影响鼻部（眼、嘴角、嘴中点、下巴为 0）；嘴角只影响左右嘴角（鼻尖、嘴中点、眼、下巴为 0）；唇厚只影响唇部（鼻尖、嘴角、眼、下巴为 0，嘴中点 `(32,38)` 纵向为 0）。新字段为 0 时旧参数结果不变。
  - 幅度参考（脸宽 465px 的自拍照，基准脸宽 32px，缩放约 14.5×）：鼻翼峰值约 13.9px、鼻梁约 11.6px、嘴角约 11.6px、唇厚约 3.3px（唇厚属细腻级参数）。
- 两点退化（`eye_distance <= 1e-3`）：四项位移均为 0，不产生 NaN（与既有行为一致）。
- 公开 API：`face_warp_displacement`、`apply_face_shape`、`validate_face_shape` 签名不变；`src/engine/mod.rs` 既有导出保持可用。

**会话与历史**

- `EditSession::set_face_shape` 校验全部 18 项；值完全相同时不记历史；历史标签仍为「脸型」。
- 草稿、配方、批量参数经 serde 序列化：缺少新字段的旧数据按默认 0 处理；5 个内置配方的新字段保持 0。

**界面（`src/ui/face_shape_bar.rs`、`src/ui/control_row.rs`、`src/app.rs`）**

- `ValueField` 新增 `FaceNoseWidth`、`FaceNoseLength`、`FaceMouthCorner`、`FaceLips`，顺序排在 `FaceEyeBags` 之后、`BodySlim` 之前；id 分别为 `face-nose-width`、`face-nose-length`、`face-mouth-corner`、`face-lips`；label 为「鼻翼」「鼻梁」「嘴角」「唇厚」；`value_range` 均为 `(-1.0, 1.0, 0.05)`。
- 脸型页签从上到下依次渲染 18 行滑块：瘦脸、大眼、瘦鼻、下巴、颧骨、人中、下颌线、眉形、眼距、开眼角、眼尾、眼睑下至、卧蚕、眼袋、鼻翼、鼻梁、嘴角、唇厚，末尾「重置」按钮（`face-reset`）不变；新 4 行使用既有的有符号格式。
- `App::field_value`、`App::value_from_fraction`、`App::apply_field` 同步映射新字段，`apply_field` 仍走 `App::set_face_shape`。

**MCP（`src/mcp/tools.rs`、`src/mcp/executor.rs`）**

- `AdjustFaceShapeParams` 新增 `nose_width`、`nose_length`、`mouth_corner`、`lips: f32`，全部必填（不加 `#[serde(default)]`）；`params_json` 的 `face_shape` 对象与 `execute_adjust_face_shape` 构造同步输出/写入 18 个字段。
- `adjust_face_shape` 工具描述补充四参数的方向说明（含范围 -1–1 与正负含义）；14 个旧字段描述不变。
- 工具数量保持 23；错误前缀「脸型调整失败：」不变；缺字段仍报「参数解析失败」。

**参数序列化**

- `get_image_state` 与 `adjust_face_shape` 的 `before`/`after` 中 `face_shape` 对象包含全部 18 个键（新键默认 0.0）。


### 2.45 发际线与额头（v0.2.19）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-HEAD-01 | 额头高度 | 脸型新增「额头高度」绝对参数（-1..1，正值抬高前额、负值压低），前额区域纵向位移 | P0 |
| F-HEAD-02 | 发际线 | 新增「发际线」绝对参数（-1..1，正值上移、负值下移），发际线窄带纵向位移 | P0 |
| F-HEAD-03 | 太阳穴 | 新增「太阳穴」绝对参数（-1..1，正值内收、负值外扩），左右太阳穴椭圆横向位移 | P0 |
| F-HEAD-04 | 颅顶高度 | 新增「颅顶高度」绝对参数（-1..1，正值抬高、负值压低），头顶区域纵向位移 | P0 |
| F-HEAD-05 | 界面与 MCP | 脸型页签扩到 22 行滑块；`adjust_face_shape` 扩到 22 个必填字段；旧草稿/旧参数缺省为 0 | P0 |

**引擎（`src/engine/face_shape.rs`）**

- `FaceShape` 再新增 4 个公开字段：`forehead_height`（额头高度）、`hairline`（发际线）、`temples`（太阳穴）、`crown`（颅顶高度），均为 `f32`，允许范围 `[-1, 1]`，默认 `0.0`；结构继续带 `#[serde(default)]`，`is_identity()` 覆盖全部 22 个字段。
- 新增公开常量（`w`/`h` 为人脸框宽高）：
  - 额头：`FOREHEAD_PEAK = 0.04`（h）、`FOREHEAD_BOTTOM = 0.20`（h）、`FOREHEAD_TOP = 0.35`（h）、`FOREHEAD_HALF_WIDTH = 0.80`（w）、`FOREHEAD_AMOUNT = 0.04`（h）。
  - 发际线：`HAIRLINE_CENTER_Y = 0.06`（h）、`HAIRLINE_HALF_HEIGHT = 0.10`（h）、`HAIRLINE_HALF_WIDTH = 0.70`（w）、`HAIRLINE_AMOUNT = 0.02`（h）。
  - 太阳穴：`TEMPLE_OFFSET = 0.06`（w）、`TEMPLE_CENTER_Y = 0.24`（h）、`TEMPLE_RADIUS_X = 0.20`（w）、`TEMPLE_RADIUS_Y = 0.14`（h）、`TEMPLE_AMOUNT = 0.04`（w）。
  - 颅顶：`CROWN_PEAK = 0.18`（h）、`CROWN_BOTTOM = 0.02`（h）、`CROWN_TOP = 0.50`（h）、`CROWN_HALF_WIDTH = 0.70`（w）、`CROWN_AMOUNT = 0.045`（h）。
- 位移规则（在既有 18 项位移之外按脸累加，均以原始像素坐标求值，共用 `falloff(v) = (1 - v)^2`；四项不依赖眼距，位于 `eye_distance > 1e-3` 块外，沿用 `smoothstep(t)`，`t` 钳制到 0..1 为 `t^2(3-2t)`）：
  - 额头：`cx = face.x + 0.5·w`；`horizontal = falloff(((px - cx) / (FOREHEAD_HALF_WIDTH·w))^2)`；`y_top = face.y - FOREHEAD_TOP·h`、`y_peak = face.y + FOREHEAD_PEAK·h`、`y_bottom = face.y + FOREHEAD_BOTTOM·h`；`vertical`：`py <= y_top || py >= y_bottom` 取 0，`py <= y_peak` 取 `smoothstep((py - y_top) / (y_peak - y_top))`，否则取 `1 - smoothstep((py - y_peak) / (y_bottom - y_peak))`；`out.y += -forehead_height·FOREHEAD_AMOUNT·h·vertical·horizontal`（正值上移 → 前额抬高）。
  - 发际线：`cx` 同额头；`horizontal = falloff(((px - cx) / (HAIRLINE_HALF_WIDTH·w))^2)`；`cy = face.y + HAIRLINE_CENTER_Y·h`、`half = HAIRLINE_HALF_HEIGHT·h`、`d = |py - cy|`；`vertical = if d >= half { 0 } else { smoothstep(1 - d / half) }`；`out.y += -hairline·HAIRLINE_AMOUNT·h·vertical·horizontal`（正值上移 → 发际线抬高）。
  - 太阳穴：左右椭圆中心 `(face.x - TEMPLE_OFFSET·w, face.y + TEMPLE_CENTER_Y·h)` 与 `(face.x + (1 + TEMPLE_OFFSET)·w, face.y + TEMPLE_CENTER_Y·h)`，半径 `rx = TEMPLE_RADIUS_X·w`、`ry = TEMPLE_RADIUS_Y·h`；`amount = TEMPLE_AMOUNT·w·temples`；左 `out.x += amount·falloff(v_L)`，右 `out.x += -amount·falloff(v_R)`（正值内收 → 太阳穴收窄）。
  - 颅顶：`cx` 同额头；`horizontal = falloff(((px - cx) / (CROWN_HALF_WIDTH·w))^2)`；`y_top = face.y - CROWN_TOP·h`、`y_peak = face.y - CROWN_PEAK·h`、`y_bottom = face.y - CROWN_BOTTOM·h`；`vertical` 与额头同构；`out.y += -crown·CROWN_AMOUNT·h·vertical·horizontal`（正值上移 → 头顶抬高）。
- 校验（`validate_face_shape`）：非有限值仍返回「脸型参数必须是有限数值」；新增字段越界时分别返回「额头高度强度 / 发际线强度 / 太阳穴强度 / 颅顶高度强度 {value} 超出允许范围 [-1, 1]」。
- 质量不变量（基准脸 `x=16,y=8,w=32,h=40`、`eL=(24,20)`、`eR=(40,20)`、鼻 `(32,26)`、嘴 `(26,38)/(38,38)`）：
  - 新 4 项同时取 `+1` 或 `-1` 的 64×64 网格最大分量 `2.4722`（`(32,1)`，额头与颅顶叠加），小于 `0.08·max(w,h)=3.2`；逆映射 0.5 网格最小步长：`+1` 横向 `0.3479`（`(10.5,18)`）、纵向 `0.1683`（`(32,13)`）；`-1` 横向 `0.3476`（`(46.5,18)`）、纵向 `0.3273`（`(32,8.5)`），均大于 `0.05`（单调性按参数组校验：既有四项、轮廓四项、眼部六项、鼻唇四项、发际线与额头四项各自成立）。
  - 全部 22 项同时取 `±1` 时最大分量 `2.8485`（`(14,37)`，与 18 项相同），上界仍成立（跨组叠加仅保证上界，不保证严格单调）；无脸 / 零尺寸 / 恒等返回原图，alpha 保持。
  - 特征隔离：额头只影响前额（眼中心、鼻尖、嘴角、嘴中点、下巴、眉中心位移为 0）；发际线只影响发际线窄带（同上各点为 0）；太阳穴只影响左右太阳穴（同上各点为 0，且只产生横向位移）；颅顶只影响头顶（同上各点为 0）。新字段为 0 时旧参数结果不变。
  - 位移为纯纵/纯横（太阳穴 `out.y = 0`，额头/发际线/颅顶 `out.x = 0`）。
  - 幅度参考（脸宽 465px 的自拍照，基准脸宽 32px，缩放约 14.5×）：额头约 23px、发际线约 12px、太阳穴约 19px、颅顶约 26px。
- 无眼距退化影响（`eye_distance <= 1e-3`：四项仍生效，不产生 NaN；依赖眼距的既有项目仍为 0）。
- 公开 API：`face_warp_displacement`、`apply_face_shape`、`validate_face_shape` 签名不变；`src/engine/mod.rs` 既有导出保持可用。

**会话与历史**

- `EditSession::set_face_shape` 校验全部 22 项；值完全相同时不记历史；历史标签仍为「脸型」。
- 草稿、配方、批量参数经 serde 序列化：缺少新字段的旧数据按默认 0 处理；5 个内置配方的新字段保持 0。

**界面（`src/ui/face_shape_bar.rs`、`src/ui/control_row.rs`、`src/app.rs`）**

- `ValueField` 新增 `FaceForeheadHeight`、`FaceHairline`、`FaceTemples`、`FaceCrown`，顺序排在 `FaceLips` 之后、`BodySlim` 之前；id 分别为 `face-forehead-height`、`face-hairline`、`face-temples`、`face-crown`；label 为「额头高度」「发际线」「太阳穴」「颅顶高度」；`value_range` 均为 `(-1.0, 1.0, 0.05)`。
- 脸型页签从上到下依次渲染 22 行滑块：瘦脸、大眼、瘦鼻、下巴、颧骨、人中、下颌线、眉形、眼距、开眼角、眼尾、眼睑下至、卧蚕、眼袋、鼻翼、鼻梁、嘴角、唇厚、额头高度、发际线、太阳穴、颅顶高度，末尾「重置」按钮（`face-reset`）不变；新 4 行使用既有的有符号格式。
- `App::field_value`、`App::value_from_fraction`、`App::apply_field` 同步映射新字段，`apply_field` 仍走 `App::set_face_shape`。

**MCP（`src/mcp/tools.rs`、`src/mcp/executor.rs`）**

- `AdjustFaceShapeParams` 新增 `forehead_height`、`hairline`、`temples`、`crown: f32`，全部必填（不加 `#[serde(default)]`）；`params_json` 的 `face_shape` 对象与 `execute_adjust_face_shape` 构造同步输出/写入 22 个字段。
- `adjust_face_shape` 工具描述补充四参数的方向说明（含范围 -1–1 与正负含义）；18 个旧字段描述不变。
- 工具数量保持 23；错误前缀「脸型调整失败：」不变；缺字段仍报「参数解析失败」。

**参数序列化**

- `get_image_state` 与 `adjust_face_shape` 的 `before`/`after` 中 `face_shape` 对象包含全部 22 个键（新键默认 0.0）。

### 2.46 颈肩体态（v0.2.20）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-NECK-01 | 颈部粗细 | 美体新增「颈部」绝对参数（-1..1，正值内收变细、负值变粗），以人脸框推出的颈部基准线两侧成对椭圆横向位移 | P0 |
| F-NECK-02 | 肩宽收放 | 新增「肩宽」绝对参数（-1..1，正值外扩加宽、负值收窄），肩线两侧成对椭圆横向位移 | P0 |
| F-NECK-03 | 直角肩 | 新增「斜方肌」绝对参数（-1..1，正值下压成直角肩、负值上提），颈肩斜线区域纵向位移 | P0 |
| F-NECK-04 | 手臂粗细 | 新增「手臂」绝对参数（-1..1，正值内收变细、负值变粗），上臂外侧成对椭圆横向位移 | P0 |
| F-NECK-05 | 界面与 MCP | 美体页签扩到 8 行滑块；`adjust_body` 扩到 8 个必填字段；未检测到人脸时四项不生效；旧草稿/旧参数缺省为 0 | P0 |

**引擎（`src/engine/body.rs`）**

- `BodyShape` 新增 4 个公开字段：`neck`（颈部）、`shoulders`（肩宽）、`trapezius`（斜方肌）、`arms`（手臂），均为 `f32`，允许范围 `[-1, 1]`，默认 `0.0`；结构继续带 `#[serde(default)]`，`is_identity()` 覆盖全部 8 个字段；新增 `pub fn needs_anchor(&self) -> bool`（四项任一非 0）。既有四项范围仍为 `[0, 1]`。
- 新增公开类型与函数（`src/engine/body.rs`，依赖 `super::face::Face`）：
  - `pub struct NeckAnchor { pub center_x: f32, pub chin_y: f32, pub face_width: f32, pub face_height: f32 }`（`Debug/Clone/Copy/PartialEq`）。
  - `pub fn neck_anchor(face: &Face) -> Option<NeckAnchor>`：`center_x = face.x + 0.5·face.width`、`chin_y = face.y + face.height`；`face.width <= 0 || face.height <= 0` 时返回 `None`。
  - `body_warp_displacement(px, py, shape, bounds, anchor: Option<NeckAnchor>) -> [f32; 2]` 与 `apply_body_shape(image, shape, mask, anchor: Option<NeckAnchor>) -> RgbaImage` 增加末位参数；`anchor` 为 `None` 时新四项位移恒为 0，既有四项不受影响。
- 新增 20 个公开常量（`fw`/`fh` 为锚点人脸宽高，纵向坐标相对 `chin_y`）：
  - 颈部：`NECK_OFFSET_X = 0.34`（fw）、`NECK_CENTER_Y = 0.22`（fh）、`NECK_RADIUS_X = 0.34`（fw）、`NECK_RADIUS_Y = 0.30`（fh）、`NECK_AMOUNT = 0.10`（fw）。
  - 肩宽：`SHOULDER_OFFSET_X = 1.15`（fw）、`SHOULDER_CENTER_Y = 0.95`（fh）、`SHOULDER_RADIUS_X = 0.60`（fw）、`SHOULDER_RADIUS_Y = 0.60`（fh）、`SHOULDER_AMOUNT = 0.20`（fw）。
  - 斜方肌：`TRAPEZIUS_OFFSET_X = 0.75`（fw）、`TRAPEZIUS_CENTER_Y = 0.62`（fh）、`TRAPEZIUS_RADIUS_X = 0.50`（fw）、`TRAPEZIUS_RADIUS_Y = 0.36`（fh）、`TRAPEZIUS_AMOUNT = 0.08`（fh）。
  - 手臂：`ARM_OFFSET_X = 1.05`（fw）、`ARM_CENTER_Y = 2.00`（fh）、`ARM_RADIUS_X = 0.50`（fw）、`ARM_RADIUS_Y = 1.05`（fh）、`ARM_AMOUNT = 0.14`（fw）。
- 位移规则（沿用既有 `falloff(v) = (1 − v)²`（`v >= 1` 取 0）；每项左右成对椭圆支撑，中心 `(center_x ± OFFSET_X·fw, chin_y + CENTER_Y·fh)`，半径 `rx = RADIUS_X·fw`、`ry = RADIUS_Y·fh`，`amount = AMOUNT·(fw 或 fh)·参数值`）：
  - 颈部 / 手臂：左支撑 `out.x += amount·falloff(v_L)`、右支撑 `out.x -= amount·falloff(v_R)`（正值向身体中轴内收），不产生纵向位移。
  - 肩宽：左支撑 `out.x -= amount·falloff(v_L)`、右支撑 `out.x += amount·falloff(v_R)`（正值向外扩），不产生纵向位移。
  - 斜方肌：左右支撑均为纵向 `out.y += amount·falloff(v)`（正值下压、负值上提），不产生横向位移。
- 校验：既有四项越界文案保持 `{name} {value} 超出允许范围 [0, 1]`；新四项文案 `{name} {value} 超出允许范围 [-1, 1]`（名称「颈部强度」「肩宽强度」「斜方肌强度」「手臂强度」）；非有限值仍返回「美体参数必须是有限数值」。

**会话（`src/engine/session.rs`）**

- 既有顺序不变（`set_body` 校验、`apply_body_shape` 仍排在脸型变形之后、背景虚化之前）；渲染美体时若 `params.body.needs_anchor()` 为真，复用本帧的人脸检测结果取最大人脸构造 `NeckAnchor`；未检测到人脸时以 `None` 调用，新四项静默不生效、不报错。

**界面（`src/ui/body_bar.rs`、`src/ui/control_row.rs`、`src/app.rs`）**

- `ValueField` 新增四个变体 `BodyNeck`、`BodyShoulders`、`BodyTrapezius`、`BodyArms`，顺序排在 `BodyLongLegs` 之后、`MakeupLipstick` 之前；id 分别为 `body-neck`、`body-shoulders`、`body-trapezius`、`body-arms`；label 为「颈部」「肩宽」「斜方肌」「手臂」；`value_range` 均为 `(-1.0, 1.0, 0.05)`。
- 美体页签从上到下依次渲染 8 行滑块：瘦身、瘦腰、瘦腿、长腿（无符号 0–1）与颈部、肩宽、斜方肌、手臂（有符号 -1–1），末尾「重置」按钮（`body-reset`）不变；新四项复用脸型页签的 `fraction_from_signed` / `signed_from_fraction` / `format_signed`。
- `App::field_value`、`App::value_from_fraction`、`App::apply_field` 同步映射新字段，`apply_field` 仍走 `App::set_body`。

**MCP（`src/mcp/tools.rs`、`src/mcp/executor.rs`）**

- `AdjustBodyParams` 新增 `neck`、`shoulders`、`trapezius`、`arms: f32`，全部必填（不加 `#[serde(default)]`），带 `[-1, 1]` 范围标注；`params_json` 的 `body` 对象与 `execute_adjust_body` 构造同步输出/写入 8 个字段。
- `adjust_body` 工具描述补充四项新参数的范围与方向；工具数量保持 23；错误前缀「美体调整失败：」不变。

**参数序列化与兼容性**

- `get_image_state` 与 `adjust_body` 的 `before`/`after` 中 `body` 对象包含全部 8 个键（新键默认 0.0）。
- 旧草稿/旧配方 JSON 缺少新字段时按 0 恢复；新四项为 0 时，既有四项的位移结果与 v0.2.19 完全一致。

### 2.47 妆容增强（v0.2.21）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-MAKEUP-01 | 双眼皮 | 妆容新增「双眼皮」绝对参数（0–1，双眼上方窄椭圆压暗形成上睑褶皱） | P0 |
| F-MAKEUP-02 | 眉毛 | 新增「眉毛」绝对参数（0–1，双眼上方椭圆压暗，眉毛像素与周围皮肤同时加深） | P0 |
| F-MAKEUP-03 | 鼻影 | 新增「鼻影」绝对参数（0–1，鼻梁两侧成对窄椭圆压暗） | P0 |
| F-MAKEUP-04 | 发际线阴影 | 新增「发际线阴影」绝对参数（0–1，额头上缘发际线处椭圆压暗） | P0 |
| F-MAKEUP-05 | 美瞳 | 新增「美瞳」绝对参数（0–1，双眼虹膜椭圆内暗像素向镜片色混色） | P0 |
| F-MAKEUP-06 | 界面与 MCP | 妆容页签扩到 10 行滑块；`adjust_makeup` 扩到 10 个必填字段；一键妆容预设包含新五项；旧草稿/旧参数缺省为 0 | P0 |

**引擎（`src/engine/makeup.rs`）**

- `Makeup` 新增 5 个公开字段：`double_eyelid`（双眼皮）、`brows`（眉毛）、`nose_shadow`（鼻影）、`hairline_shadow`（发际线阴影）、`contacts`（美瞳），均为 `f32`，允许范围 `[0, 1]`，默认 `0.0`；结构继续带 `#[serde(default)]`，`is_identity()` 与 `validate_makeup` 覆盖全部 10 个字段。
- 新增 5 个预设常量：`PRESET_DOUBLE_EYELID = 0.35`、`PRESET_BROWS = 0.30`、`PRESET_NOSE_SHADOW = 0.25`、`PRESET_HAIRLINE_SHADOW = 0.20`、`PRESET_CONTACTS = 0.30`；`Makeup::preset()` 的既有五项不变，并纳入这五项。内置配方的 `Makeup` 五项新字段保持 `0.0`，既有配方效果不变。
- 新增公开常量（`d` 为眼距，`w`/`h` 为人脸框宽高）：
  - 双眼皮：`EYELID_OFFSET_Y = 0.20`（d）、`EYELID_RX = 0.30`（d）、`EYELID_RY = 0.07`（d）、`EYELID_FACTOR = 0.45`。
  - 眉毛：`BROW_OFFSET_Y = 0.34`（d）、`BROW_RX = 0.36`（d）、`BROW_RY = 0.12`（d）、`BROW_FACTOR = 0.50`。
  - 鼻影：`NOSE_SHADOW_OFFSET_X = 0.16`（d）、`NOSE_SHADOW_RX = 0.06`（d）、`NOSE_SHADOW_RY = 0.38`（d）、`NOSE_SHADOW_FACTOR = 0.35`。
  - 发际线阴影：`HAIRLINE_X = 0.50`（w）、`HAIRLINE_Y = 0.08`（h）、`HAIRLINE_RX = 0.42`（w）、`HAIRLINE_RY = 0.09`（h）、`HAIRLINE_FACTOR = 0.35`。
  - 美瞳：`CONTACTS_RX = 0.11`（d）、`CONTACTS_RY = 0.11`（d）、`CONTACTS_COLOR = [90, 110, 140]`、`CONTACTS_FACTOR = 0.55`。
  - 暗像素门控：`DARK_LOW = 70.0`、`DARK_HIGH = 150.0`。
- 几何（沿用既有 `ellipse_weight`（`falloff(v) = (1 − v)²`，`v >= 1` 取 0）、多椭圆取最大、每脸求和后钳制到 `0..=1`）：
  - 双眼皮：每眼一个椭圆 `[e.x, e.y - 0.20·d, 0.30·d, 0.07·d]`。
  - 眉毛：每眼一个椭圆 `[e.x, e.y - 0.34·d, 0.36·d, 0.12·d]`。
  - 鼻影：鼻梁两侧一对椭圆 `[nose.x - 0.16·d, (e0.y + nose.y)/2, 0.06·d, 0.38·d]` 与 `[nose.x + 0.16·d, 同一 y, 0.06·d, 0.38·d]`。
  - 发际线阴影：`[face.x + 0.50·w, face.y + 0.08·h, 0.42·w, 0.09·h]`。
  - 美瞳：每眼一个椭圆 `[e.x, e.y, 0.11·d, 0.11·d]`。
- 暗像素权重：`luma = 0.299·r + 0.587·g + 0.114·b`，`dark = ((DARK_HIGH − luma) / (DARK_HIGH − DARK_LOW)).clamp(0, 1)`（`luma <= 70` 取 1，`>= 150` 取 0）。
- 门控与混色：
  - 既有五项与双眼皮、鼻影、发际线阴影：权重 `w = 椭圆权重 × skin`（沿用 `soft_skin_weight`）。
  - 眉毛：`w = 椭圆权重 × max(skin, dark)`，使暗色眉毛像素与周围皮肤都被加深。
  - 美瞳：`w = 椭圆权重 × dark`，**不受皮肤门控**，使虹膜暗像素可被染色而巩膜（亮像素）与周围皮肤不受影响。
  - 每个像素都要计算各项权重；仅当十项的有效权重（`w × 强度`）全为 0 时才跳过。不得在 `skin <= 0` 时提前 `continue`。
  - 双眼皮、眉毛、鼻影、发际线阴影：压暗 `color[c] *= 1 − w·s·FACTOR`。
  - 美瞳：混色 `color[c] += (CONTACTS_COLOR[c] − color[c]) · w·s·CONTACTS_FACTOR`。
  - alpha 通道保持不变。
- 数值约定（基准 `FACE x=20,y=10,w=40,h=48`，眼 `(30,30)/(50,30)`，`d=20`，鼻 `(40,38)`，嘴 `(33,50)/(47,50)`；皮肤 `SKIN = [210,160,140]`，`soft_skin_weight = 1`）：
  - 双眼皮 `+1`：`(30,26)`、`(50,26)` 权重 1，`SKIN` 压暗为约 `[116, 88, 77]`；眼中心 `(30,30)`、嘴 `(40,50)` 不变。
  - 眉毛 `+1`：`(30,23)`、`(50,23)` 权重约 0.9862，皮肤压暗约 49%；暗眉毛像素 `[60,45,35]` 同样被压暗；`(30,26)`、`(30,30)`、`(40,50)` 不变。
  - 鼻影 `+1`：`(37,34)`、`(43,34)` 权重约 0.9452，压暗约 33%；鼻梁中线 `(40,34)`、鼻尖 `(40,38)`、嘴 `(40,50)` 不变。
  - 发际线阴影 `+1`：`(40,14)` 权重约 0.9973，压暗约 35%；`(40,20)`、`(40,50)` 不变。
  - 美瞳 `+1`：`(30,30)` 的暗虹膜 `[40,30,25]` 混色为约 `[68, 74, 88]`（`dark = 1`、权重 1）；白色 `[255,255,255]` 与皮肤 `SKIN` 不变。
- **质量不变量**：
  - 新五项为 0 时，既有五项的输出与 v0.2.20 完全一致。
  - 双眼皮、眉毛、鼻影、发际线阴影只做压暗（每通道乘数 `<= 1`），且椭圆支撑外像素零变化；四者互不牵动（各自的隔离测试点不变）。
  - 美瞳只作用于椭圆内暗像素（`luma >= DARK_HIGH` 权重为 0），不改变非暗像素与全部 alpha。
  - 新五项各 `+1` 时，保护点（嘴中点 `(40,50)`、鼻尖 `(40,38)`、眼中心 `(30,30)` 等各自不受影响的点）保持不变。
  - 无人脸或图像空时与原图一致；跨脸权重照旧求和并钳制到 `0..=1`。

**界面（`src/ui/makeup_bar.rs`、`src/ui/control_row.rs`、`src/app.rs`）**

- `ValueField` 新增五个变体 `MakeupDoubleEyelid`、`MakeupBrows`、`MakeupNoseShadow`、`MakeupHairlineShadow`、`MakeupContacts`，顺序排在 `MakeupHighlight` 之后、`BackgroundBlur` 之前；id 分别为 `makeup-double-eyelid`、`makeup-brows`、`makeup-nose-shadow`、`makeup-hairline-shadow`、`makeup-contacts`；label 为「双眼皮」「眉毛」「鼻影」「发际线阴影」「美瞳」；`value_range` 均为 `(0.0, 1.0, 0.05)`。
- 妆容页签从上到下依次渲染 10 行滑块：口红、腮红、眼影、修容、高光、双眼皮、眉毛、鼻影、发际线阴影、美瞳，末尾「一键妆容」（`makeup-preset`）与「重置」（`makeup-reset`）按钮保持独占一行；新五行复用 `fraction_from_unit` / `unit_from_fraction` / `format_unit`。
- `App::field_value`、`App::value_from_fraction`、`App::apply_field` 同步映射新字段，`apply_field` 仍走 `App::set_makeup`。

**MCP（`src/mcp/tools.rs`、`src/mcp/executor.rs`）**

- `AdjustMakeupParams` 新增 `double_eyelid`、`brows`、`nose_shadow`、`hairline_shadow`、`contacts: f32`，全部必填（不加 `#[serde(default)]`），并带 `#[schemars(range(min = 0.0, max = 1.0))]` 范围标注；`params_json` 的 `makeup` 对象与 `execute_adjust_makeup` 构造同步输出/写入 10 个字段。
- `adjust_makeup` 工具描述补充五项新参数与方向：双眼皮（0–1）、眉毛（0–1）、鼻影（0–1）、发际线阴影（0–1）、美瞳（0–1）；十个参数均为必填的绝对参数。工具数量保持 23；错误前缀「妆容调整失败：」不变；缺字段仍报「参数解析失败」。

**参数序列化**

- `get_image_state` 与 `adjust_makeup` 的 `before`/`after` 中 `makeup` 对象包含全部 10 个键（新键默认 0.0）；旧草稿/旧配方 JSON 缺少新字段时按 0 恢复。

### 2.48 皮肤细节（v0.2.22）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-SKIN-01 | 黑眼圈 | 美颜新增「黑眼圈」绝对参数（0–1，双眼下方椭圆内偏暗皮肤提亮） | P0 |
| F-SKIN-02 | 法令纹 | 新增「法令纹」绝对参数（0–1，鼻尖至左右嘴角连线中点的成对椭圆内偏暗皮肤提亮） | P0 |
| F-SKIN-03 | 颈纹 | 新增「颈纹」绝对参数（0–1，下巴下方颈部椭圆内偏暗皮肤提亮） | P0 |
| F-SKIN-04 | 肤色均匀 | 新增「肤色均匀」绝对参数（0–1，全图皮肤蒙版加权平均色度向均值混合） | P0 |
| F-SKIN-05 | 油光控制 | 新增「油光控制」绝对参数（0–1，高亮度皮肤压暗） | P0 |
| F-SKIN-06 | 界面与 MCP | 美颜页签扩到 9 行滑块；`adjust_beauty` 扩到 9 个必填字段；一键美颜预设包含新五项；旧草稿/旧参数缺省为 0 | P0 |

**引擎（`src/engine/beauty.rs`）**

- `SkinBeauty` 新增 5 个公开字段：`dark_circles`（黑眼圈）、`nasolabial`（法令纹）、`neck_lines`（颈纹）、`even_tone`（肤色均匀）、`oil_control`（油光控制），均为 `f32`，允许范围 `[0, 1]`，默认 `0.0`；结构继续带 `#[serde(default)]`，`is_identity()` 与 `validate_beauty` 覆盖全部 9 个字段。
- 新增 `SkinBeauty::needs_faces(&self) -> bool`：`dark_circles`、`nasolabial`、`neck_lines` 任一非 0 时返回 `true`；其余字段不需要人脸。
- 新增 5 个预设常量：`PRESET_DARK_CIRCLES = 0.35`、`PRESET_NASOLABIAL = 0.30`、`PRESET_NECK_LINES = 0.25`、`PRESET_EVEN_TONE = 0.30`、`PRESET_OIL_CONTROL = 0.25`；`SkinBeauty::preset()` 的既有四项不变，并纳入这五项。内置配方的 `SkinBeauty` 五项新字段保持 `0.0`，既有配方效果不变。
- `apply_beauty` 签名改为 `apply_beauty(image: &RgbaImage, beauty: &SkinBeauty, faces: &[Face]) -> RgbaImage`；新增五项在既有 smooth → blemish → whiten → tone 之后依次执行：dark_circles → nasolabial → neck_lines → even_tone → oil_control。`faces` 为空时三项基于人脸的特征跳过（不报错），其余照常。
- `src/engine/session.rs` 的 beauty 步骤仅在 `beauty.needs_faces()` 时先调用 `detect_faces` 并把结果传入（检测失败按无人脸处理）；既有妆容/脸型的人脸检测位置与行为不变。

**常量与几何（`d` 为眼距，`w`/`h` 为人脸框宽高；基准 `FACE`：`x=16,y=8,w=32,h=40`、眼 `(24,20)/(40,20)`、`d=16`、鼻 `(32,26)`、嘴 `(26,38)/(38,38)`）**

- 暗区门控：`DETAIL_DARK_LOW = 70.0`、`DETAIL_DARK_HIGH = 170.0`，`dark = ((170 − luma) / (170 − 70)).clamp(0, 1)`（`luma` 为像素 BT.601 亮度）。
- 提亮型三项（`l` 为 YCbCr 亮度，`mask` 为羽化后的皮肤蒙版权重）：`mix = (strength × ellipse_weight × mask × dark × FACTOR).clamp(0, 1)`，`new_l = l + (255 − l) × mix`，Cb/Cr 按 `new_l / l` 等比缩放（同美白），alpha 保持。
- 黑眼圈：每眼椭圆 `[e.x, e.y + 0.25·d, 0.30·d, 0.14·d]`（`DARK_CIRCLE_OFFSET_Y = 0.25`、`DARK_CIRCLE_RX = 0.30`、`DARK_CIRCLE_RY = 0.14`、`DARK_CIRCLE_FACTOR = 0.35`）；两侧取最大权重。
- 法令纹：两侧中心为鼻尖与左右嘴角连线中点（基准 `(29,32)` 与 `(35,32)`），椭圆 `[cx, cy, 0.18·d, 0.24·d]`（`NASOLABIAL_RX = 0.18`、`NASOLABIAL_RY = 0.24`、`NASOLABIAL_FACTOR = 0.30`）。
- 颈纹：椭圆 `[face.x + 0.50·w, face.y + 1.25·h, 0.42·w, 0.18·h]`（基准中心 `(32,58)`；`NECK_LINES_CENTER_X = 0.50`、`NECK_LINES_CENTER_Y = 1.25`、`NECK_LINES_RX = 0.42`、`NECK_LINES_RY = 0.18`、`NECK_LINES_FACTOR = 0.25`）。
- 肤色均匀：`EVEN_TONE_FACTOR = 0.50`；在全图皮肤蒙版上按 `mask` 加权求平均 Cb/Cr（`mean_cb = Σ(mask·cb) / Σmask`，`mean_cr` 同；`Σmask` 为 0 时跳过），逐像素 `new_cb = cb + (mean_cb − cb) × strength × mask × 0.50`（Cr 同），亮度不变。
- 油光控制：`OIL_THRESHOLD = 190.0`、`OIL_FACTOR = 0.60`；仅当 `l > 190` 时 `new_l = l − (l − 190) × strength × mask × 0.60`，Cb/Cr 按 `new_l / l` 等比缩放，`l <= 190` 不变。

**数值约定（`SKIN_DARK = [160,120,100]`，`y = 129.68`、`dark = 0.4032`、`soft_skin_weight = 1`；`SKIN = [210,160,140]`、`luma = 172.67`）**

- 黑眼圈 `+1`：`(24,24)`（中心）→ `[182,136,114]`；`(24,25)` 权重 0.641123 → `[174,130,109]`；`+0.5` 中心 → `[171,128,107]`；眼中心 `(24,20)/(40,20)`、鼻尖 `(32,26)`、嘴角 `(26,38)/(38,38)`、嘴中点 `(32,38)`、下巴 `(32,48)` 不变；亮皮肤 `[210,160,140]`（`dark = 0`）不变。
- 法令纹 `+1`：`(29,32)` 与 `(35,32)` → `[179,134,112]`；`(29,33)` 权重 0.868965 → `[176,132,110]`；`(29,34)` 权重 0.531051 → `[170,127,106]`；`(29,35)` 权重 0.151826 → `[163,122,102]`；鼻尖 `(32,26)`、嘴角 `(26,38)/(38,38)`、嘴中点 `(32,38)` 不变。
- 颈纹 `+1`：`(32,58)` → `[176,132,110]`；`(32,56)/(32,60)` 权重 0.851633 → `[173,130,108]`；`(24,58)` 权重 0.416918 → `[166,125,104]`；`(32,61)` 权重 0.682919 → `[171,128,107]`；下巴 `(32,48)`、嘴 `(32,38)` 不变。
- 肤色均匀 `+1`：8×8 左右两半 `[210,160,140,255]` 与 `[200,150,120,255]` → 左 `[210,160,138]`、右 `[200,150,122]`；Cb 差 5.0000 → 2.5000，Cr 差 0.8131 → 0.4066，亮度不变。
- 油光控制 `+1`：`[250,220,205]`（`l = 227.26`）→ `[225,198,185]`；`+0.5` → `[238,209,195]`；`[210,160,140]`（`l = 172.67`）与 `[220,180,160]`（`l = 189.68`）不变；灰 `[220,220,220]` 非皮肤不变。

**质量不变量**

- 新五项为 0 时，既有四项（磨皮/祛斑/美白/肤色）输出与 v0.2.21 完全一致；`needs_faces()` 为 false 时不触发人脸检测。
- 三项人脸特征只在各自椭圆内生效、互不牵动（隔离点：黑眼圈中心 `(24,24)`、法令纹中心 `(29,32)`、颈纹中心 `(32,58)` 在其余两项 `+1` 时不变）；支撑外像素零变化。
- 提亮三项 `new_l >= l`、油光控制 `new_l <= l`，Cb/Cr 按亮度比例缩放；非皮肤像素逐字节不变，所有 alpha 保持。
- 无人脸（`faces` 为空）时黑眼圈/法令纹/颈纹零变化，其余五项（含肤色均匀、油光控制）照常生效；图像为空或恒等参数时原样返回。

**界面（`src/ui/beauty_bar.rs`、`src/ui/control_row.rs`、`src/app.rs`）**

- `ValueField` 新增五个变体 `BeautyDarkCircles`、`BeautyNasolabial`、`BeautyNeckLines`、`BeautyEvenTone`、`BeautyOilControl`，顺序排在 `BeautyBlemish` 之后、`FaceSlim` 之前；id 分别为 `beauty-dark-circles`、`beauty-nasolabial`、`beauty-neck-lines`、`beauty-even-tone`、`beauty-oil-control`；label 为「黑眼圈」「法令纹」「颈纹」「肤色均匀」「油光控制」；`value_range` 均为 `(0.0, 1.0, 0.05)`。
- 美颜页签从上到下依次渲染 9 行滑块：磨皮、美白、肤色、祛斑、黑眼圈、法令纹、颈纹、肤色均匀、油光控制，末尾「一键美颜」（`beauty-preset`）与「重置」（`beauty-reset`）按钮保持独占一行；新五行复用 `fraction_from_beauty` / `beauty_from_fraction` / `format_beauty`。
- `App::field_value`、`App::value_from_fraction`、`App::apply_field` 同步映射新字段，`apply_field` 仍走 `App::set_beauty`。

**MCP（`src/mcp/tools.rs`、`src/mcp/executor.rs`）**

- `AdjustBeautyParams` 新增 `dark_circles`、`nasolabial`、`neck_lines`、`even_tone`、`oil_control: f32`，全部必填（不加 `#[serde(default)]`），并带 `#[schemars(range(min = 0.0, max = 1.0))]` 范围标注；`params_json` 的 `beauty` 对象与 `execute_adjust_beauty` 构造同步输出/写入 9 个字段。
- `adjust_beauty` 工具描述补充五项新参数：黑眼圈（0–1）、法令纹（0–1）、颈纹（0–1）、肤色均匀（0–1）、油光控制（0–1）；九个参数均为必填的绝对参数。工具数量保持 23；错误前缀「美颜调整失败：」不变；缺字段仍报「参数解析失败」。

**参数序列化**

- `get_image_state` 与 `adjust_beauty` 的 `before`/`after` 中 `beauty` 对象包含全部 9 个键（新键默认 0.0）；旧草稿/旧配方 JSON 缺少新字段时按 0 恢复。

**测试契约**

- 新增 `tests/skin_detail_test.rs`（10 个测试）：默认/预设/serde 缺省、越界与 NaN 校验、黑眼圈/法令纹/颈纹/肤色均匀/油光控制各自的目标点与隔离点、无人脸跳过三项、非皮肤与 alpha 保持、新五项互不牵动。
- 新增 `tests/mcp_skin_detail_test.rs`（3 个测试）：九字段 schema（含 `minimum`/`maximum` 与 `required`）、九字段应用后状态一致且油光控制渲染可见、越界拒绝且参数不变、缺字段报解析失败。
- 新增 `tests/ui_skin_detail_test.rs`（3 个测试）：五控件 id/label/range/顺序（紧跟 `BeautyBlemish`）、滑块换算复用、9 行面板高度与宽度不变式。
- 既有测试同步预改：`tests/beauty_engine_test.rs` 的 8 处 `apply_beauty` 调用补 `&[]`、默认/边界字面量与预设断言；`tests/beauty_mask_repair_test.rs` 的 3 处调用补 `&[]` 与全字段字面量；`tests/recipe_test.rs`、`tests/drafts_test.rs` 的全字段字面量；`tests/mcp_beauty_test.rs` 的九字段 JSON 与字段循环；`tests/ui_beauty_bar_test.rs` 的 `panel_height(4)` 改 `panel_height(9)`。测试基线由 827 增至 843。

### 2.49 智能与预设（v0.2.23）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-SMART-01 | 脸型五官推荐 | 引擎按人脸框与 5 关键点比例计算 7 项脸型参数建议值（slim_face、eye_spacing、forehead_height、chin、nose_length、philtrum、lips），量化到 0.05 并钳在允许范围内 | P0 |
| F-SMART-02 | 推荐应用 | 脸型页签新增「智能推荐」按钮，对当前渲染结果中面积最大的人脸给出建议值并合并到当前脸型（只覆盖 7 个推荐字段，其余字段保留），一次历史可撤销 | P0 |
| F-SMART-03 | MCP 推荐输出 | `detect_faces` 返回的每个 face 对象新增 `recommendation`（22 个脸型字段的完整建议值，推荐字段为建议值、其余 0.0），工具数量仍为 23 | P0 |
| F-SMART-04 | 更多一键风格 | 内置配方新增「清新」（fresh）、「复古」（retro）、「冷艳」（cool）三个，`RecipeId::ALL` 扩到 8 个；配方页签、批量处理与 MCP `apply_recipe` 自动支持 | P0 |
| F-SMART-05 | 自定义配方保存 | 配方页签新增配方名称输入、「保存当前配方」与自定义配方列表（套用/删除），持久化到 `recipes.json`（最多 50 条），文件缺失或损坏按空处理 | P0 |

**引擎：脸型五官推荐（新增 `src/engine/recommend.rs`）**

- 新增常量（`d` 为眼距，`w`/`h` 为人脸框宽高）：`RECOMMEND_STEP = 0.05`、`RECOMMEND_ASPECT_TARGET = 0.72`、`RECOMMEND_ASPECT_SPAN = 0.18`、`RECOMMEND_EYE_SPACING_TARGET = 0.42`、`RECOMMEND_EYE_SPACING_SPAN = 0.16`、`RECOMMEND_EYE_HEIGHT_TARGET = 0.36`、`RECOMMEND_EYE_HEIGHT_SPAN = 0.12`、`RECOMMEND_CHIN_TARGET = 0.26`、`RECOMMEND_CHIN_SPAN = 0.12`、`RECOMMEND_NOSE_RATIO_TARGET = 0.55`、`RECOMMEND_NOSE_RATIO_SPAN = 0.25`、`RECOMMEND_PHILTRUM_TARGET = 0.17`、`RECOMMEND_PHILTRUM_SPAN = 0.12`、`RECOMMEND_MOUTH_WIDTH_TARGET = 0.38`、`RECOMMEND_MOUTH_WIDTH_SPAN = 0.20`。
- 测量（`e0/e1` 双眼、`nose` 鼻尖、`m0/m1` 两嘴角；`eye_y = (e0.y + e1.y)/2`、`mouth_y = (m0.y + m1.y)/2`）：`aspect = w/h`、`eye_spacing = d/w`、`eye_height = (eye_y − face.y)/h`、`nose_ratio = (nose.y − eye_y)/(mouth_y − eye_y)`、`philtrum = (mouth_y − nose.y)/h`、`chin = (face.y + h − mouth_y)/h`、`mouth_width = |m1 − m0|/w`。
- 公式与钳制：`slim_face = clamp((aspect − 0.72)/0.18, 0, 1)`；`eye_spacing = clamp((0.42 − eye_spacing)/0.16, -1, 1)`；`forehead_height = clamp((0.36 − eye_height)/0.12, -1, 1)`；`chin = clamp((0.26 − chin)/0.12, -1, 1)`；`nose_length = clamp((0.55 − nose_ratio)/0.25, -1, 1)`；`philtrum = clamp((philtrum − 0.17)/0.12, -1, 1)`；`lips = clamp((0.38 − mouth_width)/0.20, -1, 1)`。所有结果按 `RECOMMEND_STEP` 就近取整（`(value/0.05).round() × 0.05`，再取两位小数，零值规范为 `0.0`）。
- `pub fn recommend_face_shape(face: &Face) -> FaceShape`：只填充上述 7 项，其余 15 项为 0；`w <= 1e-3 || h <= 1e-3 || d <= 1e-3 || mouth_y − eye_y <= 1e-3` 时返回 `FaceShape::default()`（退化人脸全 0）。
- `pub fn merge_recommendation(current: FaceShape, recommended: &FaceShape) -> FaceShape`：返回 `current` 的副本，仅用 `recommended` 覆盖 7 个推荐字段，其余 15 个字段保持 `current`。
- `src/engine/mod.rs` 注册 `pub mod recommend;` 并导出 `recommend_face_shape`、`merge_recommendation` 及常量（测试可用 `rustps::engine::recommend::*` 或 `rustps::engine::recommend_face_shape`）。

**推荐数值约定（基准 `FACE`：`x=20,y=10,w=40,h=48`、关键点 `[[30,30],[50,30],[40,38],[33,50],[47,50]]`，`d = 20`）**

- 基准人脸：`slim_face = 0.65`、`eye_spacing = -0.50`、`forehead_height = -0.45`、`chin = 0.80`、`nose_length = 0.60`、`philtrum = 0.65`、`lips = 0.15`。
- 宽脸 `w=48,h=40` → `slim_face = 1.00`；窄脸 `w=30,h=48` → `slim_face = 0.00`。
- 宽眼距（眼 `(22,30)/(58,30)`，`d = 36`）→ `eye_spacing = -1.00`；窄眼距（眼 `(34,30)/(46,30)`，`d = 12`）→ `eye_spacing = 0.75`。
- 眼线 `y=26`、嘴角 `y=46` → `forehead_height = 0.20`、`chin = 0.10`；鼻尖 `(40,44)` → `nose_length = -0.60`、`philtrum = -0.40`；嘴角 `(27,50)/(47,50)`（嘴宽 20）→ `lips = -0.60`。
- 退化人脸（`width = 0`、眼距 0 或 `mouth_y <= eye_y`）→ 全部 0；极端比例（`w=400,h=10`）各项钳在 `[-1, 1]`：`slim_face = 1.00`、`eye_spacing = 1.00`、`forehead_height = -1.00`、`chin = 1.00`、`nose_length = 0.60`、`philtrum = 1.00`、`lips = 1.00`，且 `validate_face_shape` 通过。

**引擎：内置配方扩展（`src/engine/recipe.rs`）**

- `RecipeId` 新增 `Fresh`、`Retro`、`Cool`：id 为 `fresh`、`retro`、`cool`，label 为「清新」「复古」「冷艳」；`RecipeId::ALL` 顺序为 Natural、Refined、Sweet、Contour、Studio、Fresh、Retro、Cool（共 8 个）；`from_id` 同步识别三个新 id。
- `Recipe` 增加 `Serialize, Deserialize` 与 `#[serde(default)]`（自定义配方 JSON 持久化需要；旧配方 JSON 缺字段按 0 恢复）。
- 新配方数值（未列出的字段一律 0.0）：
  - 清新（Fresh）：美颜 smooth 0.35、whiten 0.35、tone 0.05、blemish 0.25、even_tone 0.15、oil_control 0.10；脸型 slim_face 0.20、big_eyes 0.20、slim_nose 0.15、inner_corner 0.05、outer_corner 0.05、aegyo_sal 0.05、nose_width -0.05、mouth_corner 0.05、lips 0.05；美体 slim_body 0.15、slim_waist 0.15、slim_legs 0.10、long_legs 0.10；妆容 lipstick 0.35、blush 0.30、eyeshadow 0.15、contour 0.10、highlight 0.20、double_eyelid 0.20、brows 0.20、nose_shadow 0.10、hairline_shadow 0.05、contacts 0.10；虚化 strength 0.30。
  - 复古（Retro）：美颜 smooth 0.40、whiten 0.10、tone 0.15、blemish 0.30、even_tone 0.10；脸型 slim_face 0.30、big_eyes 0.10、slim_nose 0.10、chin 0.05、brows 0.05、mouth_corner 0.10、lips 0.10；美体 slim_body 0.20、slim_waist 0.25、slim_legs 0.15、long_legs 0.10；妆容 lipstick 0.50、blush 0.25、eyeshadow 0.30、contour 0.35、highlight 0.25、brows 0.25、nose_shadow 0.15、hairline_shadow 0.10；虚化 strength 0.25。
  - 冷艳（Cool）：美颜 smooth 0.45、whiten 0.30、tone -0.15、blemish 0.35、dark_circles 0.10、even_tone 0.10、oil_control 0.15；脸型 slim_face 0.45、big_eyes 0.20、slim_nose 0.25、chin 0.10、cheekbones 0.20、jawline 0.15、inner_corner 0.05、outer_corner 0.10、nose_width -0.10、mouth_corner -0.05、brows 0.10；美体 slim_body 0.25、slim_waist 0.30、slim_legs 0.20、long_legs 0.15；妆容 lipstick 0.60、blush 0.15、eyeshadow 0.45、contour 0.50、highlight 0.30、double_eyelid 0.30、brows 0.30、nose_shadow 0.30、hairline_shadow 0.15、contacts 0.25；虚化 strength 0.40。
- 既有 5 个配方数值不变；新配方全部通过 `Recipe::validate`，且非恒等。

**引擎：自定义配方存储（新增 `src/recipe_store.rs`）**

- 常量：`RECIPES_FILE_NAME = "recipes.json"`、`MAX_CUSTOM_RECIPES = 50`、`DEFAULT_RECIPE_NAME_PREFIX = "自定义 "`、`MAX_RECIPE_NAME_CHARS = 24`。
- `CustomRecipe { id: String, name: String, recipe: Recipe, updated_at: u64 }`（`Default`、`Serialize`、`Deserialize`，`#[serde(default)]`）；`CustomRecipeStore { recipes: Vec<CustomRecipe> }`（`Default`、`Serialize`、`Deserialize`，`#[serde(default)]`）。
- 方法：`next_number() -> usize`（解析既有 `custom-<n>` 的最大 n + 1，无则 1）；`next_id() -> String`（`custom-{n}`）；`upsert(recipe)`（同 id 替换，否则追加；超过 50 条时丢弃 `updated_at` 最小、同时间按 id 升序最前的一条）；`get(id) -> Option<&CustomRecipe>`；`remove(id) -> bool`；`sorted() -> Vec<&CustomRecipe>`（`updated_at` 降序、同值按 id 升序）；`is_empty() -> bool`。
- 自由函数：`default_recipe_name(number) -> String`（`"自定义 {number}"`）；`normalize_recipe_name(name, number) -> String`（去首尾空白、按字符截断到 24 个字符；结果为空则回退 `default_recipe_name(number)`）；`recipes_path_for(platform, env) -> Option<PathBuf>`（与 `drafts_path_for` 同规则：Windows `%APPDATA%/RustPS/recipes.json`；Other `$XDG_CONFIG_HOME/rustps/recipes.json`（须为绝对路径）否则 `$HOME/.config/rustps/recipes.json`；环境变量为空或缺失返回 `None`）；`recipes_path() -> Option<PathBuf>`；`load_from(path) -> CustomRecipeStore`（文件缺失、损坏或格式不符均返回空集合，不 panic）；`save_to(path, &store) -> io::Result<()>`（自动创建父目录，pretty JSON 写盘）。
- `src/lib.rs` 注册 `pub mod recipe_store;`。

**界面（`src/ui/face_shape_bar.rs`、`src/ui/recipe_bar.rs`、`src/ui/adjust_bar.rs`、`src/app.rs`）**

- 脸型页签按钮行在「重置」前新增「智能推荐」按钮：`src/ui/face_shape_bar.rs` 新增公开常量 `FACE_RECOMMEND_ID = "face-recommend"`，点击调用 `App::apply_face_recommendation`；按钮顺序 智能推荐 → 重置（`face-reset`），尺寸沿用 `panel_button`；脸型面板行数与高度不变。
- 配方页签：新增公开常量 `RECIPE_SAVE_CUSTOM_ID = "recipe-save-custom"`、`RECIPE_NAME_INPUT_ID = "recipe-name-input"`；函数 `custom_recipe_button_id(id) -> String`（`recipe-{id}`）、`custom_recipe_delete_id(id) -> String`（`recipe-delete-{id}`）；`RECIPE_PANEL_ROWS = RecipeId::ALL.len() + 3`（8 个内置按钮 + 名称输入行 + 保存按钮行 + 重置按钮行 = 11）；`recipe_panel_height(custom_count: usize) -> f32 = panel_height(RECIPE_PANEL_ROWS + custom_count)`；`render(custom: &CustomRecipeStore, name_input: &Entity<TextInput>, palette: &'static Theme, cx: &mut Context<App>)`。
- 配方页签从上到下：8 个内置配方全宽按钮（id `recipe-{id}`，顺序同 `RecipeId::ALL`）→ 自定义配方行（仅当 `custom` 非空；按 `sorted()` 顺序，每行横向排列：套用按钮 id `recipe-{custom.id}`，文案为配方名称，+ 「删除」按钮 id `recipe-delete-{custom.id}`）→ 名称输入行（`name_input.clone()` 全宽，placeholder「配方名称（留空自动命名）」）→ 「保存当前配方」（`recipe-save-custom`）→ 「重置人像」（`recipe-reset`）。
- `adjust_bar::render_panel` 增加参数 `custom_recipes: &CustomRecipeStore`、`recipe_name_input: &Entity<TextInput>`，`AdjustTab::Recipe` 分支传入；`app.rs` 调用处传 `&self.custom_recipes`、`&self.recipe_name_input`。
- `App` 新增字段 `custom_recipes: CustomRecipeStore`、`recipe_name_input: Entity<TextInput>`（`App::new` 中 `recipe_store::recipes_path().map(|path| recipe_store::load_from(&path)).unwrap_or_default()` 载入）。
- `App::apply_face_recommendation(&mut self, cx)`：无会话直接返回；对 `session.render()` 的结果调用 `detect_faces`（失败 → 状态「智能推荐失败：{error}」）；无脸或推荐参数全 0 → 状态「人脸比例无效，无法给出推荐」；取面积最大的人脸 → `recommend_face_shape` → `merge_recommendation(session.params().face_shape, &recommended)` → `session.set_face_shape(merged)`（失败 → 状态「智能推荐失败：{error}」）；有变化时写回预览、`document_revision` 递增并 `autosave_draft()`；成功状态「已应用智能推荐」。
- `App::save_custom_recipe(&mut self, cx)`：无会话 → 状态「尚未打开图片」；从当前 params 构造 `Recipe { beauty, face_shape, body, makeup, background_blur }`，`is_identity()` → 状态「当前人像参数为空，无法保存配方」；编号 `next_number()`、名称 `normalize_recipe_name(输入框文本, number)`、id `next_id()`、`updated_at` 为当前 UNIX 秒；`upsert` 后 `save_to`（失败 → 状态「保存配方失败：{error}」）；清空输入框；成功状态「已保存自定义配方：{name}」。
- `App::apply_custom_recipe(&mut self, id: String, cx)`：按 id 查 `custom_recipes`，不存在 → 状态「配方不存在」；存在则走与 `apply_recipe` 相同的套用流程（`session.apply_recipe(&recipe)`，有变化写回预览并自动保存），成功状态「已套用配方：{name}」，失败「配方设置失败：{error}」。
- `App::delete_custom_recipe(&mut self, id: String, cx)`：`remove` 成功则持久化 `recipes.json` 并状态「已删除自定义配方：{name}」，不存在则忽略。

**MCP（`src/mcp/tools.rs`、`src/mcp/executor.rs`）**

- 工具数量保持 23，不新增工具。
- `detect_faces` 工具描述更新为：「检测当前渲染结果中的人脸，返回人脸框、置信度、5 个关键点（右眼、左眼、鼻尖、右嘴角、左嘴角）与按人脸比例计算的推荐脸型参数（recommendation，七项 -1–1 建议值，其余脸型字段为 0）；坐标相对当前渲染结果像素。」
- `src/mcp/executor.rs` 新增 `pub fn face_payload(face: &Face) -> Value`：返回 `x`、`y`、`width`、`height`、`confidence`、`landmarks` 与 `recommendation`（22 个脸型键的对象：7 项推荐值 + 其余 15 项 0.0，数值四舍五入到 4 位小数）；`execute_detect_faces` 改为对每个 face 调用 `face_payload`。
- `execute_apply_recipe` 未知配方文案扩为：`未知配方：{recipe}（可选 natural、refined、sweet、contour、studio、fresh、retro、cool）`。

**参数序列化与兼容性**

- `Recipe` 新增 serde 后，`recipes.json` 以 pretty JSON 保存 `{"recipes":[{id,name,recipe,updated_at}]}`；旧文件缺少字段按 `#[serde(default)]` 恢复。
- 新增 3 个内置配方不改既有 5 个 id 与数值；批量处理参数来源与配方页签自动出现新产品。

**测试契约**

- 新增 `tests/recommend_test.rs`（10 个测试）：基准人脸 7 项建议值、步长量化、宽/窄脸 `slim_face`、宽/窄眼距 `eye_spacing`、眼线与嘴角高度（`forehead_height`/`chin`）、鼻尖位置（`nose_length`/`philtrum`）、嘴宽（`lips`）、退化人脸返回全 0、极端比例钳制在 `[-1, 1]` 且 `validate_face_shape` 通过、`merge_recommendation` 只覆盖 7 项且保留其余字段。
- 新增 `tests/recipe_store_test.rs`（10 个测试）：空 store `next_id`、upsert 替换与编号递增、50 条上限淘汰最旧、get/remove/sorted、默认与规范化名称、平台路径规则、保存/加载往返、缺失/损坏/`{}` 回落、`Recipe` JSON 往返与旧字段缺省。
- 新增 `tests/mcp_recommend_test.rs`（3 个测试）：工具数仍 23 且 `detect_faces` 描述含 recommendation/推荐、`face_payload` 基准人脸的坐标/置信度/关键点与 7 项推荐值（22 键且其余为 0）、退化人脸推荐全 0 且关键点四舍五入。
- 新增 `tests/ui_recipe_extend_test.rs`（4 个测试）：`FACE_RECOMMEND_ID`、自定义配方按钮与保存按钮 id、`RECIPE_NAME_INPUT_ID`、配方面板行数与高度（含自定义配方行）。
- 既有测试同步预改：`tests/recipe_test.rs`（8 个 id/label；`tone` 单独断言 `[-1, 1]`）；`tests/ui_recipe_bar_test.rs`（8 个配方按钮 id；`RECIPE_PANEL_ROWS == 11`、`recipe_panel_height(0) == 432`、`recipe_panel_height(2) == 512`）。测试基线由 843 增至 870。

### 2.50 参考图网格变形（v0.2.24）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-MESH-01 | 478 点关键点检测 | 内嵌 MediaPipe Face Landmarker 转换的 478 点 ONNX 模型（256×256 方裁输入），在最大人脸框上检测 468 点面部网格与 10 点虹膜，映射回原图 | P0 |
| F-MESH-02 | 三角网格仿射变形 | 以 MediaPipe 规范网格的 468 顶点 / 898 三角形拓扑做分段仿射逆映射：目标网格内重心定位，源网格重心采样，RGBA 双线性；网格外经外框环平滑衰减为 0，边界无接缝 | P0 |
| F-MESH-03 | 参考照片对齐 | 读取参考照片、检测最大人脸关键点并归一化到眼外角坐标系（眼距 = 1、双眼水平、原点为眼中点）；应用时按当前人脸特征坐标系还原并与当前网格关键点按强度混合 | P0 |
| F-MESH-04 | 参数与渲染 | `EditParams.mesh_warp: MeshWarp { strength, reference }`（Copy、自定义 serde，旧草稿缺省为空）；渲染管线在美体之后、背景虚化之前对最大人脸变形，检测失败、无脸或关键点退化时静默跳过 | P0 |
| F-MESH-05 | 变形页签 | 人像分类新增「变形」页签（`AdjustTab::MeshWarp`，id `adjust-tab-mesh-warp`），含参考照片状态行、参考强度滑块（0–1，0.05 步进）、「选择参考照片」「清除参考」按钮 | P0 |
| F-MESH-06 | MCP 工具 | 新增 `apply_mesh_warp` 工具（strength 必填 0–1、reference_path 可选），工具总数 23 → 24；`params_json` 中 `mesh_warp` 只输出 `{strength, has_reference}` 摘要，不输出 468 点 | P0 |

**引擎：关键点检测与参考归一化（新增 `src/engine/mesh.rs`）**

- 常量：`MESH_INPUT_SIZE = 256`、`MESH_POINT_COUNT = 478`、`MESH_VERTEX_COUNT = 468`、`MESH_EYE_RIGHT = 33`、`MESH_EYE_LEFT = 263`、`MESH_PRESENCE_THRESHOLD = 0.5`、`MESH_STRENGTH_MIN = 0.0`、`MESH_STRENGTH_MAX = 1.0`、`MESH_DEFAULT_STRENGTH = 0.8`、`MESH_CROP_SCALE = 1.5`、`MESH_CROP_CENTER_Y = 0.45`、`MESH_FRAME_MARGIN = 0.25`、`MESH_MIN_EYE_DISTANCE = 1e-3`；`pub type MeshPoints = [[f32; 2]; 468];`。
- 关键点检测（模型内嵌 `assets/models/face_landmarks_478.onnx`，输入 `[1, 256, 256, 3]`，输出按名称重排为 `Identity`、`Identity_1`、`Identity_2`）：
  - 裁剪：`angle = atan2(e1.y − e0.y, e1.x − e0.x)`，`center = (face.x + 0.5·w, face.y + 0.45·h)`，`side = 1.5·max(w, h)`；裁图坐标 `(px, py)` 到原图：`dx = (px/256 − 0.5)·side`、`dy = (py/256 − 0.5)·side`，按 `angle` 旋转后加 `center`；裁剪采样为双线性 RGB（clamp 到 `[0, w−1]`/`[0, h−1]`），NHWC、值域 0..1。
  - `detect_mesh_landmarks(image, face) -> Result<[[f32; 2]; 478], String>`：`face.width <= 0` 或 `face.height <= 0` 返回 `Err("人脸关键点检测失败：人脸尺寸无效")`；模型加载/运行错误前缀「人脸关键点检测失败：」；`presence = 1/(1+exp(−raw))`（`Identity_1` 首元素），小于 0.5 返回 `Err("人脸关键点检测失败：未检测到人脸")`；输出 478 点 `(x, y)`（裁图像素坐标 0..256）映射回原图。
  - `extract_reference_landmarks(image) -> Result<Option<MeshPoints>, String>`：调用 `detect_faces`（错误包装为「参考关键点检测失败：{error}」），无脸返回 `Ok(None)`，取面积最大脸做关键点检测（错误同前缀包装），`normalize_reference` 返回 `None` 时 `Err("参考关键点检测失败：人脸关键点退化")`，成功 `Ok(Some(reference))`。
  - `extract_reference_from_file(path) -> Result<Option<MeshPoints>, String>`：`ImageDocument::open(path)` 失败返回 `Err("参考照片加载失败：{error}")`，否则调用 `extract_reference_landmarks`。
- 参考归一化与对齐：
  - `normalize_reference(points: &[[f32; 2]; 478]) -> Option<MeshPoints>`：`e0 = points[33]`、`e1 = points[263]`、`d = |e1 − e0|`；`d` 非有限或 `< MESH_MIN_EYE_DISTANCE` 返回 `None`；`origin = (e0 + e1)/2`、`u = (e1 − e0)/d`、`v = (−u.y, u.x)`；对 `i = 0..468`：`reference[i] = [dot(p − origin, u)/d, dot(p − origin, v)/d]`；于是 `e0 → (−0.5, 0)`、`e1 → (0.5, 0)`。
  - `align_reference(reference: &MeshPoints, source: &[[f32; 2]; 478]) -> Option<MeshPoints>`：用 `source[33]/source[263]` 按同样公式建 `(origin, u, v, d)`（退化返回 `None`）；`target[i] = origin + u·(reference[i][0]·d) + v·(reference[i][1]·d)`。
  - `blend_mesh_points(source: &MeshPoints, target: &MeshPoints, strength: f32) -> MeshPoints`：`s = strength.clamp(0, 1)`，`out[i] = source[i] + s·(target[i] − source[i])`。
- 网格拓扑与变形：
  - `mesh_topology() -> &'static MeshTopology`（`MeshTopology { vertices: Vec<[f32; 3]>, triangles: Vec<[u16; 3]>, boundary: Vec<u16> }`）：从 `include_str!("../../assets/models/canonical_face_model.obj")` 一次性解析（`v` 取 3 坐标、`f` 取 `a/b` 的 `a − 1`）；`triangles` 898 个，`boundary` 为只属于 1 个三角形的边按顶点邻接追踪出的有序闭环（36 个顶点、每点边界度 2）。
  - `warp_mesh(image, source: &MeshPoints, target: &MeshPoints) -> RgbaImage`：目标网格由 468 个 `target` 顶点与 72 个外框顶点（每个 `boundary` 顶点沿 `(P_v − 质心)` 方向外推 `MESH_FRAME_MARGIN · max(hull 宽, hull 高)`，外框顶点源位置 = 目标位置，位移为 0）组成，三角集合 = 898 个原三角 + 每条边界边 `(a, b)` 的 `(a, b, F_b)`、`(a, F_b, F_a)`（共 970 个）；逐三角扫目标包围盒，用重心坐标判断像素是否在目标三角形内（退化三角跳过），把该像素的逆映射源点取为对应源三角形顶点的重心组合，RGBA 四通道双线性采样（含 alpha，clamp 到图像范围）；每个输出像素只写一次；不在任何目标三角内的像素保持原值。
  - `apply_mesh_warp(image, face, warp: &MeshWarp) -> Result<RgbaImage, String>`：`warp.is_identity()` 返回 `Ok(image.clone())`；否则 `detect_mesh_landmarks` → `align_reference`（`None` 返回 `Err("参考变形失败：人脸关键点退化")`）→ `blend_mesh_points` → `warp_mesh`。
- `MeshWarp`：`pub struct MeshWarp { pub strength: f32, pub reference: MeshPoints }`（`Debug, Clone, Copy, PartialEq`，Default = 强度 0、参考全 0；`has_reference()` 任一参考点非零，`is_identity()` = `strength == 0.0 || !has_reference()`）；手工实现 `Serialize`/`Deserialize`：JSON 对象 `{"strength": f32, "reference": [[x, y], … 468 项]}`，缺 `strength` 取 0.0、缺 `reference` 或空数组取全 0、长度非 0 且非 468 报错「参考关键点数量必须为 468」。
- `validate_mesh_warp(&MeshWarp) -> Result<(), String>`：强度非有限 →「参考变形强度必须是有限数值」；强度越界 →「参考变形强度 {value} 超出允许范围 [0, 1]」；参考坐标任一非有限 →「参考关键点必须是有限数值」。

**会话与渲染（`src/engine/session.rs`、`src/engine/history.rs`）**

- `EditParams` 新增 `pub mesh_warp: MeshWarp`（`Copy`、`#[serde(default)]`，Default 取 `MeshWarp::default()`）。
- 新增 `EditSession::set_mesh_warp(&mut self, warp: MeshWarp) -> Result<(), String>`：`validate_mesh_warp` 失败返回错误且不改状态不记历史；与当前相同返回 `Ok(())`；否则写入并 `record_change(before)`。
- 渲染顺序：… → 美体 → **参考变形** → 背景虚化 → 抠图；当 `!params.mesh_warp.is_identity()` 时对当前渲染结果 `detect_faces`，取面积最大人脸调用 `apply_mesh_warp`，检测失败、无人脸或 `apply_mesh_warp` 出错时静默跳过、不报错。
- `describe_change`：`before.mesh_warp != after.mesh_warp` 时在「背景虚化」之后追加标签「参考变形」。
- `reset_portrait` 与配方套用不变：只重置/覆盖五项人像参数，不清除参考变形；参考变形由变形页签的「清除参考」管理。

**界面（`src/ui/mesh_warp_bar.rs` 新建，`adjust_bar.rs`、`sidebar.rs`、`control_row.rs`、`src/ui/mod.rs`、`src/app.rs`）**

- `ValueField` 末尾新增 `MeshWarpStrength`：id `mesh-warp-strength`，标签「参考强度」，范围 `(0.0, 1.0, 0.05)`。
- `AdjustTab` 新增 `MeshWarp`：id `adjust-tab-mesh-warp`，标签「变形」；`PORTRAIT_TABS` 末尾加入 `MeshWarp`（人像分类 8 个页签），`category_for_tab` 归入 `Portrait`。
- `mesh_warp_bar` 常量：`MESH_WARP_LOAD_ID = "mesh-warp-load"`、`MESH_WARP_CLEAR_ID = "mesh-warp-clear"`、`MESH_WARP_STATUS_ID = "mesh-warp-status"`；`render(warp: MeshWarp, palette: &'static Theme, row: &RowContext, cx: &mut Context<App>) -> impl IntoElement + use<>` 依次为：状态行（`warp.has_reference()` 为真显示「参考照片：已载入」，否则「参考照片：未设置」）、参考强度滑块（复用 `face_shape_bar::fraction_from_unit`/`format_unit` 与 `ValueField::MeshWarpStrength`）、按钮行（「选择参考照片」需带 `Window` 的回调，样式仿 `batch_ui::action_button`，调用 `App::open_reference_dialog`；「清除参考」调用 `App::clear_mesh_warp`）。
- App：`field_value` → `params.mesh_warp.strength`；`value_from_fraction` → `face_shape_bar::unit_from_fraction`；`apply_field` → 以 `MeshWarp { strength: value, ..params.mesh_warp }` 调用 setter 并刷新预览/草稿（同其他滑块）。`open_reference_dialog(window, cx)`：`prompt_for_paths` 选单文件（提示「选择参考照片」），后台调用 `extract_reference_from_file`，完成后更新会话：成功时强度沿用当前值（当前为 0 则用 `MESH_DEFAULT_STRENGTH` 0.8）、状态「已载入参考照片」；无脸状态「参考照片中未检测到人脸」；失败状态为返回的错误文本（已含「参考照片加载失败：」/「参考关键点检测失败：」前缀）。`clear_mesh_warp(cx)`：`set_mesh_warp(MeshWarp::default())`，成功状态「已清除参考照片」，失败「参考变形设置失败：{error}」。

**MCP（`src/mcp/tools.rs`、`src/mcp/executor.rs`）**

- 工具总数 24：`TOOL_APPLY_MESH_WARP = "apply_mesh_warp"` 追加在 `TOOL_NAMES` 末尾（`apply_recipe` 之后）；参数结构 `ApplyMeshWarpParams { strength: f32（必填，`#[schemars(range(min = 0.0, max = 1.0))]`）, reference_path: Option<String>（`#[serde(default)]`，可选）}`；工具描述：「按参考照片的人脸关键点网格变形当前图片：strength 为参考变形强度（0–1）；reference_path 可选，提供时读取该照片的最大人脸关键点作为参考（468 点归一化坐标），缺省时沿用已载入参考；需要当前图片检测到人脸，否则不变换；可重复调用调整强度。」
- `execute_apply_mesh_warp`：未打开图片 → `尚未打开图片，请先调用 open_image`；随后先校验强度（非法返回「参考变形设置失败：{error}」，不接触参考照片）；`reference_path` 存在时调用 `extract_reference_from_file`（错误原样返回；`Ok(None)` →「参考照片中未检测到人脸」；`Ok(Some(reference))` → 使用新参考）；未提供 `reference_path` 且当前参数 `!has_reference()` →「尚未设置参考照片，请先提供 reference_path」；`set_mesh_warp` 失败 →「参考变形设置失败：{error}」；成功返回 `{"ok": true, "mesh_warp": {"strength": f32, "has_reference": true}}`（数值四舍五入到 4 位小数）。
- `params_json` 新增 `"mesh_warp": {"strength": params.mesh_warp.strength, "has_reference": params.mesh_warp.has_reference()}`（不输出 `reference` 数组）。
- 既有 `apply_recipe` 及其余工具语义不变。

**参数序列化与兼容性**

- `EditParams`（草稿 `drafts.json`）与 `MeshWarp` 的 JSON 形式见上；旧草稿缺少 `mesh_warp` 字段按默认（强度 0、无参考）恢复；`MeshWarp` 序列化往返不丢精度。
- 新模型与拓扑文件列入 `assets/models/README.md`（来源、Apache-2.0 许可、SHA-256、输入输出）；`src/engine/mod.rs` 导出 `mesh` 模块与 `MeshWarp`、`MeshPoints` 等。

**测试契约**

- 新增 `tests/mesh_warp_test.rs`（14 个测试）：常量与默认值；校验越界/非有限/非有限参考；serde 往返与缺省（`{}`、`{"strength":0.5}`、旧 `EditParams` JSON）；归一化基准（`e0=(100,100)`、`e1=(200,100)`：`(150,120)→(0,0.2)`、`(150,80)→(0,−0.2)`、`e0→(−0.5,0)`、`e1→(0.5,0)`）；归一化旋转（`e0=(100,100)`、`e1=(100,200)`：`(150,150)→(0,−0.5)`）；归一化拒绝退化（双眼重合/NaN/距离 `1e-6`）；对齐往返（`e0=(50,60)`、`e1=(110,72)`，任意 478 点 → 归一化 → 对齐误差 `< 1e-3`，`aligned[33]==points[33]`）；对齐拒绝退化；混合插值（`0→0`、`0.5→中点`、`1→target`、越界强度钳制）；拓扑（898 三角、36 边界、索引 `< 468`）；`warp_mesh` 恒等（canonical 投影合成 468 点，96×96 图，source==target 像素完全一致）；`warp_mesh` 平移（target = source + (4, 0)：输出 `(48,48)` 等于输入 `(44,48)` ±1、角落 `(2,2)` 不变）；`set_mesh_warp` 校验/同值不记历史/变化记历史且标签「参考变形」；`EditParams` 带参考往返。
- 新增 `tests/mcp_mesh_warp_test.rs`（4 个测试）：工具注册（`TOOL_NAMES.len()==24`、末位 `apply_mesh_warp`、倒数第二位 `apply_recipe`、schema 字段与 `strength` 的 required/min/max、描述含「参考照片」）；未打开图片报「尚未打开图片」；非法输入（strength 1.5 含「超出允许范围 [0, 1]」、无参考调用含「尚未设置参考照片」、不存在的 `reference_path` 含「参考照片加载失败」）；`get_image_state` 的 `params.mesh_warp` 摘要为 `{strength, has_reference}` 且不含 `reference`。
- 新增 `tests/ui_mesh_warp_test.rs`（2 个测试）：`ValueField::MeshWarpStrength` 位于 `ALL` 末尾、id/label/范围；`AdjustTab::MeshWarp` 归入 Portrait、`Portrait.tabs()` 末位为 `MeshWarp`、`MESH_WARP_*` 常量。
- 既有测试同步预改：14 个 MCP 测试文件的 `TOOL_NAMES.len() == 23` → 24；`TOOL_NAMES[TOOL_NAMES.len() - N]` 顺序断言全部改为 `N + 1`（`tests/mcp_recipe_test.rs`、`tests/mcp_beauty_test.rs`、`tests/mcp_body_test.rs`、`tests/mcp_face_test.rs`、`tests/mcp_makeup_test.rs`、`tests/mcp_background_blur_test.rs`）；`tests/mcp_tools_test.rs` 的 `EXPECTED_TOOLS` 改为 `[&str; 24]` 并在末尾加 `apply_mesh_warp`；`tests/ui_sidebar_test.rs` 的 `Portrait.tabs()` 加 `AdjustTab::MeshWarp`、`cases.len() == 16` 并补映射；`tests/ui_background_blur_bar_test.rs` 的 `ValueField::ALL.last()` 期望改为 `MeshWarpStrength`。测试基线由 870 增至 890。

## 三、非功能需求

| ID | 需求 | 描述 |
|---|---|---|
| NF-PERF-01 | 响应延迟 | 参数调整到画面更新 < 100ms（感知即时） |
| NF-PERF-02 | 启动时间 | 冷启动 < 3 秒 |
| NF-UI-01 | 窗口尺寸 | 默认 1400×900，最小 1024×768 |
| NF-UI-02 | 操作简单 | 界面元素直观，避免 PS 式的密集工具栏 |
| NF-UI-03 | 快捷键 | 参考 PS 常用快捷键（Ctrl+O 打开、Ctrl+S 保存等） |
| NF-ARCH-01 | 跨平台 | macOS / Windows / Linux |
| NF-ARCH-02 | 单二进制 | 最终产物为单一可执行文件 |
| NF-MCP-01 | MCP 协议 | 遵循 MCP 最新规范，stdio 传输 |

---

## 四、用户故事

### US-01：打开并查看图片
> 作为用户，我想要打开一张本地图片并在窗口中查看它，以便确认这是我要编辑的照片。

- **验收标准**：点击"打开"或按 Ctrl+O，选择一张 JPEG/PNG 图片后，图片显示在预览区域中。

### US-02：用自然语言调亮照片
> 作为用户，我想在对话框里输入"把这张照片调亮一点"，AI 自动调整曝光，我在预览窗口看到效果。

- **验收标准**：输入自然语言指令后，AI 回复确认并执行曝光调整，预览窗口立即显示调整后的效果。

### US-03：裁剪照片
> 作为用户，我想裁剪掉照片不需要的边缘部分。

- **验收标准**：可以拖拽选择裁剪区域，确认后图片被裁剪到选定区域。

### US-04：校正偏色照片
> 作为用户，我想校正一张偏黄的照片的白平衡。

- **验收标准**：通过对话要求 AI 校正白平衡，或手动调整色温/色调参数，照片颜色恢复正常。

---

### 2.35 脸型变形算法修正（v0.2.9）

| ID | 功能 | 描述 | 优先级 |
|---|---|---|---|
| F-WARP-01 | 位移场重写 | 重写大眼/瘦鼻/瘦脸/下巴四个位移场：有界、光滑、逆映射不折叠，各特征互不串扰（改大眼不动眉毛与鼻梁、改瘦脸不动眼与嘴角、改下巴不动嘴线、改瘦鼻在中线无接缝） | P0 |
| F-WARP-02 | 支撑范围与采样 | 支撑范围由关键点间距与面部几何确定（椭圆/带状支撑）；沿用逆映射 + 双线性重采样、尺寸与 alpha 保持；恒等/无人脸原样返回；导出 `face_warp_displacement` 纯函数 | P0 |
| F-WARP-03 | 幅度上限与单调性 | 任意参数组合下位移不超过脸框最大边长的 8%，且每行/每列逆映射严格单调（不折叠）；参数范围、校验、界面、MCP、历史不变 | P0 |

**根因**

- 旧算法四处问题叠加造成「一调大眼/下巴脸就扭曲」：① 大眼的径向放大支撑半径为 `0.16w`，覆盖眉毛与鼻梁，中心最大放大 1.43 倍（`0.30` 系数）；② 瘦脸控制点放在 `(0.05w, 0.60h)`、半径 `0.40w`、幅度 `0.10w`，气泡覆盖半张脸，眼与嘴角一起被推走；③ 瘦鼻用 `sign(c.x − p.x)` 分左右，在鼻梁中线处位移跳变，形成可见接缝；④ 下巴是对单点做径向平移，嘴部一起被推走，没有上下伸缩分离。

**新位移场（逆映射：输出像素 `p` 采样源坐标 `p − D(p)`）**

- 衰减基元：`falloff(v) = (1 − v)²`（`v < 1`），否则 0，其中 `v` 为归一化半径平方；`smoothstep(t) = t²(3 − 2t)`（t 钳制到 0..1）。
- 关键点：`e0 = landmarks[0]`（右眼）、`e1 = landmarks[1]`（左眼）、`n = landmarks[2]`（鼻尖）、`m0 = landmarks[3]`、`m1 = landmarks[4]`（左右嘴角）；眼距 `d = |e1 − e0|`。
- 大眼：左右眼各一个椭圆支撑，`rx = 0.28d`、`ry = 0.24d`，`A = 0.22 · big_eyes`；`v = ((px−ex)/rx)² + ((py−ey)/ry)²`；`D += (p − e) · A · falloff(v)`；中心最大放大 1/(1−A) ≈ 1.28 倍。
- 瘦鼻：绕鼻尖竖轴水平收缩，椭圆支撑 `rx = ry = 0.30d`，`A = 0.40 · slim_nose`；`D.x += −(px − n.x) · A · falloff(v)`（垂直分量为 0）；对 `px − n.x` 连续，中线无接缝。
- 瘦脸：左右脸颊外侧各一个椭圆支撑，中心为 `(face.x − 0.10w, y_mid)`（位移 `+A·falloff`）与 `(face.x + 1.10w, y_mid)`（位移 `−A·falloff`），`rx = 0.40w`、`ry = 0.60 · (y_bottom − n.y)`、`y_bottom = face.y + 0.92h`、`y_mid = (n.y + y_bottom)/2`，`A = 0.05w · slim_face`。支撑带纵向自鼻尖线到下巴线，眼部（`py < n.y`）与嘴角以外区域受影响为 0。
- 下巴：横向门 `h_x = falloff(((px − cx)/(0.42w))²)`，`cx = face.x + 0.5w`；纵向门 `t(py)`：`py ≤ y_mouth` 为 0（`y_mouth = max(m0.y, m1.y)`），`y_mouth < py ≤ y_peak` 为 `smoothstep((py − y_mouth)/(y_peak − y_mouth))`，`y_peak < py < y_end` 为 `1 − smoothstep((py − y_peak)/(y_end − y_peak))`，否则 0（`y_peak = face.y + 0.92h`、`y_end = face.y + 1.15h`）；`D.y += chin · 0.06h · t · h_x`。
- 多张脸按顺序累加；`apply_face_shape` 的恒等/无人脸/零尺寸返回、坐标钳制与双线性采样保持原样。
- 公开 API：`pub fn face_warp_displacement(px: f32, py: f32, shape: &FaceShape, faces: &[Face]) -> [f32; 2]`（返回 `[dx, dy]`，按上面规则累加所有脸），由 `src/engine/mod.rs` 一并导出。
- 参数范围、校验文案、`set_face_shape`、历史标签「脸型」、`adjust_face_shape` 工具、脸型页签与滑块均不变。

## 五、版本迭代规划

| 版本 | 内容 | 预计里程碑 |
|---|---|---|
| v0.0.1 | MVP：图片加载/显示 + 曝光 + 裁剪旋转 + 白平衡 + 对话交互 | 已完成 |
| v0.0.2 | 界面外壳与主题：无控制台、一体化标题栏、设置弹窗、主题切换/持久化/跟随系统 | 已完成 |
| v0.0.3 | 曝光调整（调整栏、实时预览、重置、双击归零） | 已完成 |
| v0.0.4 | 裁剪与旋转（工具条、裁剪模式、任意角度旋转） | 已完成 |
| v0.0.5 | 白平衡（色温/色调/自动/重置、调整栏页签） | 已完成 |
| v0.0.6 | MCP 工具完善（open/save/state、结构化结果）+ LLM 对接（OpenAI 兼容客户端与工具调用循环） | 已完成 |
| v0.0.7 | 端到端自然语言修图（对话输入与 LLM 接入界面、AI 设置、操作历史） | 已完成 |
| v0.0.8 | DSH MCP 注册端到端测试（离线假模型 + DSH headless 会话）与注册文档 | 已完成 |
| v0.0.9 | 模型档案与模型选择：多档案持久化、模型列表拉取、对话面板切换、设置页管理 | 已完成 |
| v0.0.10 | 流式调用与取消（SSE 流式解析、流式显示、停止按钮） | 已完成 |
| v0.0.11 | 对话 Harness：会话管理与上下文（多会话、持久化、上下文裁剪、工具结果截断） | 已完成 |
| v0.0.12 | 对话 Harness：技能与记忆（技能目录、按需加载、长期记忆） | 已完成 |
| v0.0.13 | 撤销与重做（参数级历史、拖拽合并、快捷键与工具栏按钮） | 已完成 |
| v0.0.14 | 滤镜预设（滤镜引擎、调整栏滤镜页签、apply_filter MCP 工具） | 已完成 |
| v0.0.15 | 色阶（黑场/白场/伽马、自动色阶、调整栏色阶页签、adjust_levels 工具） | 已完成 |
| v0.0.16 | 细节（降噪与锐化、调整栏细节页签、adjust_detail 工具） | 已完成 |
| v0.0.17 | 曲线（调整栏曲线页签、adjust_curve 工具） | 已完成 |
| v0.1.0 | 里程碑：曲线/细节/滤镜/撤销重做全部完成（对应 v0.0.13–v0.0.17 功能集） | 已完成 |
| v0.1.1 | 操作历史完善（历史条目与标签、历史面板、任意跳转） | 已完成 |
| v0.1.2 | 按图片单会话（去掉手动多会话管理）与图片上下文（视觉缩略图、get_image_preview 工具） | 已完成 |
| v0.1.3 | 摘要式上下文压缩（超阈值时用模型摘要替换旧轮次，保留最近轮次与工具对完整） | 已完成 |
| v0.1.4 | 智能抠图（背景移除：边框连通容差抠图、羽化、adjust_cutout 工具） | 已完成 |
| v0.1.5 | AI 擦除/修复（矩形选区扩散修复、工具条擦除模式、erase_region 工具） | 已完成 |
| v0.2.0 | 色调映射、输入框剪贴板与选区、应用图标 | 已完成 |
| v0.2.1 | 语义分割/分层基础（区域蒙版图层、局部调整、工具条选区模式、adjust_region 工具） | 已完成 |
| v0.2.2 | 人脸定位与美颜基础设施（本机 ONNX 推理、人脸检测/关键点、人像/皮肤蒙版、detect_faces 工具） | 已完成 |
| v0.2.3 | 肤质美颜（磨皮、美白、肤色、祛斑祛痘、一键美颜） | 已完成 |
| v0.2.4 | 修复：SSE 流式帧容错与服务端错误透传、Windows 任务栏图标资源 ID | 已完成 |
| v0.2.5 | 脸型五官（基于关键点的液化变形、调整栏脸型页签、adjust_face_shape 工具） | 已完成 |
| v0.2.6 | 界面与交互梳理（显式保存、标题栏整合、左侧分类栏与图标化面板） | 已完成 |
| v0.2.7 | 界面与交互完善（标题栏提示、侧栏收折、面板单列与数值输入、AI 面板重构与撤回、设置窗口与文本框、模型请求上限可配置） | 已完成 |
| v0.2.8 | 修复与完善（AI 面板位置、撤回图标、草稿与自动保存、文本框选区、美颜算法优化） | 已完成 |
| v0.2.9 | 修复：脸型五官变形算法重写（有界、光滑、不折叠、特征隔离的位移场） | 已完成 |
| v0.2.10 | 美体塑形（瘦身/瘦腰/瘦腿/长腿、美体页签、adjust_body 工具） | 已完成 |
| v0.2.11 | 妆容与立体、背景虚化（口红/腮红/眼影/修容/高光、妆容页签、背景虚化与虚化页签、adjust_makeup 与 adjust_background_blur 工具） | 已完成 |
| v0.2.12 | 美颜配方与一键套用（5 个内置配方一键设置美颜/脸型/美体/妆容/背景虚化、配方页签与重置人像、apply_recipe 工具） | 已完成 |
| v0.2.13 | 预览体验打磨（状态栏中文化、缩放控件与快捷键、原图对比、拖放打开图片） | 已完成 |
| v0.2.14 | 批量处理（目录批量套用编辑参数或配方、批量对话框、进度与取消） | 已完成 |
| v0.2.15 | 人像修复（口红定位拟合、美白软蒙版与自适应羽化、大眼/瘦鼻力度、下巴变形缓和） | 已完成 |
| v0.2.16 | 面部轮廓精修（颧骨、人中、下颌线、眉形；脸型页签扩展与 adjust_face_shape 八字段） | 已完成 |
| v0.2.17 | 眼部精修（眼距、开眼角、眼尾、眼睑下至、卧蚕、眼袋；眉形位移支撑上移与增幅；脸型页签与 adjust_face_shape 扩到十四字段） | 已完成 |
| v0.2.18 | 鼻唇精修（鼻翼、鼻梁、嘴角、唇厚；脸型页签与 adjust_face_shape 扩到十八字段） | 已完成 |
| v0.2.19 | 发际线与额头（额头高度、发际线、太阳穴、颅顶高度；脸型页签与 adjust_face_shape 扩到二十二字段） | 已完成 |
| v0.2.20 | 颈肩体态（颈部粗细、肩宽收放、直角肩、手臂粗细；美体页签与 adjust_body 扩到八字段） | 已完成 |
| v0.2.21 | 妆容增强（双眼皮、眉毛、鼻影、发际线阴影、美瞳；妆容页签与 adjust_makeup 扩到十字段） | 已完成 |
| v0.2.22 | 皮肤细节（黑眼圈、法令纹、颈纹、肤色均匀、油光控制；美颜页签与 adjust_beauty 扩到九字段） | 已完成 |
| v0.2.23 | 智能与预设（脸型五官推荐、清新/复古/冷艳三个内置配方、自定义配方保存；脸型页签与配方页签扩展） | 已完成 |
| v0.2.24 | 参考图网格变形（478 点关键点模型、468 点三角网格仿射变形、参考照片对齐；新增变形页签与 apply_mesh_warp 工具，工具数 24） | 已完成 |
| v0.3.0 | 收尾打磨 | |
| v1.0.0 | 稳定版，性能优化，完整测试覆盖 | |

### 人像精修扩展规划（v0.2.16 起逐步实现）

| 版本 | 主题 | 计划内容 |
|---|---|---|
| v0.2.16 | 面部轮廓精修 | 颧骨、人中、下颌线、眉形 |
| v0.2.17 | 眼部精修 | 眼距、开眼角、眼尾上扬/下垂、眼睑下至、卧蚕、眼袋；眉形调参 |
| v0.2.18 | 鼻唇精修 | 鼻翼收窄/加宽、鼻梁拉长/缩短、嘴角上扬/下垂、唇厚增减 |
| v0.2.19 | 发际线与额头 | 额头高度、发际线高低、太阳穴收放、颅顶高度（前额/头顶区域位移） |
| v0.2.20 | 颈肩体态 | 颈部粗细、肩宽收放、直角肩（斜方肌压低）、手臂粗细（基于人像蒙版） |
| v0.2.21 | 妆容增强 | 双眼皮、眉毛加深/野生眉、鼻影、发际线阴影、美瞳 |
| v0.2.22 | 皮肤细节 | 黑眼圈、法令纹、颈纹淡化、肤色均匀、油光控制 |
| v0.2.23 | 智能与预设 | 脸型/五官推荐（按人脸比例自动给建议值）、更多一键风格与自定义配方保存 |
| v0.2.24 | 参考图网格变形 | 478 点关键点 + 468 点三角网格仿射变形，按参考照片五官轮廓对齐（变形页签、apply_mesh_warp 工具） |
