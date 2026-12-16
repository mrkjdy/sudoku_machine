use std::time::Duration;

use cucumber::{given, then, when, World};
use serde_json::{json, Value};
use xtask::Result;

use crate::{
    game_ui::{wait_for_ui, Game, SavedBoard, CONTROL},
    session::GameSession,
};

#[derive(Debug, Default, World)]
pub(crate) struct GameWorld {
    pub(crate) game: Option<GameSession>,
    history_attempts: Vec<Value>,
}

impl GameWorld {
    pub(crate) fn game(&self) -> &GameSession {
        self.game.as_ref().expect("the scenario has a game session")
    }
}

#[given("the game is open on Home")]
async fn open_home(world: &mut GameWorld) -> Result<()> {
    let game = world.game();
    game.open().await?;
    game.wait_for_screen("Home").await
}

#[when("I close and reopen the game")]
async fn reopen_game(world: &mut GameWorld) -> Result<()> {
    world
        .game
        .as_mut()
        .expect("the scenario has a game session")
        .reopen_game()
        .await
}

#[when("the save is corrupted")]
async fn corrupt_save(world: &mut GameWorld) -> Result<()> {
    world.game().corrupt_save().await
}

#[then(
    expr = "the playthrough is saved with {string} in row 1, column 2 and at least {int} seconds"
)]
async fn wait_for_save(world: &mut GameWorld, entry: String, elapsed: u64) -> Result<()> {
    let entry = entry
        .parse::<u8>()
        .ok()
        .map_or(Value::Null, |digit| json!(digit));
    wait_for_ui("committed playthrough", json!(true), async || {
        let records = world.game().saved_playthroughs().await?;
        Ok(json!(records.iter().any(|record| {
            record["puzzle"]["entries"][0][1] == entry
                && record["elapsed"]["secs"]
                    .as_u64()
                    .is_some_and(|secs| secs >= elapsed)
        })))
    })
    .await
}

#[then("storage has two independent playthroughs with the same seed")]
async fn see_saved_playthroughs(world: &mut GameWorld) -> Result<()> {
    let records = world.game().saved_playthroughs().await?;
    if let [first, second] = records.as_slice() {
        let same_puzzle = [first, second].into_iter().all(|record| {
            record["seed"] == "test"
                && record["puzzle"]["givens"][0][0] == 5
                && record["puzzle"]["givens"][0][1].is_null()
        });
        let entries = [first, second].map(|record| record["puzzle"]["entries"][0][1].clone());
        if same_puzzle
            && first["playthrough_id"] != second["playthrough_id"]
            && entries.contains(&json!(6))
            && entries.contains(&Value::Null)
        {
            return Ok(());
        }
    }
    Err(format!(
        "Expected two separate attempts for seed 'test' with their progress, got {records:?}"
    )
    .into())
}

#[then(expr = "the two saved attempts for seed {string} have distinct entries and timers")]
async fn remember_history_attempts(world: &mut GameWorld, seed: String) -> Result<()> {
    let attempts = world.game().saved_playthroughs().await?;
    if let [first, second] = attempts.as_slice() {
        if first["seed"] == seed
            && second["seed"] == seed
            && first["playthrough_id"] != second["playthrough_id"]
            && first["puzzle"]["givens"] == second["puzzle"]["givens"]
            && first["puzzle"]["entries"][0][1] != second["puzzle"]["entries"][0][1]
            && first["elapsed"] != second["elapsed"]
        {
            world.history_attempts = attempts;
            return Ok(());
        }
    }
    Err(format!(
        "Expected two separate saves for {seed:?} with the same clues and distinct progress, got {attempts:?}"
    )
    .into())
}

#[when("I choose History")]
async fn choose_history(world: &mut GameWorld) -> Result<()> {
    world.game().click_control("History").await
}

#[when("I click the History search field")]
async fn click_history_search(world: &mut GameWorld) -> Result<()> {
    world.game().click_control("HistorySearch").await
}

#[when("I click the History clear button")]
async fn click_history_clear_search(world: &mut GameWorld) -> Result<()> {
    world.game().click_control("HistoryClearSearch").await
}

#[when(regex = r"^I (choose|retry) History attempt (\d+)$")]
async fn choose_history_attempt(
    world: &mut GameWorld,
    action: String,
    number: usize,
) -> Result<()> {
    let index = number
        .checked_sub(1)
        .ok_or("History attempt numbers start at 1")?;
    let target = if action == "retry" {
        json!({ "HistoryRetry": index })
    } else {
        json!({ "HistoryAction": index })
    };
    world
        .game()
        .click_target(&format!("History attempt {number}"), CONTROL, target)
        .await
}

#[then("the game timer starts at zero")]
async fn see_reset_game_timer(world: &mut GameWorld) -> Result<()> {
    world.game().wait_for_timer_start(Duration::ZERO).await
}

#[then(expr = "the attempt with {int} in row 1, column 2 is restored")]
async fn see_restored_history_attempt(world: &mut GameWorld, digit: u8) -> Result<()> {
    let attempt = world
        .history_attempts
        .iter()
        .find(|attempt| attempt["puzzle"]["entries"][0][1] == digit)
        .ok_or_else(|| format!("No saved History attempt has {digit} in row 1, column 2"))?;
    let seed = attempt["seed"].as_str().ok_or("Missing saved seed")?;
    let puzzle = &attempt["puzzle"];
    let board = SavedBoard {
        givens: serde_json::from_value(puzzle["givens"].clone())?,
        entries: serde_json::from_value(puzzle["entries"].clone())?,
    };
    let elapsed = serde_json::from_value(attempt["elapsed"].clone())?;
    let game = world.game();
    game.wait_for_screen("Game").await?;
    game.wait_for_game_seed(seed).await?;
    game.check_saved_board(&board).await?;
    game.wait_for_timer_start(elapsed).await
}

