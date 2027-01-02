use rustps::ui::adjust_bar::AdjustTab;
use rustps::ui::sidebar::{
    SIDEBAR_PANEL_WIDTH, SIDEBAR_RAIL_WIDTH, SidebarCategory, category_button_id,
    category_for_tab,
};

#[test]
fn sidebar_categories_order_and_labels() {
    assert_eq!(SidebarCategory::ALL.len(), 7);
    let ids: Vec<&str> = SidebarCategory::ALL
        .iter()
        .map(SidebarCategory::id)
        .collect();
    assert_eq!(
        ids,
        vec![
            "basic", "color", "detail", "portrait", "region", "repair", "crop"
        ]
    );
    let labels: Vec<&str> = SidebarCategory::ALL
        .iter()
        .map(SidebarCategory::label)
        .collect();
    assert_eq!(
        labels,
        vec!["基础", "调色", "细节", "人像", "区域", "修复", "裁剪"]
    );
}

#[test]
fn sidebar_category_tabs_map_to_adjust_tabs() {
    assert_eq!(
        SidebarCategory::Basic.tabs().to_vec(),
        vec![
            AdjustTab::Exposure,
            AdjustTab::WhiteBalance,
            AdjustTab::Tone
        ]
    );
    assert_eq!(
        SidebarCategory::Color.tabs().to_vec(),
        vec![AdjustTab::Filter, AdjustTab::Levels, AdjustTab::Curve]
    );
    assert_eq!(
        SidebarCategory::Detail.tabs().to_vec(),
        vec![AdjustTab::Detail]
    );
    assert_eq!(
        SidebarCategory::Portrait.tabs().to_vec(),
        vec![
            AdjustTab::Cutout,
            AdjustTab::Beauty,
            AdjustTab::Face,
            AdjustTab::Body,
            AdjustTab::Makeup,
            AdjustTab::BackgroundBlur,
            AdjustTab::Recipe,
            AdjustTab::MeshWarp,
        ]
    );
    assert!(SidebarCategory::Region.tabs().is_empty());
    assert!(SidebarCategory::Repair.tabs().is_empty());
    assert!(SidebarCategory::Crop.tabs().is_empty());
    assert_eq!(
        SidebarCategory::Basic.default_tab(),
        Some(AdjustTab::Exposure)
    );
    assert_eq!(SidebarCategory::Crop.default_tab(), None);
    assert_eq!(
        SidebarCategory::Color.default_tab(),
        Some(AdjustTab::Filter)
    );
}

#[test]
fn sidebar_category_for_tab_maps_every_tab() {
    let cases = [
        (AdjustTab::Exposure, SidebarCategory::Basic),
        (AdjustTab::WhiteBalance, SidebarCategory::Basic),
        (AdjustTab::Tone, SidebarCategory::Basic),
        (AdjustTab::Filter, SidebarCategory::Color),
        (AdjustTab::Levels, SidebarCategory::Color),
        (AdjustTab::Curve, SidebarCategory::Color),
        (AdjustTab::Detail, SidebarCategory::Detail),
        (AdjustTab::Cutout, SidebarCategory::Portrait),
        (AdjustTab::Beauty, SidebarCategory::Portrait),
        (AdjustTab::Face, SidebarCategory::Portrait),
        (AdjustTab::Body, SidebarCategory::Portrait),
        (AdjustTab::Makeup, SidebarCategory::Portrait),
        (AdjustTab::BackgroundBlur, SidebarCategory::Portrait),
        (AdjustTab::Recipe, SidebarCategory::Portrait),
        (AdjustTab::MeshWarp, SidebarCategory::Portrait),
        (AdjustTab::Region, SidebarCategory::Region),
    ];
    assert_eq!(cases.len(), 16);
    for (tab, expected) in cases {
        assert_eq!(category_for_tab(tab), expected, "tab {tab:?}");
    }
}

#[test]
fn sidebar_dimensions_leave_room_for_canvas() {
    assert_eq!(SIDEBAR_RAIL_WIDTH, 68.0);
    assert_eq!(SIDEBAR_PANEL_WIDTH, 340.0);
    let remaining = 1024.0 - SIDEBAR_RAIL_WIDTH - SIDEBAR_PANEL_WIDTH - 380.0;
    assert_eq!(remaining, 236.0);
    assert!(remaining > 0.0);
}

#[test]
fn sidebar_button_ids_format_category() {
    assert_eq!(
        category_button_id(SidebarCategory::Basic),
        "sidebar-cat-basic"
    );
    assert_eq!(
        category_button_id(SidebarCategory::Repair),
        "sidebar-cat-repair"
    );
    assert_eq!(
        category_button_id(SidebarCategory::Crop),
        "sidebar-cat-crop"
    );
}
