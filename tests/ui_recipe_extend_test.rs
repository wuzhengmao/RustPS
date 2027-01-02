use rustps::engine::RecipeId;
use rustps::ui::control_row::{PANEL_INNER_WIDTH, ROW_GAP, ROW_HEIGHT, panel_height};
use rustps::ui::face_shape_bar::FACE_RECOMMEND_ID;
use rustps::ui::recipe_bar::{
    RECIPE_BUTTON_WIDTH, RECIPE_NAME_INPUT_ID, RECIPE_PANEL_ROWS, RECIPE_SAVE_CUSTOM_ID,
    custom_recipe_button_id, custom_recipe_delete_id, recipe_panel_height,
};

#[test]
fn face_recommend_button_id_matches_design() {
    assert_eq!(FACE_RECOMMEND_ID, "face-recommend");
}

#[test]
fn custom_recipe_button_and_save_ids_match_design() {
    assert_eq!(RECIPE_SAVE_CUSTOM_ID, "recipe-save-custom");
    assert_eq!(custom_recipe_button_id("custom-1"), "recipe-custom-1");
    assert_eq!(
        custom_recipe_delete_id("custom-1"),
        "recipe-delete-custom-1"
    );
}

#[test]
fn recipe_name_input_id_and_width_match_design() {
    assert_eq!(RECIPE_NAME_INPUT_ID, "recipe-name-input");
    assert_eq!(RECIPE_BUTTON_WIDTH, PANEL_INNER_WIDTH);
    assert_eq!(RECIPE_BUTTON_WIDTH, 316.0);
}

#[test]
fn recipe_panel_rows_and_height_include_custom_rows() {
    assert_eq!(RecipeId::ALL.len(), 8);
    assert_eq!(RECIPE_PANEL_ROWS, RecipeId::ALL.len() + 3);
    assert_eq!(RECIPE_PANEL_ROWS, 11);

    assert_eq!(recipe_panel_height(0), panel_height(RECIPE_PANEL_ROWS));
    assert_eq!(recipe_panel_height(0), 11.0 * ROW_HEIGHT + 10.0 * ROW_GAP);
    assert_eq!(recipe_panel_height(0), 432.0);

    assert_eq!(recipe_panel_height(2), panel_height(RECIPE_PANEL_ROWS + 2));
    assert_eq!(recipe_panel_height(2), 13.0 * ROW_HEIGHT + 12.0 * ROW_GAP);
    assert_eq!(recipe_panel_height(2), 512.0);
    assert!(
        recipe_panel_height(2) < 644.0,
        "含自定义配方行的面板仍应能放进最小窗口"
    );
}
