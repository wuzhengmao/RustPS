use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use rustps::engine::{Recipe, RecipeId};
use rustps::recipe_store::{
    CustomRecipe, CustomRecipeStore, DEFAULT_RECIPE_NAME_PREFIX, MAX_CUSTOM_RECIPES, MAX_RECIPE_NAME_CHARS,
    RECIPES_FILE_NAME, default_recipe_name, load_from, normalize_recipe_name, recipes_path_for,
    save_to,
};
use rustps::settings::SettingsPlatform;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rustps-recipe-store-{}-{tag}-{id}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn entry(id: &str, name: &str, updated_at: u64) -> CustomRecipe {
    CustomRecipe {
        id: id.to_string(),
        name: name.to_string(),
        recipe: RecipeId::Refined.recipe(),
        updated_at,
    }
}

fn env_from(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
    let map: Vec<(String, String)> = pairs
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect();
    move |key: &str| {
        map.iter()
            .find(|(k, _)| k == key)
            .map(|(_, value)| OsString::from(value))
    }
}

#[test]
fn store_empty_next_id_is_custom_one() {
    let store = CustomRecipeStore::default();
    assert!(store.is_empty());
    assert_eq!(store.next_number(), 1);
    assert_eq!(store.next_id(), "custom-1");
}

#[test]
fn store_upsert_replaces_and_increments_id() {
    let mut store = CustomRecipeStore::default();
    store.upsert(entry("custom-1", "第一套", 10));
    assert_eq!(store.recipes.len(), 1);
    assert_eq!(store.next_id(), "custom-2");

    store.upsert(entry("custom-1", "改过的", 20));
    assert_eq!(store.recipes.len(), 1);
    assert_eq!(store.get("custom-1").expect("应有条目").name, "改过的");

    store.upsert(entry("custom-3", "第三套", 30));
    assert_eq!(store.next_number(), 4);
    assert_eq!(store.next_id(), "custom-4");
}

#[test]
fn store_evicts_oldest_beyond_limit() {
    let mut store = CustomRecipeStore::default();
    for index in 0..MAX_CUSTOM_RECIPES {
        store.upsert(entry(
            &format!("custom-{}", index + 1),
            &format!("配方{index}"),
            index as u64,
        ));
    }
    assert_eq!(store.recipes.len(), MAX_CUSTOM_RECIPES);

    store.upsert(entry("custom-999", "最新", u64::MAX));
    assert_eq!(store.recipes.len(), MAX_CUSTOM_RECIPES);
    assert!(store.get("custom-1").is_none(), "最旧的一条应被淘汰");
    assert!(store.get("custom-999").is_some());
}

#[test]
fn store_eviction_prefers_lowest_id_on_tie() {
    let mut store = CustomRecipeStore::default();
    for index in 0..MAX_CUSTOM_RECIPES {
        store.upsert(entry(
            &format!("custom-{}", index + 1),
            &format!("配方{index}"),
            5,
        ));
    }
    store.upsert(entry("custom-999", "同时间", 5));
    assert!(store.get("custom-1").is_none(), "同时间应淘汰 id 最小者");
    assert!(store.get("custom-2").is_some());
}

#[test]
fn store_get_remove_and_sorted() {
    let mut store = CustomRecipeStore::default();
    store.upsert(entry("custom-1", "旧", 10));
    store.upsert(entry("custom-2", "新", 30));
    store.upsert(entry("custom-3", "中", 20));

    let ids: Vec<&str> = store.sorted().into_iter().map(|item| item.id.as_str()).collect();
    assert_eq!(ids, vec!["custom-2", "custom-3", "custom-1"]);

    assert!(store.get("custom-2").is_some());
    assert!(store.get("missing").is_none());
    assert!(store.remove("custom-2"));
    assert!(!store.remove("custom-2"));
    assert!(store.get("custom-2").is_none());
    assert_eq!(store.recipes.len(), 2);
}

