# RustPS

AI 自然语言修图软件 —— 用户在对话框里描述修图需求，AI 通过 MCP 协议操控修图引擎，用户在预览窗口里所见即所得。

当前版本 `0.2.24`：手动调整（曝光 / 白平衡 / 滤镜 / 色阶 / 曲线 / 细节 / 影调 / 抠图 / 区域蒙版图层 / 美颜与皮肤细节 / 脸型五官与面部轮廓 / 鼻唇精修 / 参考图网格变形 / 发际线与额头 / 美体塑形（含颈肩体态） / 妆容与立体（含妆容增强） / 背景虚化）、裁剪旋转、擦除修复、人脸检测与人像蒙版（本机 ONNX 推理）、显式保存与撤销重做、左侧分类栏与可收折面板、AI 对话（流式输出与思考过程、模型档案、视觉缩略图、摘要式上下文压缩、技能与记忆、逐轮撤回）、修图草稿自动保存与恢复、MCP 工具（24 个）、输入框剪贴板与鼠标操作（含可见选区与拖选）、应用图标与悬浮提示、批量处理（目录批量套用编辑参数或配方）、智能推荐（按人脸比例给出 7 项脸型建议）、自定义配方保存（`recipes.json`）与参考图网格变形（按参考照片关键点的三角网格变形）均已实现。

## 功能概览

