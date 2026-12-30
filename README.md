# RustPS

AI 自然语言修图软件 —— 用户在对话框里描述修图需求，AI 通过 MCP 协议操控修图引擎，用户在预览窗口里所见即所得。

当前版本 `0.0.1`，处于骨架阶段：已完成图片加载与预览（F-IMG），修图引擎算法尚未实现。

## 技术栈

| 组件 | 选型 | 说明 |
| --- | --- | --- |
| 语言 | Rust edition 2024 | `rust-toolchain.toml` 锁定 stable channel |
| UI | GPUI `0.3`（crates.io） | 依赖 `gpui` + `gpui_platform`，Linux 开启 `wayland` / `x11` 特性 |
| MCP | [`rmcp`](https://crates.io/crates/rmcp) 3.17 | 官方 Rust SDK，stdio transport |
| 图像 | [`image`](https://crates.io/crates/image) 0.25 | 加载 / 保存 / RGBA8 像素缓冲 |

## 目录结构

```
src/
├── main.rs      # 入口：启动 GPUI，创建 1400x900 的 "RustPS" 窗口
├── lib.rs       # 库入口，供集成测试与 main.rs 复用模块
├── app.rs       # App 视图：持有图片状态与对话状态
├── ui/
│   ├── preview.rs   # 图片预览面板（纹理上传、缩放、平移）
│   ├── status_bar.rs # 底部状态栏（路径、尺寸、缩放、错误提示）
│   ├── chat.rs      # 对话面板
│   └── theme.rs     # 主题配色
├── engine/
│   ├── image.rs         # 图片数据模型 ImageDocument
│   ├── exposure.rs      # 曝光调整
│   ├── crop.rs          # 裁剪 / 旋转
│   └── white_balance.rs # 白平衡
└── mcp/
    ├── server.rs  # rmcp Server：暴露修图工具
    └── tools.rs   # 工具参数定义与到 engine 的映射
tests/
└── integration_test.rs
```

`engine` 里每个操作实现 `ImageOperation` trait（`name` + `apply`），`mcp::tools` 里的参数结构
`Deserialize + JsonSchema`，`mcp::server::RustPsServer` 用 `#[tool_router]` / `#[tool_handler]`
把它们注册成 MCP 工具，并操作与 UI 共享的 `Arc<Mutex<Option<ImageDocument>>>`。

## 构建与运行

```sh
cargo check                # 编译检查
cargo run                  # 启动 GUI
cargo run -- --mcp         # 以 stdio MCP server 模式运行（供 AI 客户端连接）
```

Linux 上 GPUI 依赖系统的 freetype / fontconfig / xkbcommon 开发包：

```sh
sudo apt-get install -y libfreetype-dev libfontconfig1-dev libxkbcommon-dev
```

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

## 待实现

- `engine/*`：曝光、裁剪/旋转、白平衡的像素级实现（当前为空实现）。
- `ui/chat.rs`：输入框与真正的 LLM 会话，把 AI 回复写入 `ChatState`。
- `app.rs` / `mcp/server.rs`：GUI 与 stdio server 之间的实时状态同步。
- `预览纹理缓存`：目前按 `(name, width, height)` 判断是否重建，后续原地改像素的操作需要同步刷新纹理。
