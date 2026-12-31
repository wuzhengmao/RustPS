# 在 DSH 中注册 RustPS MCP

RustPS 提供 `rustps --mcp` 子命令，启动基于 stdio 传输的 MCP 服务器，暴露修图引擎的 7 个工具。本文说明如何用 DSH（DeepSeek Harness）CLI 的 `--patch` 临时注册该 MCP 服务器，并在 DSH 会话中完成修图。

## 前置条件

- 已安装 DSH CLI（`dsh`），且本机存在可用的 `~/.dsh/profiles`（例如其中的 `headless` profile）。
- 已构建 RustPS 可执行文件：在仓库根目录执行 `cargo build`（调试版 `target/debug/rustps`）或 `cargo build --release`（发布版 `target/release/rustps`，Windows 下为 `rustps.exe`）。

## 临时注册（`--patch`）

复制 [`docs/dsh/rustps-mcp.patch.yml`](dsh/rustps-mcp.patch.yml)，把 `command` 的占位 `<RustPS 可执行文件绝对路径>` 替换为 RustPS 可执行文件的绝对路径，然后运行：

```sh
dsh --profile headless \
  --patch path/to/rustps-mcp.patch.yml \
  --json "把图片调亮一点并保存"
```

- `--patch` 只在本次命令中临时生效，不会修改 DSH 自身配置或安装目录。
- 补丁中 `llm-pi-ai`、`agent-default-model` 两段把模型指向 `127.0.0.1:18766` 的假服务，仅用于离线演示与端到端测试。接入真实模型时，把 `baseURL`、`apiKeyEnv`、`models` 换为自己的 OpenAI 兼容服务；如果 DSH 自身已经配置好 provider，只需复制下面这段 `insert`：

```yaml
- insert:
    - id: mcp-rustps
      name: '@deepseek-ai/dsh-mcp-client'
      config:
        serverName: rustps
        transport: stdio
        command: '/abs/path/to/rustps'
        args: ['--mcp']
        failOnStartupError: true
        startupTimeoutMs: 15000
```

- `apiKeyEnv` 填写环境变量名而不是密钥本身，例如先 `export MY_LLM_API_KEY=...`，再在补丁中写 `apiKeyEnv: MY_LLM_API_KEY`；不要把 API Key 写进补丁文件。

## 工具名前缀

DSH 会把 MCP 工具统一命名为 `mcp__<serverName>__<toolName>`。本模板的 `serverName` 为 `rustps`，因此语言模型看到的 7 个工具是：

| 工具名 | 作用 |
|---|---|
| `mcp__rustps__open_image` | 打开指定路径的图片，并把编辑参数重置为默认值 |
| `mcp__rustps__save_image` | 把当前渲染结果按目标路径扩展名编码保存 |
| `mcp__rustps__get_image_state` | 查询当前打开的图片与全部编辑参数 |
| `mcp__rustps__adjust_exposure` | 把曝光设为绝对 EV 值（-5 到 5，正值变亮） |
| `mcp__rustps__rotate` | 把顺时针旋转角度设为绝对值（度） |
| `mcp__rustps__crop` | 按像素坐标 `(x, y, width, height)` 裁剪 |
| `mcp__rustps__adjust_white_balance` | 设置色温（2000–50000 K，6500 中性）与色调（-1 到 1） |

所有工具返回结构化 JSON：成功为 `{"ok": true, ...}`，失败为 `{"ok": false, "error": "..."}`；失败时 MCP 结果同时标记 `isError`。

## 在 DSH 会话中修图

向 DSH 发送自然语言任务，例如「把图片调亮一点并保存」。典型调用序列为：

1. `mcp__rustps__open_image`，参数 `{"path": "/abs/path/input.png"}`
2. `mcp__rustps__adjust_exposure`，参数 `{"ev": 1.0}`
3. `mcp__rustps__save_image`，参数 `{"path": "/abs/path/output.png"}`
4. 模型根据工具结果给出文本回复（如「已完成修图并保存。」）

