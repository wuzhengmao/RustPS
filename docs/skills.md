# 技能与长期记忆（Skills & Memory）

RustPS v0.0.12 支持通过「技能目录」扩展 AI 修图助手的工作方法，并通过「长期记忆」保存用户的长期偏好。两者都保存在应用配置目录（与 `settings.json` 同目录）下。

## 配置目录位置

| 平台 | 配置目录 | 技能目录 | 记忆文件 |
|---|---|---|---|
| Windows | `%APPDATA%/RustPS` | `%APPDATA%/RustPS/skills` | `%APPDATA%/RustPS/memory.json` |
| Linux / macOS（`XDG_CONFIG_HOME` 为绝对路径） | `$XDG_CONFIG_HOME/rustps` | `$XDG_CONFIG_HOME/rustps/skills` | `$XDG_CONFIG_HOME/rustps/memory.json` |
| Linux / macOS（默认） | `~/.config/rustps` | `~/.config/rustps/skills` | `~/.config/rustps/memory.json` |

## 技能目录与 `SKILL.md` 格式

每个技能是 `skills/` 下的一个子目录，子目录名即技能 `id`，目录内放置 `SKILL.md`：

```
~/.config/rustps/skills/
  portrait-retouch/
    SKILL.md
  landscape/
    SKILL.md
```

`SKILL.md` 可使用可选的 front matter（首行 `---` 与下一条 `---` 之间为 `key: value`），支持 `name` 与 `description` 两个字段，其余内容为技能正文：

```markdown
---
name: 人像精修
description: 让人像肤色自然、背景干净的标准流程
---
1. 先调用 get_image_state 查看当前曝光与白平衡。
2. 使用 adjust_exposure 微调曝光（通常不超过 ±0.5 EV）。
3. 使用 adjust_white_balance 将肤色校正到自然暖调。
```

未提供 front matter（或缺少字段）时：

- `name` 缺省为技能目录名（即 `id`）；
- `description` 缺省为正文第一条非空行；
- 无 front matter 时正文为整个文件内容（去除首尾空白）。

技能加载规则：

- 遍历 `skills/` 的每个子目录，读取其中的 `SKILL.md`；目录缺失或子目录没有 `SKILL.md` 时跳过；
- 技能按 `id` 升序排列。

## 技能索引注入与 `use_skill` 工具

为节省上下文，系统提示中只注入技能索引（`id` 与 `description`），不注入正文：

```
可用技能（需要时调用 use_skill 工具读取正文）：
- landscape：风景照的通透与层次处理
- portrait-retouch：让人像肤色自然、背景干净的标准流程
```

当控制器加载到至少一个技能时，模型请求的 `tools` 列表会在 7 个 MCP 修图工具之后额外追加 `use_skill` 工具；没有技能时仍只有 7 个 MCP 工具。

`use_skill` 工具定义：

- 名称：`use_skill`
- 参数：`{"name": "<技能 id 或名称>"}`（`name` 为必填字符串）
- 查找顺序：先精确匹配 `id`，否则忽略大小写匹配 `id` 或 `name`
- 成功返回：`{"ok": true, "skill": "<id>", "name": "...", "description": "...", "body": "..."}`
- 缺少 `name` 参数：`{"ok": false, "error": "use_skill 缺少技能名"}`
- 未知技能：`{"ok": false, "error": "未知技能：<name>"}`（同时记录为失败步骤）

`use_skill` 由对话控制器直接执行，不经过 MCP 工具执行器。

## 长期记忆 `memory.json`

长期记忆保存为配置目录下的 `memory.json`，格式为：

```json
{
  "notes": "喜欢明亮通透的风格\n避免过度锐化"
}
```

- 设置弹窗的 AI 页提供「长期记忆」输入框（`ai-memory-input`），每行一条偏好；点击「保存」时与 LLM 配置一并保存并立即作用于下一次请求。
- 注入系统提示时按行拆分、去除首尾空白并丢弃空行（保留重复条目），格式为：

```
用户长期偏好与约定（请在修图时遵循）：
- 喜欢明亮通透的风格
- 避免过度锐化
```

- `memory.json` 缺失或内容不是合法 JSON 时按无记忆处理。