#[test]
fn store_default_and_normalized_names() {
    assert_eq!(DEFAULT_RECIPE_NAME_PREFIX, "自定义 ");
    assert_eq!(default_recipe_name(3), "自定义 3");
    assert_eq!(normalize_recipe_name("  清晨  ", 1), "清晨");
    assert_eq!(normalize_recipe_name("   ", 4), "自定义 4");
    assert_eq!(normalize_recipe_name("", 5), "自定义 5");

    let long = "一二三四五六七八九十一二三四五六七八九十一二三四五六七八九十";
    let normalized = normalize_recipe_name(long, 1);
    assert_eq!(normalized.chars().count(), MAX_RECIPE_NAME_CHARS);
    assert_eq!(normalized, "一二三四五六七八九十一二三四五六七八九十一二三四");
}

#[test]
fn store_path_rules_match_drafts() {
    assert_eq!(RECIPES_FILE_NAME, "recipes.json");

    let windows = recipes_path_for(
        SettingsPlatform::Windows,
        env_from(&[("APPDATA", "C:\\Users\\me\\AppData\\Roaming")]),
    );
    assert_eq!(
        windows,
        Some(PathBuf::from("C:\\Users\\me\\AppData\\Roaming\\RustPS").join(RECIPES_FILE_NAME))
    );
    assert_eq!(
        recipes_path_for(SettingsPlatform::Windows, env_from(&[("APPDATA", "")])),
        None
    );

    let xdg = recipes_path_for(
        SettingsPlatform::Other,
        env_from(&[("XDG_CONFIG_HOME", "/home/me/.config")]),
    );
    assert_eq!(
        xdg,
        Some(
            PathBuf::from("/home/me/.config")
                .join("rustps")
                .join(RECIPES_FILE_NAME)
        )
    );

    let home = recipes_path_for(
        SettingsPlatform::Other,
        env_from(&[("XDG_CONFIG_HOME", "relative"), ("HOME", "/home/me")]),
    );
    assert_eq!(
        home,
        Some(
            PathBuf::from("/home/me")
                .join(".config")
                .join("rustps")
                .join(RECIPES_FILE_NAME)
        )
    );
    assert_eq!(recipes_path_for(SettingsPlatform::Other, env_from(&[])), None);
}

#[test]
fn store_save_and_load_roundtrip() {
    let dir = TempDir::new("roundtrip");
    let path = dir.path().join("nested").join(RECIPES_FILE_NAME);
    let mut store = CustomRecipeStore::default();
    store.upsert(entry("custom-1", "清晨", 100));
    store.upsert(entry("custom-2", "夜色", 200));

    save_to(&path, &store).expect("保存应成功");
    assert!(path.exists(), "应自动创建父目录并写盘");
    let loaded = load_from(&path);
    assert_eq!(loaded, store);
}

#[test]
fn store_load_missing_and_corrupt_returns_empty() {
    let dir = TempDir::new("corrupt");
    assert!(load_from(&dir.path().join("missing.json")).is_empty());

    let broken = dir.path().join("broken.json");
    std::fs::write(&broken, "{not json").expect("write broken");
    assert!(load_from(&broken).is_empty());

    let empty_object = dir.path().join("empty.json");
    std::fs::write(&empty_object, "{}").expect("write empty object");
    assert!(load_from(&empty_object).is_empty());

    let wrong_shape = dir.path().join("shape.json");
    std::fs::write(&wrong_shape, r#"{"recipes": 42}"#).expect("write wrong shape");
    assert!(load_from(&wrong_shape).is_empty());
}

#[test]
fn recipe_json_roundtrip_and_defaults() {
    let recipe = RecipeId::Cool.recipe();
    let json = serde_json::to_string(&recipe).expect("序列化配方");
    let back: Recipe = serde_json::from_str(&json).expect("反序列化配方");
    assert_eq!(back, recipe);

    let empty: Recipe = serde_json::from_str("{}").expect("空对象按默认恢复");
    assert!(empty.is_identity());
    assert_eq!(empty, Recipe::default());

    let partial: Recipe =
        serde_json::from_str(r#"{"beauty":{"smooth":0.4},"background_blur":{"strength":0.2}}"#)
            .expect("旧字段缺省恢复");
    assert_eq!(partial.beauty.smooth, 0.4);
    assert_eq!(partial.background_blur.strength, 0.2);
    assert_eq!(partial.face_shape, Default::default());
}