- **图片**：打开（Ctrl+O、标题栏「打开」或把图片拖进窗口）、滚轮以光标为锚缩放、左键拖拽平移、状态栏显示路径/尺寸/缩放并提供「原图」对比与缩放按钮（`Ctrl+=`/`Ctrl+-`/`Ctrl+0`/`Ctrl+1`）、另存为。
- **手动调整**（左侧分类栏：基础 / 调色 / 细节 / 人像 / 区域 / 修复 / 裁剪；面板单列排版、滑块用足行宽、行尾数值点击可手动输入）:
  - 曝光（-5..5 EV，步进 0.05，双击归零）
  - 白平衡（色温 2000–50000K、色调 -1..1、自动白平衡、重置）
  - 滤镜预设（原图 / 黑白 / 怀旧 / 暖调 / 冷调 / 鲜艳）
  - 色阶（黑场 0–254、白场 1–255、伽马 0.1–10、自动、重置）
  - 曲线（暗部 / 中间调 / 高光三个锚点，分段线性 LUT）
  - 细节（降噪 0–1、锐化 0–3）
  - 影调（阴影 / 高光 -1..1，亮度加权映射）
  - 抠图（边框参考色连通背景移除、容差 0–100、羽化 0–10）
  - 区域（最多 4 个蒙版图层：矩形/椭圆、羽化 0–50、反选、启停，局部曝光 -5..5、色温 2000–50000K、色调 -1..1）
  - 美颜与皮肤细节（软皮肤蒙版 + 双边保边磨皮、亮度/色度分离美白、只动色度的肤色、小暗斑祛斑；软蒙版在阴影肤色处平滑过渡、羽化半径随图片短边缩放；黑眼圈 / 法令纹 / 颈纹按人脸关键点椭圆提亮暗区，肤色均匀按全图皮肤蒙版均值收敛色度，油光控制压暗高亮度皮肤；一键「自然 / 精致」预设）
  - 脸型（瘦脸 / 大眼 / 瘦鼻 0–1，下巴 -1–1；有界光滑、不折叠、特征隔离的位移场；下巴从嘴下 0.85 脸高处起效、幅度 0.04 脸高、过渡带平缓不牵动嘴唇）
  - 面部轮廓（颧骨 / 人中 / 下颌线 / 眉形 各 -1–1 双向：颧骨正值内收、人中正值缩短上移、下颌线正值收紧、眉形正值抬高；沿用同一位移场框架，特征互不牵动）
  - 眼部精修（眼距 / 开眼角 / 眼尾 / 眼睑下至 / 卧蚕 / 眼袋 各 -1–1 双向，与眉形支撑上移；眼距正值拉大、开眼角正值开大眼裂、眼尾正值上移、眼睑下至正值下移、卧蚕正值加厚、眼袋正值收紧；位移按眼距归一，特征互不牵动）
  - 鼻唇精修（鼻翼 / 鼻梁 / 嘴角 / 唇厚 各 -1–1 双向：鼻翼正值加宽、负值收窄；鼻梁正值拉长、负值缩短；嘴角正值上扬、负值下垂；唇厚正值加厚、负值变薄；位移按眼距归一，特征互不牵动）
  - 发际线与额头（额头高度 / 发际线 / 太阳穴 / 颅顶高度 各 -1–1 双向：额头高度正值抬高前额、发际线正值上移、太阳穴正值内收、颅顶高度正值抬高；按脸框宽高归一，特征互不牵动）
  - 美体（瘦身 / 瘦腰 / 瘦腿 / 长腿 0–1；基于人像分割蒙版的包围框与有界光滑位移场，头部不受影响）
  - 颈肩体态（颈部 / 肩宽 / 斜方肌 / 手臂 各 -1–1 双向：颈部正值变细、肩宽正值加宽、斜方肌正值下压成直角肩、手臂正值变细；以最大人脸框推出下巴线与脸宽定位，与既有美体四项并存，未检测到人脸时静默不生效）
  - 妆容（口红 / 腮红 / 眼影 / 修容 / 高光 0–1；基于人脸 5 关键点的椭圆软蒙版，只在皮肤像素上叠色；口红椭圆按嘴部实际唇色（Cr 偏高）加权拟合、无对比时回退几何椭圆；一键「一键妆容」与重置）
  - 妆容增强（双眼皮 / 眉毛 / 鼻影 / 发际线阴影 / 美瞳 0–1：双眼皮在上睑带压暗、眉毛按暗色加权加深、鼻影在鼻梁两侧加阴影、发际线阴影沿额顶压暗、美瞳按暗色加权给虹膜着色；复用同一椭圆软蒙版，特征互不牵动）
  - 虚化（虚化强度 0–1；基于人像分割软蒙版，只模糊背景、人像保持清晰）
  - 配方（8 个内置配方：自然 / 精致 / 甜美 / 立体 / 影棚 / 清新 / 复古 / 冷艳，一键套用美颜、脸型、美体、妆容与背景虚化五项人像参数；可把当前人像参数保存为自定义配方（最多 50 条，存于 `recipes.json`，可套用与删除）；「重置人像」一次恢复默认）
  - 变形（参考图网格变形：选择参考照片后按 478 点关键点模型与 468 点三角网格仿射变形把当前最大人脸的五官与轮廓形状对齐参考照片；参考关键点归一化到双眼坐标系后存入参数、可随草稿保存，强度 0–1 可调；「清除参考」恢复原状）
