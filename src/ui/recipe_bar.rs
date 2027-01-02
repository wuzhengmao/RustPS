//! 类别面板配方页签：8 个内置配方 + 自定义配方 + 名称输入 + 保存 + 重置。

use gpui::prelude::*;
use gpui::{Context, Entity, IntoElement, div, px};

use crate::app::App;
use crate::engine::RecipeId;
use crate::recipe_store::CustomRecipeStore;
use crate::ui::control_row::{
    PANEL_INNER_WIDTH, ROW_GAP, button_row, panel_button, panel_button_selectable, panel_height,
};
use crate::ui::text_input::TextInput;
use crate::ui::theme::Theme;

/// 配方按钮元素 id：`recipe-{id}`。
pub fn recipe_button_id(recipe: RecipeId) -> String {
    format!("recipe-{}", recipe.id())
}

/// 自定义配方套用按钮元素 id：`recipe-{id}`。
pub fn custom_recipe_button_id(id: &str) -> String {
    format!("recipe-{id}")
}

/// 自定义配方删除按钮元素 id：`recipe-delete-{id}`。
pub fn custom_recipe_delete_id(id: &str) -> String {
    format!("recipe-delete-{id}")
}

/// 「重置人像」按钮的元素 id。
pub const RECIPE_RESET_ID: &str = "recipe-reset";
/// 「保存当前配方」按钮的元素 id。
pub const RECIPE_SAVE_CUSTOM_ID: &str = "recipe-save-custom";
/// 配方名称输入框的元素 id。
pub const RECIPE_NAME_INPUT_ID: &str = "recipe-name-input";
/// 配方按钮宽度（px）：铺满面板内容行。
pub const RECIPE_BUTTON_WIDTH: f32 = PANEL_INNER_WIDTH;
/// 配方面板基础行数：8 个配方按钮 + 名称输入行 + 保存按钮行 + 重置按钮行。
pub const RECIPE_PANEL_ROWS: usize = RecipeId::ALL.len() + 3;
/// 自定义配方行「删除」按钮宽度（px）。
const CUSTOM_RECIPE_DELETE_WIDTH: f32 = 64.0;

/// 配方面板内容总高度（px）：基础行数加自定义配方条数。
pub fn recipe_panel_height(custom_count: usize) -> f32 {
    panel_height(RECIPE_PANEL_ROWS + custom_count)
}

/// 渲染配方页签：8 个内置配方、自定义配方行、名称输入、保存当前配方与重置人像。
pub fn render(
    custom: &CustomRecipeStore,
    name_input: &Entity<TextInput>,
    palette: &'static Theme,
    cx: &mut Context<App>,
) -> impl IntoElement + use<> {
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
    for entry in custom.sorted() {
        let apply_id = entry.id.clone();
        let delete_id = entry.id.clone();
        column = column.child(
            button_row()
                .child(panel_button_selectable(
                    custom_recipe_button_id(&entry.id),
                    entry.name.clone(),
                    false,
                    Some(RECIPE_BUTTON_WIDTH - CUSTOM_RECIPE_DELETE_WIDTH - ROW_GAP),
                    palette,
                    cx,
                    move |this, cx| this.apply_custom_recipe(apply_id.clone(), cx),
                ))
                .child(panel_button_selectable(
                    custom_recipe_delete_id(&entry.id),
                    "删除",
                    false,
                    Some(CUSTOM_RECIPE_DELETE_WIDTH),
                    palette,
                    cx,
                    move |this, cx| this.delete_custom_recipe(delete_id.clone(), cx),
                )),
        );
    }
    column = column.child(button_row().child(name_input.clone()));
    column
        .child(button_row().child(panel_button(
            RECIPE_SAVE_CUSTOM_ID,
            "保存当前配方",
            palette,
            cx,
            App::save_custom_recipe,
        )))
        .child(button_row().child(panel_button(
            RECIPE_RESET_ID,
            "重置人像",
            palette,
            cx,
            App::reset_portrait,
        )))
}
