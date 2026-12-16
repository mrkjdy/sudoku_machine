use cucumber::{given, then, when};
use thirtyfour::prelude::Key;
use xtask::Result;

use crate::{game_ui::Game, steps::GameWorld};

#[when(expr = "I resize the browser viewport to {int} by {int}")]
async fn resize_viewport(world: &mut GameWorld, width: u32, height: u32) -> Result<()> {
    world.game().browser()?.resize_viewport(width, height).await
}

#[then(
    regex = r"^the square board fills the available space below the (wrapped|single-row) header$"
)]
async fn see_board_fit(world: &mut GameWorld, header: String) -> Result<()> {
    world
        .game()
        .browser()?
        .wait_for_board_fit(header == "wrapped")
        .await
}

#[given("the browser rejects clipboard reads")]
async fn reject_clipboard_reads(world: &mut GameWorld) -> Result<()> {
    world.game().browser()?.reject_clipboard_reads().await
}

#[then("the browser attempted to read the clipboard once")]
async fn see_clipboard_read(world: &mut GameWorld) -> Result<()> {
    world.game().browser()?.wait_for_clipboard_read().await
}

#[then("I take a screenshot")]
async fn checkpoint(world: &mut GameWorld) -> Result<()> {
    world.game().browser()?.capture_checkpoint().await
}

#[when(regex = r"^I press (Arrow Down|Arrow Right|Delete|Enter)$")]
async fn press_game_key(world: &mut GameWorld, key: String) -> Result<()> {
    let key = match key.as_str() {
        "Arrow Down" => Key::Down,
        "Arrow Right" => Key::Right,
        "Delete" => Key::Delete,
        "Enter" => Key::Enter,
        _ => return Err(format!("Unexpected game key {key:?}").into()),
    };
    world.game().browser()?.send_keys(key).await
}

#[then(regex = r#"^the browser exposes the (visible|focused) History action as "([^"]+)"$"#)]
async fn see_accessible_history_action(
    world: &mut GameWorld,
    state: String,
    name: String,
) -> Result<()> {
    world
        .game()
        .browser()?
        .wait_for_accessible_history_action(&name, state == "focused")
        .await
}

#[then(expr = "the browser exposes a {int} by {int} Sudoku grid")]
async fn see_accessible_grid(world: &mut GameWorld, rows: usize, cols: usize) -> Result<()> {
    world
        .game()
        .browser()?
        .wait_for_accessible_grid(rows, cols)
        .await
}

#[then(regex = r#"^the browser exposes the focused (read-only|editable) cell as "([^"]+)"$"#)]
async fn see_accessible_active_cell(
    world: &mut GameWorld,
    kind: String,
    name: String,
) -> Result<()> {
    world
        .game()
        .browser()?
        .wait_for_accessible_cell(Some((&name, kind == "read-only")))
        .await
}

#[then("the browser exposes the Sudoku grid with no active cell")]
async fn see_accessible_grid_without_active_cell(world: &mut GameWorld) -> Result<()> {
    world.game().browser()?.wait_for_accessible_cell(None).await
}

#[then("the browser no longer exposes the Sudoku grid")]
async fn see_accessible_grid_close(world: &mut GameWorld) -> Result<()> {
    world
        .game()
        .browser()?
        .wait_for_accessible_grid_to_close()
        .await
}