- **裁剪与旋转**（预览区上方工具条）：90° 旋转按钮、角度滑块（任意角度）、裁剪模式选区拖拽、比例锁定、确认/取消。
- **擦除修复**：工具条「修复」按钮进入擦除模式，画布拖选矩形区域后按周围像素分层扩散填充。
- **区域选区**：工具条「区域」按钮进入选区模式，画布拖选矩形区域后写入「区域」页签当前选中的图层（形状、羽化、启停与反选在页签中调整）。
- **人脸检测与人像蒙版**：内嵌 YuNet 人脸检测模型（返回人脸框、置信度与 5 个关键点，并按人脸比例给出脸型推荐参数）、自拍分割模型（输出人像概率蒙版）与 478 点人脸关键点模型（MediaPipe Face Landmarker 转换，468 点网格 + 10 点虹膜，供参考图网格变形使用），另提供 YCbCr 肤色规则蒙版；纯 Rust `tract-onnx` 本机离线推理，AI 可通过 `detect_faces` 工具获取人脸位置与推荐脸型参数。
- **智能推荐**：脸型页签「智能推荐」按钮按当前人脸框与 5 关键点比例给出 7 项脸型建议值（瘦脸 / 眼距 / 额头高度 / 下巴 / 鼻梁 / 人中 / 唇厚），只覆盖这 7 项、保留其余设置，一次撤销即可还原。
- **撤销/重做**：Ctrl+Z / Ctrl+Shift+Z（或 Ctrl+Y），入口在标题栏左侧；滑块的连续拖动合并为一条历史。
- **批量处理**：标题栏「批量处理」打开对话框；选择输入目录与输出目录（默认 `<输入目录>/edited`）、参数来源（当前编辑参数或 8 个内置配方之一）与文件名后缀（默认 `_edited`，保留原扩展名）后开始处理；后台逐张渲染并保存，界面显示「已处理 x / y」，可取消；结束后汇总成功/失败数量并列出失败明细。
- **保存**：标题栏保存按钮或 Ctrl+S 打开另存为对话框（默认 `原名-edited.png`），默认不自动保存原文件；状态栏显示保存结果。
- **左侧分类栏与收折**：68px 图标轨道 + 340px 类别面板，标题栏按钮可分别收折左侧栏与右侧 AI 面板。
- **悬浮提示**：标题栏与侧栏图形按钮悬停显示中文提示，绑定了快捷键的按钮同时显示快捷键（Windows/Linux 为 Ctrl+…，macOS 为 ⌘…）。
- **AI 对话**（右侧「AI 助手」面板，可收折）：可滚动消息区，用户消息靠右、助手消息靠左（不再显示「你 / AI」标签），系统提示居中；每条消息可一键复制内容；助手消息折叠显示思考过程（模型返回 `reasoning_content` 时）与工具调用摘要，点击展开步骤详情；用户消息旁带「撤回」「复制」图标按钮，撤回会回退该轮对话并同时回退期间对图片的修改（参数、撤销/重做栈与模型历史一并恢复）；SSE 流式回复、「停止」按钮。
- **图片上下文**：支持视觉的模型在对话中会收到当前渲染结果的缩略图（最长边不超过 768，`get_image_preview` 工具可主动查看）。
- **模型配置**（设置弹窗）：左导航固定、右侧固定标题行（关闭按钮不随内容滚动）；主题（浅色 / 深色 / 跟随系统）、AI 设置（多模型档案、Base URL / 模型 / API Key、获取模型列表、环境变量覆盖提示、长期记忆、技能目录、单次消息模型请求上限 1–100，默认 8）。
- **输入框**（设置页、对话输入与数值输入共用组件）：支持输入法、Ctrl/Cmd+A/C/X/V/Z/Y、Shift 扩展选区、鼠标拖拽选区（选区高亮可见，可拖出输入框边界）、双击选词、三击全选、右键上下文菜单（剪切 / 复制 / 粘贴 / 全选，按可用状态置灰）。
- **草稿与对话**：新打开图片得到空白对话；修图的每一步（手动调整、AI 工具调用、撤回等）自动把「编辑参数 + 对话」存为草稿（`drafts.json`，最多 50 条）；标题栏「草稿」按钮列出草稿，点开即恢复图片、参数与原会话。`sessions.json` 继续用于按图片路径保存会话记录。
- **上下文管理**：历史超出预算时用模型摘要替换较早轮次（保留最近轮次与工具调用对），失败时回退到裁剪；工具结果超长时截断为头尾摘要。
- **技能与记忆**：`<配置目录>/skills/<id>/SKILL.md` 技能目录，按需通过 `use_skill` 工具加载正文；长期记忆（每行一条）注入系统提示。详见 [docs/skills.md](docs/skills.md)。
- **应用图标**：`assets/icon.svg` / `icon.png` / `icon.ico`（由 `tools/gen_icon.py` 仅用标准库生成），标题栏显示 18px 图标，主窗口与 Windows 可执行文件均嵌入图标。
- **MCP 工具**（24 个，`rustps --mcp` stdio 模式）：`open_image`、`save_image`、`get_image_state`、`adjust_exposure`、`rotate`、`crop`、`adjust_white_balance`、`apply_filter`、`adjust_levels`、`adjust_detail`、`adjust_curve`、`adjust_cutout`、`erase_region`、`get_image_preview`、`adjust_tone_mapping`、`adjust_region`、`detect_faces`、`adjust_beauty`、`adjust_face_shape`、`adjust_body`、`adjust_makeup`、`adjust_background_blur`、`apply_recipe`、`apply_mesh_warp`（参考照片网格变形）。也可注册到 DeepSeek Harness：见 [docs/dsh-mcp.md](docs/dsh-mcp.md) 与 [docs/dsh/rustps-mcp.patch.yml](docs/dsh/rustps-mcp.patch.yml)。