`--json` 模式输出 NDJSON 事件，关键片段示例：

```json
{"type":"tool_call","callId":"call_0","tool":"mcp__rustps__open_image","input":{"path":"/path/to/input.png"}}
{"type":"tool_result","callId":"call_0","status":"completed","result":"{\"ok\":true,\"path\":\"/path/to/input.png\",\"width\":16,\"height\":16,\"format\":\"png\"}"}
{"type":"tool_call","callId":"call_1","tool":"mcp__rustps__adjust_exposure","input":{"ev":1}}
{"type":"tool_result","callId":"call_1","status":"completed","result":"{\"ok\":true,\"before\":{\"exposure_ev\":0.0,\"rotation_degrees\":0.0,\"crop\":null,\"temperature_k\":6500.0,\"tint\":0.0},\"after\":{\"exposure_ev\":1.0,\"rotation_degrees\":0.0,\"crop\":null,\"temperature_k\":6500.0,\"tint\":0.0}}"}
{"type":"tool_call","callId":"call_2","tool":"mcp__rustps__save_image","input":{"path":"/path/to/output.png"}}
{"type":"tool_result","callId":"call_2","status":"completed","result":"{\"ok\":true,\"path\":\"/path/to/output.png\",\"width\":16,\"height\":16}"}
{"type":"final","sessionId":"session-...","reason":{"kind":"completed"},"text":"已完成修图并保存。"}
```

## 运行端到端测试

端到端测试位于 `tests/dsh_mcp_e2e.rs`（测试名 `dsh_registers_rustps_mcp_and_edits_image`），默认门控：

- 未设置 `RUSTPS_DSH_E2E=1` 时直接返回并通过，并在 stdout 打印跳过原因（普通 `cargo test` 不依赖 dsh、不联网）。
- `dsh` 查找顺序：环境变量 `RUSTPS_DSH_BIN`，其次 `PATH` 中的 `dsh`；找不到时同样打印跳过原因并通过。

真实运行：

```sh
PATH=/home/wuzm/.nvm/versions/node/v26.15.1/bin:$PATH \
RUSTPS_DSH_E2E=1 \
cargo test --test dsh_mcp_e2e -- --nocapture
```

若 `dsh` 是指向 Node 脚本的 shebang 入口（`#!/usr/bin/env node`），需要保证 `PATH` 中包含 node（如上例）。也可以直接用 `RUSTPS_DSH_BIN=/path/to/dsh` 指定可执行文件。

测试自包含、离线：

- 在 `127.0.0.1` 随机端口启动假 OpenAI 兼容 SSE 服务，按请求中 `role: "tool"` 消息条数推进脚本：`open_image` → `adjust_exposure`（`ev=1.0`）→ `save_image` → 文本回复；`tools` 为空的辅助请求直接返回文本且不推进脚本。
- 动态生成临时补丁 YAML 并写入临时目录，以临时 `DSH_HOME` 运行 `dsh --profile headless --patch <yaml> --json "把图片调亮一点并保存"`；临时 `DSH_HOME` 通过软链复用真实 `~/.dsh/profiles`（及存在时的 `~/.dsh/skills`），会话写入临时目录，不污染真实 `~/.dsh/sessions`。Windows 下无法建软链时退化为真实 `DSH_HOME`，并清理本次新建的会话目录。
- 断言退出码为 0、`final` 事件 `reason.kind == "completed"` 且文本匹配、三个工具调用均有 `status == "completed"` 且 `result` 含 `"ok":true` 的结果、假服务收到的 `tools` 包含全部 7 个 `mcp__rustps__*`、输出 PNG 可解码且尺寸 16×16、像素 R/G/B 均大于输入 100。
- 超时 120 秒；测试结束（含失败）清理临时目录、子进程与监听端口。
