use cucumber::{given, then, when};
use serde_json::json;
use thirtyfour::prelude::Key;
use xtask::Result;

use crate::{
    game_ui::{wait_for_ui, Game},
    steps::GameWorld,
};

#[when("I close and reopen the game")]
async fn reopen_game(world: &mut GameWorld) -> Result<()> {
    world.game().browser()?.reopen_game().await
}

#[when("the browser save is corrupted")]
async fn corrupt_save(world: &mut GameWorld) -> Result<()> {
    world.game().browser()?.corrupt_save().await
}

#[then("Continue is disabled")]
async fn see_disabled_continue(world: &mut GameWorld) -> Result<()> {
    world.game().browser()?.wait_for_continue_disabled().await
}

#[when(expr = "the game timer reaches {int} seconds")]
async fn wait_for_timer(world: &mut GameWorld, expected: u64) -> Result<()> {
    let browser = world.game().browser()?;
    wait_for_ui("game timer", json!(true), async || {
        let seconds = browser.game_time().await?;
        if seconds < expected {
            return Err(format!("Timer shows {seconds}s, waiting for {expected}s").into());
        }
        Ok(json!(true))
    })
    .await
}

#[then(expr = "the game timer already shows at least {int} seconds")]
async fn see_restored_timer(world: &mut GameWorld, expected: u64) -> Result<()> {
    let seconds = world.game().browser()?.game_time().await?;
    if seconds < expected {
        return Err(format!(
            "Expected the resumed timer to show at least {expected}s, got {seconds}s"
        )
        .into());
    }
    Ok(())
}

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

#[when(regex = r"^I press (Arrow Down|Arrow Right|Delete)$")]
async fn press_game_key(world: &mut GameWorld, key: String) -> Result<()> {
    let key = match key.as_str() {
        "Arrow Down" => Key::Down,
        "Arrow Right" => Key::Right,
        "Delete" => Key::Delete,
        _ => return Err(format!("Unexpected game key {key:?}").into()),
    };
    world.game().browser()?.send_keys(key).await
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