## 技术栈

| 组件 | 选型 | 说明 |
| --- | --- | --- |
| 语言 | Rust edition 2024 | `rust-toolchain.toml` 锁定 stable channel |
| UI | GPUI `0.3`（crates.io） | 依赖 `gpui` + `gpui_platform`，Linux 开启 `wayland` / `x11` 特性 |
| MCP | [`rmcp`](https://crates.io/crates/rmcp) 3.17 | 官方 Rust SDK，stdio transport |
| 图像 | [`image`](https://crates.io/crates/image) 0.25 | 加载 / 保存 / RGBA8 像素缓冲 |
| HTTP | [`ureq`](https://crates.io/crates/ureq) 2.12 | 仅 LLM 客户端使用，rustls + ring（不依赖系统 OpenSSL） |
| 推理 | [`tract-onnx`](https://crates.io/crates/tract-onnx) 0.22 | 纯 Rust 本机 ONNX 推理（人脸检测、人像分割、478 点关键点），模型内嵌于 `assets/models/` |

## 目录结构

```
src/
├── main.rs            # 入口：GPUI 应用、窗口与快捷键、--mcp 子命令
├── lib.rs             # 库入口，供集成测试与 main.rs 复用模块
├── app.rs             # App 视图与状态：文档、编辑会话、对话、设置、快捷键回调
├── settings.rs        # 主题模式、LLM 配置与模型档案持久化
├── chat_sessions.rs   # 按图片会话存储（sessions.json）
├── drafts.rs          # 修图草稿（参数 + 对话）与 drafts.json 持久化
├── batch.rs           # 批量处理（参数来源、后缀规范化、目录收集与批量执行）
├── engine/            # 非破坏性修图引擎（无 GPUI 依赖）
│   ├── image.rs       # 图片数据模型 ImageDocument
│   ├── session.rs     # EditSession：参数管理、渲染顺序、撤销历史
│   ├── exposure.rs    # 曝光（线性光 LUT）
│   ├── crop.rs        # 裁剪 / 旋转
│   ├── white_balance.rs # 白平衡与自动白平衡
│   ├── filter.rs      # 滤镜预设
│   ├── levels.rs      # 色阶与自动色阶
│   ├── curve.rs       # 色调曲线 LUT
│   ├── detail.rs      # 降噪与锐化
│   ├── cutout.rs      # 智能抠图（背景移除）
│   ├── erase.rs       # 矩形区域擦除修复（分层扩散）
│   ├── region.rs      # 区域蒙版图层（矩形/椭圆、羽化、反选、局部调整）
│   ├── tone.rs        # 影调映射（阴影 / 高光）
│   ├── face.rs        # 人脸检测（YuNet ONNX 解码、NMS、坐标换算）
│   ├── face_shape.rs  # 脸型五官液化变形（有界光滑不折叠位移场）
│   ├── beauty.rs      # 肤质美颜（软皮肤蒙版、双边保边磨皮、亮度/色度分离）
│   ├── portrait.rs    # 人像分割蒙版与 YCbCr 肤色规则
│   ├── body.rs        # 美体塑形（人像包围框定位、瘦身/瘦腰/瘦腿/长腿位移场）
│   ├── makeup.rs      # 妆容与立体（5 关键点椭圆软蒙版：口红/腮红/眼影/修容/高光 + 双眼皮/眉毛/鼻影/发际线阴影/美瞳）
│   ├── background_blur.rs # 背景虚化（可分离盒式模糊 + 人像软蒙版合成）
│   ├── recipe.rs      # 美颜配方（8 个内置配方组合五项人像参数）
│   ├── recommend.rs   # 智能推荐（按人脸比例给出 7 项脸型建议值）
│   ├── mesh.rs        # 参考图网格变形（478 点关键点、468 点网格分段仿射、归一化对齐）
│   └── history.rs     # 撤销/重做历史与条目标签
├── llm/               # LLM 客户端、对话控制器与上下文/技能/记忆
│   ├── client.rs      # OpenAI 兼容客户端（chat/completions、SSE 流式、模型列表）
│   ├── controller.rs  # ChatController：工具调用循环、步骤记录、流式与取消
│   ├── context.rs     # 上下文预算裁剪与工具结果截断
│   ├── vision.rs      # 图片缩略图编码（视觉上下文）
│   ├── skills.rs      # 技能目录与 use_skill 工具
│   └── memory.rs      # 长期记忆
├── mcp/
│   ├── server.rs      # rmcp Server：注册 24 个工具
│   ├── executor.rs    # 工具执行（共享/独立编辑会话）
│   └── tools.rs       # 工具参数、schema 与 LLM tools 定义（唯一来源）
└── ui/                # GPUI 界面组件
    ├── preview.rs     # 预览画布（纹理、缩放、平移）
    ├── toolbar.rs     # 裁剪 / 修复 / 区域模式面板
    ├── adjust_bar.rs  # 左侧类别面板（子页签 + 各页签路由）
    ├── control_row.rs # 单列控件行（标签 + 滑块 + 可输入数值）与数值解析/格式化
    ├── sidebar.rs     # 左侧分类栏（68px 图标轨 + 340px 类别面板）
    ├── layout.rs      # 主窗口列宽分配与收折状态纯函数
    ├── tooltip.rs     # 悬浮提示浮层与快捷键文案
    ├── title_bar.rs   # 一体化标题栏（撤销重做、打开、草稿、保存、设置、收折）
    ├── chat.rs        # 对话面板（滚动、复制、思考/步骤折叠、撤回）
    ├── drafts_ui.rs   # 草稿面板（列表、打开、删除）
    ├── batch_ui.rs    # 批量处理对话框（目录、参数来源、后缀、进度与取消）
    ├── text_input.rs  # 文本输入组件（输入法、选区、右键菜单）
    ├── save.rs        # 另存为默认文件名与目录
    ├── settings.rs    # 设置弹窗（外观 / AI，固定标题行）
    ├── ai_settings.rs # AI 设置草稿、校验、密文、环境变量提示
    ├── app_icon.rs    # 应用图标内嵌与渲染
    ├── white_balance_bar.rs / filter_bar.rs / levels_bar.rs / curve_bar.rs / detail_bar.rs
    ├── cutout_bar.rs / tone_bar.rs / region_bar.rs / beauty_bar.rs / face_shape_bar.rs / body_bar.rs
    ├── makeup_bar.rs / background_blur_bar.rs / recipe_bar.rs / mesh_warp_bar.rs
    ├── crop_tool.rs   # 裁剪选区数学与遮罩
    ├── preview.rs     # 预览画布
    ├── status_bar.rs  # 状态栏
    └── theme.rs       # 主题配色
docs/
├── requirements.md    # 需求（按版本 F-* 编号）
├── design.md          # 架构与模块设计（按版本 §3.x / §4.x）
├── skills.md          # 技能与记忆使用说明
├── dsh-mcp.md         # DSH 注册与运行说明
└── dsh/rustps-mcp.patch.yml # DSH 补丁模板
├── assets/            # 应用图标（icon.svg / icon.png / icon.ico / app.rc）与 models/（内嵌 ONNX 模型与许可说明）
├── build.rs           # Windows 图标资源嵌入（windres）
├── tools/gen_icon.py  # 图标生成脚本（仅标准库）
├── tests/             # 890 个离线测试（unit 风格集成测试，不访问外网）
```

## 构建与运行

```sh
cargo check                # 编译检查
cargo test                 # 运行 890 个离线测试（Linux 用 LIBRARY_PATH 指向 xkbcommon-x11 shim 见下）
cargo run                  # 启动 GUI
cargo run -- --mcp         # 以 stdio MCP server 模式运行（供 AI 客户端连接）
RUSTPS_DSH_E2E=1 cargo test --test dsh_mcp_e2e   # 需要本机有 dsh 的 DSH 注册端到端测试
```

Linux 上 GPUI 依赖系统的 freetype / fontconfig / xkbcommon 开发包：

```sh
sudo apt-get install -y libfreetype-dev libfontconfig1-dev libxkbcommon-dev
```

> 若本机缺少 `libxkbcommon-x11.so`，可用 `LIBRARY_PATH=/tmp/xkb-shim cargo test` 的方式指向一个包含该库符号链接的目录。

### 交叉编译 Windows amd64

```sh
rustup target add x86_64-pc-windows-gnu
# ~/.cargo/config.toml 中配置链接器（见下方 binutils 版本要求）：
# [target.x86_64-pc-windows-gnu]
# linker = "x86_64-w64-mingw32-gcc"
```

> **链接器版本要求**：Debian bookworm 自带的 mingw-w64 binutils 2.40 的 GNU ld 有缺陷——
> 它把 TLS 偏移的 `IMAGE_REL_AMD64_SECREL` 重定位错误地登记成 `HIGHLOW` 基址重定位，
> Windows 加载器做 ASLR 重定位时会给字段里已经解析好的 TLS 偏移加上基址差，程序启动后
> 第一次访问 `thread::current` 就 0xC0000005。Rust 1.98+ 在 `windows-gnu` 上默认启用原生 TLS，
> 因此必须用 binutils 2.47 及以上的 ld。做法：源码编译 binutils 2.47，用 gcc 的
> `-specs=<file>`（内容为 `*linker:` + 新 `ld` 的绝对路径）把 linker 指过去，
> 再把 `linker` 配置成带上该 `-specs` 的 gcc 包装脚本。
> 本机已装在 `~/.local/mingw-binutils/`（`mingw-gcc.sh` + `newld.spec` + `bin/ld-new`）。

GPUI 的 D3D11 渲染器在 Windows release 构建时需要用微软的着色器编译器 `fxc.exe`
编译 `shaders.hlsl` 成 16 个 `.cso`（`fxc.exe` 只在 Windows 上运行）。
在 Linux 上交叉编译的做法：

1. 从 Windows SDK 取 `fxc.exe`（`Windows Kits\10\bin\<版本>\x64\fxc.exe`）与同目录的 `d3dcompiler_47.dll`；
2. 用 wine 编译着色器，输出到 `$HOME/.local/share/rustps/gpui-shaders/`：

   ```sh
   WINEPREFIX=~/.local/share/rustps/wineprefix WINEDEBUG=-all \
     wine64 ~/.local/share/rustps/d3dshaders/fxc.exe \
     /nologo /T vs_4_1 /E quad_vertex /Fo 'Z:\...\quad_vs.cso' /O3 \
     'Z:\...\gpui_renderer_d3d11-0.3.0\src\shaders.hlsl'
   ```

   （`fxc` 不认 Unix 路径，参数路径要写成 `Z:\...` 形式；8 个模块 × vs/ps 共 16 个，见
   `gpui_renderer_d3d11-0.3.0/build.rs` 的 `SHADER_MODULES`。）
3. 带 `GPUI_SHADERS_DIR` 构建：

   ```sh
   GPUI_SHADERS_DIR=$HOME/.local/share/rustps/gpui-shaders \
     cargo build --release --target x86_64-pc-windows-gnu
   ```

产物：`target/x86_64-pc-windows-gnu/release/rustps.exe`。

## 测试

- `cargo test`：890 个离线测试（覆盖引擎算法、会话与撤销、MCP 工具与 stdio 往返、LLM 客户端/控制器/流式、对话状态、模型档案、会话与草稿存储、上下文预算、技能与记忆、人脸检测/人像蒙版推理、各调整栏与界面状态逻辑）。
- `RUSTPS_DSH_E2E=1 cargo test --test dsh_mcp_e2e`：真实启动 `dsh --profile headless` 并通过 `--patch` 注册 `rustps --mcp`，由离线假 OpenAI 兼容 SSE 服务驱动完成 打开 → 曝光 → 保存 的端到端流程（默认不设置该环境变量时跳过）。
- 全部测试不访问外网、不调用真实 LLM；HTTP 相关测试使用 `127.0.0.1` 上的假服务。

## 文档

- [docs/requirements.md](docs/requirements.md)：产品定位、按版本的功能需求（F-* 编号）与版本规划
- [docs/design.md](docs/design.md)：总体架构、模块设计、UI 交互与技术决策记录
- [docs/skills.md](docs/skills.md)：技能目录与长期记忆的使用方法
- [docs/dsh-mcp.md](docs/dsh-mcp.md)：把 RustPS MCP 服务注册到 DeepSeek Harness 的步骤
- [docs/dsh/rustps-mcp.patch.yml](docs/dsh/rustps-mcp.patch.yml)：DSH 补丁模板

## 路线图

| 版本 | 内容 | 状态 |
|---|---|---|
| v0.0.1–v0.0.7 | MVP 到端到端自然语言修图（图片、曝光、裁剪旋转、白平衡、界面外壳、MCP、LLM 对话） | 已完成 |
| v0.0.8 | DSH MCP 注册与离线端到端测试、注册文档 | 已完成 |
| v0.0.9 | 模型档案与模型选择（多档案、获取模型列表、对话面板切换） | 已完成 |
| v0.0.10 | 流式调用与取消（SSE、流式显示、停止按钮） | 已完成 |
| v0.0.11 | 会话管理与上下文（多会话、持久化、裁剪、工具结果截断） | 已完成 |
| v0.0.12 | 技能与记忆（技能目录、按需 use_skill、长期记忆） | 已完成 |
| v0.0.13 | 撤销与重做（参数级历史、拖拽合并、快捷键与工具栏按钮） | 已完成 |
| v0.0.14 | 滤镜预设（滤镜引擎、调整栏滤镜页签、apply_filter 工具） | 已完成 |
| v0.0.15 | 色阶（黑场/白场/伽马、自动色阶、adjust_levels 工具） | 已完成 |
| v0.0.16 | 细节（降噪与锐化、adjust_detail 工具） | 已完成 |
| v0.0.17 | 曲线（三锚点 LUT、adjust_curve 工具） | 已完成 |
| v0.1.0 | 里程碑：上述功能集汇总（曲线/细节/滤镜/撤销重做全部完成） | 已完成 |
| v0.1.1 | 操作历史完善（历史条目与标签、历史面板、任意跳转） | 已完成 |
| v0.1.2 | 按图片单会话与图片上下文（视觉缩略图、`get_image_preview` 工具） | 已完成 |
| v0.1.3 | 摘要式上下文压缩 | 已完成 |
| v0.1.4 | 智能抠图（背景移除、`adjust_cutout` 工具） | 已完成 |
| v0.1.5 | AI 擦除/修复（`erase_region` 工具） | 已完成 |
| v0.2.0 | 色调映射、输入框剪贴板与选区、应用图标 | 已完成 |
| v0.2.1 | 区域蒙版与分层基础（4 个区域图层、局部曝光/白平衡、工具条选区模式、adjust_region 工具） | 已完成 |
| v0.2.2 | 人脸定位与美颜基础设施（本机 ONNX 推理、人脸检测/关键点、人像蒙版、`detect_faces` 工具） | 已完成 |
| v0.2.3 | 肤质美颜（磨皮、美白、肤色、祛斑祛痘、一键美颜、`adjust_beauty` 工具） | 已完成 |
| v0.2.4 | 修复：SSE 流式帧容错与服务端错误透传、Windows 任务栏图标资源 ID | 已完成 |
| v0.2.5 | 脸型五官（基于关键点的液化变形、调整栏脸型页签、`adjust_face_shape` 工具） | 已完成 |
| v0.2.6 | 界面与交互梳理（显式保存、标题栏整合、左侧分类栏与图标化面板） | 已完成 |
| v0.2.7 | 界面与交互完善（标题栏提示、侧栏收折、面板单列与数值输入、AI 面板重构与撤回、设置窗口与文本框、模型请求上限可配置） | 已完成 |
| v0.2.8 | 交互修复、草稿与美颜算法优化（AI 面板定位、图标撤回、修图草稿自动保存与恢复、文本框选区可见、保边美颜算法） | 已完成 |
| v0.2.9 | 修复：脸型五官变形算法重写（有界、光滑、不折叠、特征隔离的位移场） | 已完成 |
| v0.2.10 | 美体塑形（瘦身 / 瘦腰 / 瘦腿 / 长腿、美体页签、`adjust_body` 工具） | 已完成 |
| v0.2.11 | 妆容与立体（口红 / 腮红 / 眼影 / 修容 / 高光）、背景虚化（妆容与虚化页签、`adjust_makeup` 与 `adjust_background_blur` 工具） | 已完成 |
| v0.2.12 | 美颜配方与一键套用（5 个内置配方、配方页签与重置人像、`apply_recipe` 工具） | 已完成 |
| v0.2.13 | 预览体验打磨（状态栏中文化、缩放控件与快捷键、原图对比、拖放打开图片） | 已完成 |
| v0.2.14 | 批量处理（目录批量套用编辑参数或配方、批量对话框、进度与取消） | 已完成 |
| v0.2.15 | 人像修复（口红唇色拟合定位、美白软皮肤蒙版与自适应羽化、大眼/瘦鼻力度增强、下巴变形缓和） | 已完成 |
| v0.2.16 | 面部轮廓精修（颧骨 / 人中 / 下颌线 / 眉形四项有符号液化参数、脸型页签 8 行、`adjust_face_shape` 扩到 8 字段） | 已完成 |
| v0.2.17 | 眼部精修（眼距 / 开眼角 / 眼尾 / 眼睑下至 / 卧蚕 / 眼袋六项有符号液化参数、眉形支撑上移与增幅、脸型页签 14 行、`adjust_face_shape` 扩到 14 字段） | 已完成 |
| v0.2.18 | 鼻唇精修（鼻翼 / 鼻梁 / 嘴角 / 唇厚四项有符号液化参数、脸型页签 18 行、`adjust_face_shape` 扩到 18 字段） | 已完成 |
| v0.2.19 | 发际线与额头（额头高度 / 发际线 / 太阳穴 / 颅顶高度四项有符号液化参数、脸型页签 22 行、`adjust_face_shape` 扩到 22 字段） | 已完成 |
| v0.2.20 | 颈肩体态（颈部 / 肩宽 / 斜方肌 / 手臂四项有符号参数、美体页签 8 行、`adjust_body` 扩到 8 字段） | 已完成 |
| v0.2.21 | 妆容增强（双眼皮 / 眉毛 / 鼻影 / 发际线阴影 / 美瞳五项有符号参数、妆容页签 10 行、`adjust_makeup` 扩到 10 字段） | 已完成 |
| v0.2.22 | 皮肤细节（黑眼圈 / 法令纹 / 颈纹 / 肤色均匀 / 油光控制五项参数、美颜页签 9 行、`adjust_beauty` 扩到 9 字段） | 已完成 |
| v0.2.23 | 智能与预设（脸型五官推荐与「智能推荐」按钮、`detect_faces` 输出 `recommendation`、清新 / 复古 / 冷艳三个新内置配方、自定义配方保存与 `recipes.json`） | 已完成 |
| v0.2.24 | 参考图网格变形（478 点关键点模型、468 点三角网格仿射变形、参考照片对齐、变形页签与 `apply_mesh_warp` 工具） | 已完成 |
| v0.3.0 | 收尾打磨 | |
| v1.0.0 | 稳定版，性能优化，完整测试覆盖 | |
