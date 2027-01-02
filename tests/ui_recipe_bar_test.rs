use rustps::engine::RecipeId;
use rustps::ui::control_row::{
    PANEL_INNER_WIDTH, ROW_GAP, ROW_HEIGHT, panel_height, row_total_width,
};
use rustps::ui::recipe_bar::{
    RECIPE_BUTTON_WIDTH, RECIPE_PANEL_ROWS, RECIPE_RESET_ID, recipe_button_id,
    recipe_panel_height,
};

#[test]
fn recipe_button_ids_follow_recipe_ids() {
    let ids: Vec<String> = RecipeId::ALL
        .iter()
        .map(|recipe| recipe_button_id(*recipe))
        .collect();
    assert_eq!(
        ids,
        vec![
            "recipe-natural",
            "recipe-refined",
            "recipe-sweet",
            "recipe-contour",
            "recipe-studio",
            "recipe-fresh",
            "recipe-retro",
            "recipe-cool",
        ]
    );
}

#[test]
fn recipe_reset_button_id_matches_design() {
    assert_eq!(RECIPE_RESET_ID, "recipe-reset");
}

#[test]
fn recipe_panel_height_matches_rows() {
    assert_eq!(RECIPE_PANEL_ROWS, RecipeId::ALL.len() + 3);
    assert_eq!(RECIPE_PANEL_ROWS, 11);
    assert_eq!(recipe_panel_height(0), panel_height(RECIPE_PANEL_ROWS));
    assert_eq!(
        recipe_panel_height(0),
        11.0 * ROW_HEIGHT + 10.0 * ROW_GAP
    );
    assert_eq!(recipe_panel_height(0), 432.0);
    assert_eq!(recipe_panel_height(2), panel_height(RECIPE_PANEL_ROWS + 2));
    assert_eq!(recipe_panel_height(2), 512.0);
    assert!(
        recipe_panel_height(0) < 644.0,
        "配方面板高度应能放进最小窗口"
    );
}

#[test]
fn recipe_button_width_fills_panel_row() {
    assert_eq!(RECIPE_BUTTON_WIDTH, PANEL_INNER_WIDTH);
    assert_eq!(RECIPE_BUTTON_WIDTH, 316.0);
    assert_eq!(row_total_width(), PANEL_INNER_WIDTH);
    assert!(ROW_HEIGHT > 0.0);
}