#[then("Continue is disabled")]
async fn see_disabled_continue(world: &mut GameWorld) -> Result<()> {
    world.game().wait_for_continue_disabled(true).await
}

#[when(expr = "the game timer reaches {int} seconds")]
async fn wait_for_timer(world: &mut GameWorld, expected: u64) -> Result<()> {
    wait_for_ui("game timer", json!(true), async || {
        see_restored_timer(world, expected).await?;
        Ok(json!(true))
    })
    .await
}

#[then(expr = "the game timer already shows at least {int} seconds")]
async fn see_restored_timer(world: &mut GameWorld, expected: u64) -> Result<()> {
    let seconds = world.game().game_time().await?;
    if seconds < expected {
        return Err(
            format!("Expected the timer to show at least {expected}s, got {seconds}s").into(),
        );
    }
    Ok(())
}

#[when("I choose New Puzzle")]
async fn choose_new_puzzle(world: &mut GameWorld) -> Result<()> {
    world.game().click_control("NewPuzzle").await
}

#[then("the New Puzzle screen is shown")]
async fn see_new_puzzle(world: &mut GameWorld) -> Result<()> {
    world.game().wait_for_screen("NewPuzzle").await
}

#[given("the New Puzzle screen is open")]
async fn open_new_puzzle(world: &mut GameWorld) -> Result<()> {
    open_home(world).await?;
    choose_new_puzzle(world).await?;
    see_new_puzzle(world).await
}

#[when(expr = "I enter the seed {string}")]
async fn enter_seed(world: &mut GameWorld, seed: String) -> Result<()> {
    world.game().enter_seed(&seed).await
}

#[given(expr = "I have entered the seed {string}")]
async fn setup_seed(world: &mut GameWorld, seed: String) -> Result<()> {
    let game = world.game();
    game.enter_seed(&seed).await?;
    game.wait_for_seed_input(&seed).await
}

#[then(expr = "the seed field displays {string}")]
async fn see_seed_field(world: &mut GameWorld, seed: String) -> Result<()> {
    world.game().wait_for_seed_input(&seed).await
}

#[when("I choose Start")]
async fn choose_start(world: &mut GameWorld) -> Result<()> {
    world.game().click_control("Start").await
}

#[when("I choose Continue")]
async fn choose_continue(world: &mut GameWorld) -> Result<()> {
    let game = world.game();
    game.wait_for_continue_disabled(false).await?;
    game.click_control("Continue").await
}

#[when("I click the disabled Continue button")]
async fn click_disabled_continue(world: &mut GameWorld) -> Result<()> {
    let game = world.game();
    game.wait_for_continue_disabled(true).await?;
    game.click_control("Continue").await
}

#[when("I choose Pause")]
async fn choose_pause(world: &mut GameWorld) -> Result<()> {
    world.game().click_control("Pause").await
}

#[then(regex = r"^the (Game|History|Home) screen is shown$")]
async fn see_screen(world: &mut GameWorld, screen: String) -> Result<()> {
    world.game().wait_for_screen(&screen).await
}

#[then(expr = "the seed {string} is displayed")]
async fn see_seed(world: &mut GameWorld, seed: String) -> Result<()> {
    world.game().wait_for_game_seed(&seed).await
}

#[then(expr = "row {int}, column {int} is empty")]
async fn see_empty_cell(world: &mut GameWorld, row: usize, column: usize) -> Result<()> {
    world.game().wait_for_cell_text(row, column, "").await
}

#[when(expr = "I click row {int}, column {int}")]
async fn click_cell(world: &mut GameWorld, row: usize, column: usize) -> Result<()> {
    world.game().click_cell(row, column).await
}

#[when(expr = "I type {string}")]
async fn type_text(world: &mut GameWorld, text: String) -> Result<()> {
    world.game().type_text(&text).await
}

#[given(expr = "the clipboard contains {string}")]
async fn set_clipboard_text(world: &mut GameWorld, text: String) -> Result<()> {
    world.game().set_clipboard_text(&text).await
}

#[when("I press Paste")]
async fn press_paste(world: &mut GameWorld) -> Result<()> {
    world.game().press_paste().await
}

#[then(expr = "row {int}, column {int} displays {string}")]
async fn see_cell_text(
    world: &mut GameWorld,
    row: usize,
    column: usize,
    text: String,
) -> Result<()> {
    world.game().wait_for_cell_text(row, column, &text).await
}

#[when("I press Escape")]
async fn press_escape(world: &mut GameWorld) -> Result<()> {
    world.game().press_escape().await
}

#[then("no cell has focus")]
async fn see_no_cell_focus(world: &mut GameWorld) -> Result<()> {
    world.game().wait_for_focus_clear().await
}

#[then("I capture a checkpoint")]
async fn capture_checkpoint(world: &mut GameWorld) -> Result<()> {
    world.game().capture_checkpoint().await
}
