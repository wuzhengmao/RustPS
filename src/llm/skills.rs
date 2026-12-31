//! 技能解析、目录加载、索引提示与 `use_skill` 工具定义与执行。

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::settings::{SettingsPlatform, settings_path_for};

/// 单个技能：id 来自目录名，name/description 可来自 front matter，body 为正文。
#[derive(Debug, Clone, PartialEq)]
pub struct Skill {
    pub id: String,
    pub name: String,
    pub description: String,
    pub body: String,
}

/// 按需读取技能正文的工具名。
pub const USE_SKILL_TOOL_NAME: &str = "use_skill";

fn first_non_empty_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("")
        .to_string()
}

/// 解析 `SKILL.md` 内容：可选 YAML 风格 front matter（仅 `---` 之间的 `key: value`）加正文。
pub fn parse_skill(id: &str, content: &str) -> Skill {
    let trimmed = content.trim();
    let lines: Vec<&str> = trimmed.lines().collect();
    let closing = lines
        .first()
        .filter(|line| line.trim() == "---")
        .and_then(|_| {
            lines
                .iter()
                .enumerate()
                .skip(1)
                .find(|(_, line)| line.trim() == "---")
                .map(|(index, _)| index)
        });

    let (name, description, body) = match closing {
        Some(closing) => {
            let mut name = None;
            let mut description = None;
            for line in &lines[1..closing] {
                let Some((key, value)) = line.split_once(':') else {
                    continue;
                };
                let value = value.trim();
                if value.is_empty() {
                    continue;
                }
                match key.trim() {
                    "name" => name = Some(value.to_string()),
                    "description" => description = Some(value.to_string()),
                    _ => {}
                }
            }
            let body = lines[closing + 1..].join("\n").trim().to_string();
            (name, description, body)
        }
        None => (None, None, trimmed.to_string()),
    };

    let description = description.unwrap_or_else(|| first_non_empty_line(&body));
    let name = name.unwrap_or_else(|| id.to_string());
    Skill {
        id: id.to_string(),
        name,
        description,
        body,
    }
}

/// 从目录下每个子目录读取 `SKILL.md`，按 id 升序返回；目录缺失或无技能返回空。
pub fn load_skills_from(dir: &Path) -> Vec<Skill> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut skills = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(id) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let Ok(content) = fs::read_to_string(path.join("SKILL.md")) else {
            continue;
        };
        skills.push(parse_skill(id, &content));
    }
    skills.sort_by(|left, right| left.id.cmp(&right.id));
    skills
}

fn current_platform() -> SettingsPlatform {
    #[cfg(target_os = "windows")]
    {
        SettingsPlatform::Windows
    }
    #[cfg(not(target_os = "windows"))]
    {
        SettingsPlatform::Other
    }
}

/// 配置目录（与 `settings.json` 同目录）下的 `skills` 目录。
pub fn skills_dir() -> Option<PathBuf> {
    settings_path_for(current_platform(), |key| std::env::var_os(key))
        .and_then(|path| path.parent().map(|parent| parent.join("skills")))
}

/// 从平台默认配置目录加载技能。
pub fn load_skills() -> Vec<Skill> {
    skills_dir()
        .map(|dir| load_skills_from(&dir))
        .unwrap_or_default()
}

/// 查找技能：先精确匹配 id，否则忽略大小写匹配 id 或 name。
pub fn find_skill<'a>(skills: &'a [Skill], name: &str) -> Option<&'a Skill> {
    if let Some(skill) = skills.iter().find(|skill| skill.id == name) {
        return Some(skill);
    }
    let lower = name.to_lowercase();
    skills.iter().find(|skill| {
        skill.id.to_lowercase() == lower || skill.name.to_lowercase() == lower
    })
}

/// 生成系统提示中的技能索引片段：只列 id 与描述，不注入正文。
pub fn skills_index_prompt(skills: &[Skill]) -> String {
    if skills.is_empty() {
        return String::new();
    }
    let mut prompt = String::from("\n\n可用技能（需要时调用 use_skill 工具读取正文）：");
    for skill in skills {
        prompt.push_str(&format!("\n- {}：{}", skill.id, skill.description));
    }
    prompt
}

/// 返回 `use_skill` 工具的 OpenAI 函数工具定义。
pub fn skill_tool_definitions() -> Vec<Value> {
    vec![json!({
        "type": "function",
        "function": {
            "name": USE_SKILL_TOOL_NAME,
            "description": "读取指定技能的完整正文与操作步骤。当任务匹配系统提示中列出的可用技能时，先调用本工具获取该技能的正文，再按正文指导完成修图。",
            "parameters": {
                "type": "object",
                "properties": {
                    "name": {
                        "type": "string",
                        "description": "技能 id"
                    }
                },
                "required": ["name"]
            }
        }
    })]
}

/// 执行 `use_skill` 工具调用，返回结构化结果。
pub fn execute_skill_tool(skills: &[Skill], _name: &str, arguments: &Value) -> Value {
    let Some(skill_name) = arguments.get("name").and_then(Value::as_str) else {
        return json!({ "ok": false, "error": "use_skill 缺少技能名" });
    };
    match find_skill(skills, skill_name) {
        Some(skill) => json!({
            "ok": true,
            "skill": skill.id,
            "name": skill.name,
            "description": skill.description,
            "body": skill.body,
        }),
        None => json!({ "ok": false, "error": format!("未知技能：{skill_name}") }),
    }
}
