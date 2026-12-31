use rustps::engine::filter::{ALL, FilterPreset};
use rustps::ui::filter_bar;

#[test]
fn filter_presets_cover_six_entries_in_order() {
    let ids: Vec<&str> = ALL.iter().map(FilterPreset::id).collect();
    assert_eq!(
        ids,
        ["none", "black_white", "sepia", "warm", "cool", "vivid"]
    );
    let names: Vec<&str> = ALL.iter().map(FilterPreset::display_name).collect();
    for name in &names {
        assert!(!name.is_empty());
    }
    let unique: std::collections::BTreeSet<&str> = names.iter().copied().collect();
    assert_eq!(unique.len(), 6);
}

#[test]
fn filter_button_ids_are_unique() {
    let ids: Vec<String> = ALL.iter().map(|preset| filter_bar::button_id(*preset)).collect();
    let unique: std::collections::BTreeSet<&String> = ids.iter().collect();
    assert_eq!(unique.len(), 6);
    for id in &ids {
        assert!(id.starts_with("filter-"), "unexpected button id: {id}");
    }
    assert_eq!(filter_bar::button_id(FilterPreset::BlackWhite), "filter-black_white");
}
