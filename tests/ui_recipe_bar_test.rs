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
        ]
    );
}

#[test]
fn recipe_reset_button_id_matches_design() {
    assert_eq!(RECIPE_RESET_ID, "recipe-reset");
}

#[test]
fn recipe_panel_height_matches_rows() {
    assert_eq!(RECIPE_PANEL_ROWS, RecipeId::ALL.len() + 1);
    assert_eq!(RECIPE_PANEL_ROWS, 6);
    assert_eq!(recipe_panel_height(), panel_height(RECIPE_PANEL_ROWS));
    assert_eq!(
        recipe_panel_height(),
        6.0 * ROW_HEIGHT + 5.0 * ROW_GAP
    );
    assert_eq!(recipe_panel_height(), 232.0);
    assert!(
        recipe_panel_height() < 644.0,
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
