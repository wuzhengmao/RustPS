use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use rustps::llm::skills::{
    Skill, USE_SKILL_TOOL_NAME, execute_skill_tool, find_skill, load_skills_from, parse_skill,
    skill_tool_definitions, skills_index_prompt,
};
use serde_json::json;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-skills-{}-{tag}-{id}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("创建临时目录");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn make_skill(id: &str, name: &str, description: &str, body: &str) -> Skill {
    Skill {
        id: id.to_string(),
        name: name.to_string(),
        description: description.to_string(),
        body: body.to_string(),
    }
}

#[test]
fn parse_skill_with_front_matter() {
    let content = "---\nname: 人像精修\ndescription: 让人像肤色自然\n---\n\n1. 先查看状态\n2. 调整曝光\n";
    let skill = parse_skill("portrait", content);
    assert_eq!(skill.id, "portrait");
    assert_eq!(skill.name, "人像精修");
    assert_eq!(skill.description, "让人像肤色自然");
    assert_eq!(skill.body, "1. 先查看状态\n2. 调整曝光");

    // 缺少 name 时回退到 id，缺少 description 时回退到正文第一条非空行
    let partial = parse_skill(
        "geo",
        "---\ndescription: 几何校正\n---\n首行说明\n第二行说明",
    );
    assert_eq!(partial.id, "geo");
    assert_eq!(partial.name, "geo");
    assert_eq!(partial.description, "几何校正");
    assert_eq!(partial.body, "首行说明\n第二行说明");

    let no_description = parse_skill("plain", "---\nname:  自定义名称  \n---\n\n第一条正文\n第二条正文\n");
    assert_eq!(no_description.name, "自定义名称");
    assert_eq!(no_description.description, "第一条正文");
    assert_eq!(no_description.body, "第一条正文\n第二条正文");
}

#[test]
fn parse_skill_without_front_matter_uses_first_line() {
    let content = "\n  先调曝光  \n再微调白平衡\n";
    let skill = parse_skill("basic", content);
    assert_eq!(skill.id, "basic");
    assert_eq!(skill.name, "basic");
    assert_eq!(skill.description, "先调曝光");
    assert_eq!(skill.body, content.trim());
}

#[test]
fn load_skills_from_reads_skill_md_sorted() {
    let dir = TempDir::new("load");
    let alpha = dir.path().join("alpha");
    let zeta = dir.path().join("zeta");
    let empty = dir.path().join("empty");
    std::fs::create_dir_all(&alpha).unwrap();
    std::fs::create_dir_all(&zeta).unwrap();
    std::fs::create_dir_all(&empty).unwrap();
    std::fs::write(
        alpha.join("SKILL.md"),
        "---\nname: 甲技能\ndescription: 甲的描述\n---\n甲正文",
    )
    .unwrap();
    std::fs::write(zeta.join("SKILL.md"), "乙第一行\n乙第二行").unwrap();
    std::fs::write(dir.path().join("note.txt"), "不是技能目录").unwrap();

    let skills = load_skills_from(dir.path());
    assert_eq!(skills.len(), 2);
    assert_eq!(skills[0].id, "alpha");
    assert_eq!(skills[0].name, "甲技能");
    assert_eq!(skills[0].description, "甲的描述");
    assert_eq!(skills[0].body, "甲正文");
    assert_eq!(skills[1].id, "zeta");
    assert_eq!(skills[1].name, "zeta");
    assert_eq!(skills[1].description, "乙第一行");
    assert_eq!(skills[1].body, "乙第一行\n乙第二行");
}

#[test]
fn load_skills_from_missing_dir_is_empty() {
    let dir = TempDir::new("missing");
    let missing = dir.path().join("does-not-exist");
    assert!(load_skills_from(&missing).is_empty());
}

