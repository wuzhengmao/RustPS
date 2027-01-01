//! 类别面板配方页签：5 个全宽配方按钮 + 「重置人像」按钮，一键套用五项人像参数。

use gpui::prelude::*;
use gpui::{Context, IntoElement, div, px};

use crate::app::App;
use crate::engine::RecipeId;
use crate::ui::control_row::{
    PANEL_INNER_WIDTH, ROW_GAP, button_row, panel_button, panel_button_selectable, panel_height,
};
use crate::ui::theme::Theme;

/// 配方按钮元素 id：`recipe-{id}`。
pub fn recipe_button_id(recipe: RecipeId) -> String {
    format!("recipe-{}", recipe.id())
}

/// 「重置人像」按钮的元素 id。
pub const RECIPE_RESET_ID: &str = "recipe-reset";
/// 配方按钮宽度（px）：铺满面板内容行。
pub const RECIPE_BUTTON_WIDTH: f32 = PANEL_INNER_WIDTH;
/// 配方面板总行数：5 个配方按钮 + 1 个重置按钮。
pub const RECIPE_PANEL_ROWS: usize = RecipeId::ALL.len() + 1;

/// 配方面板内容总高度（px）。
pub fn recipe_panel_height() -> f32 {
    panel_height(RECIPE_PANEL_ROWS)
}

/// 渲染配方页签：5 个配方按钮 + 「重置人像」。
pub fn render(palette: &'static Theme, cx: &mut Context<App>) -> impl IntoElement + use<> {
    let mut column = div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .w_full()
        .gap(px(ROW_GAP));
    for &id in RecipeId::ALL {
        column = column.child(button_row().child(panel_button_selectable(
            recipe_button_id(id),
            id.label(),
            false,
            Some(RECIPE_BUTTON_WIDTH),
            palette,
            cx,
            move |this, cx| this.apply_recipe(id, cx),
        )));
    }
    column.child(button_row().child(panel_button(
        RECIPE_RESET_ID,
        "重置人像",
        palette,
        cx,
        App::reset_portrait,
    )))
}
