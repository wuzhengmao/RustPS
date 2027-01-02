use rustps::ui::adjust_bar::AdjustTab;
use rustps::ui::control_row::{ValueField, value_range};
use rustps::ui::mesh_warp_bar::{MESH_WARP_CLEAR_ID, MESH_WARP_LOAD_ID, MESH_WARP_STATUS_ID};
use rustps::ui::sidebar::SidebarCategory;

#[test]
fn mesh_warp_value_field_matches_design() {
    let field = ValueField::MeshWarpStrength;
    assert_eq!(field.id(), "mesh-warp-strength");
    assert_eq!(field.label(), "参考强度");
    assert_eq!(value_range(field), (0.0, 1.0, 0.05));
    assert!(ValueField::ALL.contains(&field));
    assert_eq!(ValueField::ALL.last(), Some(&ValueField::MeshWarpStrength));
    assert_eq!(field.index(), ValueField::ALL.len() - 1);
}

#[test]
fn mesh_warp_tab_and_bar_constants() {
    assert_eq!(MESH_WARP_LOAD_ID, "mesh-warp-load");
    assert_eq!(MESH_WARP_CLEAR_ID, "mesh-warp-clear");
    assert_eq!(MESH_WARP_STATUS_ID, "mesh-warp-status");
    let tabs = SidebarCategory::Portrait.tabs();
    assert_eq!(tabs.len(), 8);
    assert_eq!(tabs.last(), Some(&AdjustTab::MeshWarp));
    assert_eq!(
        rustps::ui::sidebar::category_for_tab(AdjustTab::MeshWarp),
        SidebarCategory::Portrait
    );
}