#[test]
fn find_skill_matches_id_case_insensitive() {
    let skills = vec![
        make_skill("portrait-retouch", "人像精修", "肤色自然", "正文"),
        Skill {
            id: "Landscape".to_string(),
            name: "风景".to_string(),
            description: "通透".to_string(),
            body: "正文".to_string(),
        },
    ];

    assert_eq!(find_skill(&skills, "portrait-retouch").unwrap().id, "portrait-retouch");
    assert_eq!(find_skill(&skills, "PORTRAIT-RETOUCH").unwrap().id, "portrait-retouch");
    assert_eq!(find_skill(&skills, "人像精修").unwrap().id, "portrait-retouch");
    assert_eq!(find_skill(&skills, "landscape").unwrap().id, "Landscape");
    assert_eq!(find_skill(&skills, "风景").unwrap().id, "Landscape");
    assert!(find_skill(&skills, "missing").is_none());

    // 精确 id 匹配优先于忽略大小写的名称匹配
    let priority = vec![
        Skill {
            id: "foo".to_string(),
            name: "bar".to_string(),
            description: String::new(),
            body: String::new(),
        },
        Skill {
            id: "other".to_string(),
            name: "foo".to_string(),
            description: String::new(),
            body: String::new(),
        },
    ];
    assert_eq!(find_skill(&priority, "foo").unwrap().id, "foo");
}

#[test]
fn skills_index_prompt_lists_id_and_description() {
    let skills = vec![
        make_skill("alpha", "甲", "描述甲", "SECRET_BODY_A"),
        make_skill("beta", "乙", "描述乙", "SECRET_BODY_B"),
    ];
    let prompt = skills_index_prompt(&skills);
    assert!(prompt.starts_with("\n\n"), "{prompt}");
    assert!(prompt.contains("可用技能（需要时调用 use_skill 工具读取正文）："), "{prompt}");
    assert!(prompt.contains("\n- alpha：描述甲"), "{prompt}");
    assert!(prompt.contains("\n- beta：描述乙"), "{prompt}");
    assert!(!prompt.contains("SECRET_BODY"), "索引提示不应包含技能正文：{prompt}");
}

#[test]
fn skills_index_prompt_empty_for_no_skills() {
    assert_eq!(skills_index_prompt(&[]), "");
}

#[test]
fn skill_tool_definitions_has_use_skill_schema() {
    let tools = skill_tool_definitions();
    assert_eq!(tools.len(), 1);
    let tool = &tools[0];
    assert_eq!(tool["type"], "function");
    assert_eq!(tool["function"]["name"], USE_SKILL_TOOL_NAME);
    assert_eq!(tool["function"]["name"], "use_skill");
    let description = tool["function"]["description"]
        .as_str()
        .expect("工具描述应为字符串");
    assert!(!description.is_empty());
    assert!(description.contains("技能"), "{description}");
    let parameters = &tool["function"]["parameters"];
    assert_eq!(parameters["type"], "object");
    assert_eq!(parameters["properties"]["name"]["type"], "string");
    assert_eq!(parameters["properties"]["name"]["description"], "技能 id");
    assert_eq!(parameters["required"], json!(["name"]));
}

#[test]
fn execute_skill_tool_returns_skill_body() {
    let skills = vec![make_skill(
        "portrait",
        "人像精修",
        "让人像肤色自然",
        "第一步：调用 get_image_state 查看当前参数",
    )];

    let result = execute_skill_tool(&skills, "use_skill", &json!({ "name": "portrait" }));
    assert_eq!(result["ok"], true);
    assert_eq!(result["skill"], "portrait");
    assert_eq!(result["name"], "人像精修");
    assert_eq!(result["description"], "让人像肤色自然");
    assert_eq!(result["body"], "第一步：调用 get_image_state 查看当前参数");

    // 按名称查找（忽略大小写）
    let by_name = execute_skill_tool(&skills, "use_skill", &json!({ "name": "PORTRAIT" }));
    assert_eq!(by_name["ok"], true);
    assert_eq!(by_name["skill"], "portrait");
    let by_chinese_name =
        execute_skill_tool(&skills, "use_skill", &json!({ "name": "人像精修" }));
    assert_eq!(by_chinese_name["ok"], true);
    assert_eq!(by_chinese_name["skill"], "portrait");

    // 缺少参数或参数类型错误
    let missing = execute_skill_tool(&skills, "use_skill", &json!({}));
    assert_eq!(missing["ok"], false);
    assert_eq!(missing["error"], "use_skill 缺少技能名");
    let non_string = execute_skill_tool(&skills, "use_skill", &json!({ "name": 42 }));
    assert_eq!(non_string["ok"], false);
    assert_eq!(non_string["error"], "use_skill 缺少技能名");
}

#[test]
fn execute_skill_tool_unknown_returns_error() {
    let skills = vec![make_skill("portrait", "人像精修", "肤色自然", "正文")];
    let result = execute_skill_tool(&skills, "use_skill", &json!({ "name": "missing" }));
    assert_eq!(result["ok"], false);
    assert_eq!(result["error"], "未知技能：missing");
}
