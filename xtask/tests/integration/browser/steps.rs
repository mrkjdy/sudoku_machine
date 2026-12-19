use cucumber::{given, then, when};
use serde_json::json;
use thirtyfour::prelude::Key;
use xtask::Result;

use crate::{
    game_ui::{Game, CONTROL},
    steps::GameWorld,
};

#[given(expr = "the game is opened on a phone viewport of {int} by {int}")]
async fn open_on_phone(world: &mut GameWorld, width: u32, height: u32) -> Result<()> {
    let browser = world.game().browser()?;
    browser.emulate_phone(width, height).await?;
    browser.open().await?;
    browser.wait_for_screen("Home").await
}

#[then(expr = "the page uses the phone viewport of {int} by {int}")]
async fn see_phone_viewport(world: &mut GameWorld, width: u32, height: u32) -> Result<()> {
    let browser = world.game().browser()?;
    browser.wait_for_viewport_size(width, height).await?;
    browser.wait_for_portrait_canvas().await
}

#[then("the Home controls fit on screen")]
async fn see_home_controls_fit(world: &mut GameWorld) -> Result<()> {
    world
        .game()
        .browser()?
        .wait_for_controls_in_canvas(&["Continue", "NewPuzzle", "History"])
        .await
}

#[then("the New Puzzle controls fit on screen")]
async fn see_new_puzzle_controls_fit(world: &mut GameWorld) -> Result<()> {
    world
        .game()
        .browser()?
        .wait_for_controls_in_canvas(&["Back", "PuzzleType", "SeedInput", "Start"])
        .await
}

#[when(expr = "I resize the browser viewport to {int} by {int}")]
async fn resize_viewport(world: &mut GameWorld, width: u32, height: u32) -> Result<()> {
    world.game().browser()?.resize_viewport(width, height).await
}

#[when("I swipe up in the New Puzzle form")]
async fn scroll_new_puzzle_form(world: &mut GameWorld) -> Result<()> {
    world.game().browser()?.scroll_new_puzzle_form().await
}

#[when(regex = r"^I (tap|drag from) (Start|Seed) in New Puzzle$")]
async fn touch_new_puzzle_control(
    world: &mut GameWorld,
    gesture: String,
    label: String,
) -> Result<()> {
    let control = if label == "Seed" {
        "SeedInput"
    } else {
        "Start"
    };
    world
        .game()
        .browser()?
        .touch_new_puzzle_control(control, gesture == "drag from")
        .await
}

#[when(regex = r"^I (tap at|drag away from and back to|hold at) the start of the Seed text$")]
async fn touch_seed_text(world: &mut GameWorld, gesture: String) -> Result<()> {
    world.game().browser()?.touch_seed_text(&gesture).await
}

#[then(
    regex = r"^the Seed touch (places the caret and prevents the browser default|leaves caret placement to the browser)$"
)]
async fn see_seed_touch_result(world: &mut GameWorld, outcome: String) -> Result<()> {
    world
        .game()
        .browser()?
        .wait_for_seed_touch_result(outcome == "places the caret and prevents the browser default")
        .await
}

#[then(regex = r"^(Back|Start|Seed) is (fully visible|clipped) in the New Puzzle form$")]
async fn see_new_puzzle_control_fit(
    world: &mut GameWorld,
    label: String,
    fit: String,
) -> Result<()> {
    let control = if label == "Seed" { "SeedInput" } else { &label };
    world
        .game()
        .browser()?
        .wait_for_new_puzzle_control_fit(control, fit == "fully visible")
        .await
}

#[then("Start reaches the top of the New Puzzle form")]
async fn see_start_at_form_top(world: &mut GameWorld) -> Result<()> {
    world.game().browser()?.wait_for_start_at_form_top().await
}

#[when("I enable browser touch emulation")]
async fn emulate_touch_input(world: &mut GameWorld) -> Result<()> {
    world.game().browser()?.emulate_touch_input().await
}

#[when(expr = "I simulate a {int}-pixel large viewport behind the browser toolbar")]
async fn simulate_large_viewport(world: &mut GameWorld, height: u32) -> Result<()> {
    world
        .game()
        .browser()?
        .simulate_large_viewport(height)
        .await
}

#[then("the game canvas is centered between the page gutters")]
async fn see_centered_canvas(world: &mut GameWorld) -> Result<()> {
    world.game().browser()?.wait_for_centered_canvas().await
}

#[then("the game canvas fills the visible portrait viewport")]
async fn see_portrait_canvas(world: &mut GameWorld) -> Result<()> {
    world.game().browser()?.wait_for_portrait_canvas().await
}

#[when(regex = r"^I swipe (up|down) in the (left|right) page gutter$")]
async fn scroll_browser_page(world: &mut GameWorld, direction: String, side: String) -> Result<()> {
    world
        .game()
        .browser()?
        .scroll_browser_page(direction == "up", side == "left")
        .await
}

#[then(regex = r"^the browser scrolls to the (top|bottom) of the game canvas$")]
async fn see_browser_page_edge(world: &mut GameWorld, edge: String) -> Result<()> {
    world
        .game()
        .browser()?
        .wait_for_canvas_edge(edge == "bottom")
        .await
}

#[when(
    expr = "the simulated software keyboard leaves {int} vertical pixels visible at offset {int}"
)]
async fn simulate_keyboard_viewport(world: &mut GameWorld, height: u32, top: u32) -> Result<()> {
    world
        .game()
        .browser()?
        .simulate_keyboard_viewport(height, top)
        .await
}

#[when("the simulated software keyboard closes")]
async fn restore_visual_viewport(world: &mut GameWorld) -> Result<()> {
    world.game().browser()?.restore_visual_viewport().await
}

#[when(expr = "the simulated safe area has a {int}-pixel top inset and a {int}-pixel bottom inset")]
async fn simulate_safe_area(world: &mut GameWorld, top: u32, bottom: u32) -> Result<()> {
    world
        .game()
        .browser()?
        .simulate_safe_area(top, bottom)
        .await
}

#[then(regex = r"^the browser (Seed|History Search) field remains focused above the keyboard$")]
async fn see_visible_browser_input(world: &mut GameWorld, label: String) -> Result<()> {
    let (id, _) = browser_text_field(&label);
    world
        .game()
        .browser()?
        .wait_for_visible_browser_input(id)
        .await
}

fn browser_text_field(label: &str) -> (&'static str, &'static str) {
    if label == "Seed" {
        ("new-puzzle-seed", "SeedInput")
    } else {
        ("history-search", "HistorySearch")
    }
}

#[when(regex = r"^I tap beside (Seed|History Search)$")]
async fn tap_beside_browser_text_field(world: &mut GameWorld, label: String) -> Result<()> {
    let (id, _) = browser_text_field(&label);
    world.game().browser()?.tap_beside_text_field(id).await
}

#[then(regex = r"^the browser and game (keep|lose) focus on (Seed|History Search)$")]
async fn see_browser_text_focus(
    world: &mut GameWorld,
    action: String,
    label: String,
) -> Result<()> {
    let (id, control) = browser_text_field(&label);
    world
        .game()
        .browser()?
        .wait_for_text_focus(id, control, action == "keep")
        .await
}

#[then(expr = "the game canvas is {int} pixels tall at offset {int}")]
async fn see_canvas_bounds(world: &mut GameWorld, height: u32, top: u32) -> Result<()> {
    world
        .game()
        .browser()?
        .wait_for_canvas_viewport(Some(height), top)
        .await
}

#[then("the canvas fills the normal viewport")]
async fn see_normal_canvas_viewport(world: &mut GameWorld) -> Result<()> {
    world
        .game()
        .browser()?
        .wait_for_canvas_viewport(None, 0)
        .await
}

#[then(
    regex = r"^the square board fits below the (wrapped|single-row) header with the number pad (beside|below) it$"
)]
async fn see_board_fit(world: &mut GameWorld, header: String, position: String) -> Result<()> {
    world
        .game()
        .browser()?
        .wait_for_board_fit(header == "wrapped", position == "beside")
        .await
}

#[then(expr = "the {int}-pixel square board fits beside the Game controls")]
async fn see_landscape_board_fit(world: &mut GameWorld, side: u32) -> Result<()> {
    world.game().browser()?.wait_for_landscape_board(side).await
}

#[then("the number pad keys are the size of board cells")]
async fn see_number_pad_scale(world: &mut GameWorld) -> Result<()> {
    world.game().browser()?.wait_for_pad_to_match_cells().await
}

#[when(expr = "I tap row {int}, column {int}")]
async fn touch_cell(world: &mut GameWorld, row: usize, column: usize) -> Result<()> {
    world.game().browser()?.touch_cell(row, column).await
}

#[when(regex = r"^I tap (\d|backspace) on the number pad$")]
async fn touch_pad_key(world: &mut GameWorld, label: String) -> Result<()> {
    world.game().browser()?.touch_pad_key(&label).await
}

#[when("I tap the number pad mode toggle")]
async fn touch_pad_mode(world: &mut GameWorld) -> Result<()> {
    world.game().browser()?.touch_pad_mode().await
}

#[then(regex = r"^the browser exposes the Mark candidates toggle as (pressed|released)$")]
async fn see_pad_mode(world: &mut GameWorld, state: String) -> Result<()> {
    world
        .game()
        .browser()?
        .wait_for_pad_mode(state == "pressed")
        .await
}

#[when(regex = r"^I activate (\d|Erase cell|Mark candidates) from the accessible number pad$")]
async fn activate_accessible_pad_key(world: &mut GameWorld, label: String) -> Result<()> {
    world
        .game()
        .browser()?
        .activate_accessible_pad_key(&label)
        .await
}

#[then(regex = r"^the browser exposes all number pad buttons as (enabled|disabled)$")]
async fn see_accessible_pad(world: &mut GameWorld, state: String) -> Result<()> {
    world
        .game()
        .browser()?
        .wait_for_accessible_pad(state == "enabled")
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

#[when(
    regex = r"^the browser (requires a trusted release for|requires a trusted click for|requires a trusted key press for|rejects) clipboard writes$"
)]
async fn set_clipboard_writes(world: &mut GameWorld, behavior: String) -> Result<()> {
    let trusted_event = match behavior.as_str() {
        "requires a trusted release for" => Some("pointerup"),
        "requires a trusted click for" => Some("click"),
        "requires a trusted key press for" => Some("keydown"),
        _ => None,
    };
    world
        .game()
        .browser()?
        .mock_clipboard_writes(trusted_event)
        .await
}

#[when("the clipboard write completes")]
async fn finish_clipboard_write(world: &mut GameWorld) -> Result<()> {
    world.game().browser()?.finish_clipboard_write().await
}

#[then(regex = r"^the browser has received (\d+) clipboard writes?$")]
async fn see_clipboard_write_count(world: &mut GameWorld, count: usize) -> Result<()> {
    world
        .game()
        .browser()?
        .wait_for_clipboard_writes(count)
        .await
}

#[when(regex = r"^I (tap|drag from) the Copy Seed button for History attempt (\d+)$")]
async fn touch_history_seed(world: &mut GameWorld, gesture: String, number: usize) -> Result<()> {
    let index = number
        .checked_sub(1)
        .ok_or("History attempt numbers start at 1")?;
    world
        .game()
        .browser()?
        .touch_history_copy(index, gesture == "drag from")
        .await
}

#[when(regex = r"^I tap (Puzzle info|Copy seed in Puzzle info|Close Puzzle info)$")]
async fn tap_puzzle_info_button(world: &mut GameWorld, button: String) -> Result<()> {
    let control = match button.as_str() {
        "Puzzle info" => "PuzzleInfo",
        "Copy seed in Puzzle info" => "CopySeed",
        _ => "ClosePuzzleInfo",
    };
    world
        .game()
        .browser()?
        .touch_puzzle_info_button(control, false)
        .await
}

#[when("I drag from Copy seed in Puzzle info")]
async fn drag_from_puzzle_info_copy(world: &mut GameWorld) -> Result<()> {
    world
        .game()
        .browser()?
        .touch_puzzle_info_button("CopySeed", true)
        .await
}

#[then(expr = "Puzzle info exposes the rules, metadata, and seed {string}")]
async fn see_puzzle_info(world: &mut GameWorld, seed: String) -> Result<()> {
    world.game().browser()?.wait_for_puzzle_info(&seed).await
}

#[when("I tap the History search field")]
async fn tap_history_search(world: &mut GameWorld) -> Result<()> {
    world.game().browser()?.tap_history_search().await
}

#[when("I tap the History clear button")]
async fn tap_history_clear_search(world: &mut GameWorld) -> Result<()> {
    world.game().browser()?.tap_history_clear_search().await
}

#[when(expr = "I copy the seed from History attempt {int}")]
async fn copy_history_seed(world: &mut GameWorld, number: usize) -> Result<()> {
    let index = number
        .checked_sub(1)
        .ok_or("History attempt numbers start at 1")?;
    world
        .game()
        .click_target(
            &format!("Copy seed for History attempt {number}"),
            CONTROL,
            json!({"HistoryCopySeed": index}),
        )
        .await
}

#[then(expr = "the browser receives the seed {string} and announces {string}")]
async fn see_copied_history_seed(
    world: &mut GameWorld,
    seed: String,
    announcement: String,
) -> Result<()> {
    world
        .game()
        .browser()?
        .wait_for_clipboard_write(&seed, &announcement)
        .await
}

#[then("I take a screenshot")]
async fn checkpoint(world: &mut GameWorld) -> Result<()> {
    world.game().browser()?.capture_checkpoint().await
}

#[when(regex = r"^I press (Arrow Down|Arrow Up|Arrow Right|Backspace|Delete|Enter|Space|Tab)$")]
async fn press_game_key(world: &mut GameWorld, key: String) -> Result<()> {
    world.game().browser()?.send_keys(game_key(&key)?).await
}

#[when("I press Shift+Tab")]
async fn press_shift_tab(world: &mut GameWorld) -> Result<()> {
    world.game().browser()?.press_shift_tab().await
}

#[then(expr = "browser focus stays in Puzzle info on {string}")]
async fn see_puzzle_info_focus(world: &mut GameWorld, label: String) -> Result<()> {
    world
        .game()
        .browser()?
        .wait_for_puzzle_info_focus(&label)
        .await
}

#[when(expr = "I focus the browser dialog button {string}")]
async fn focus_browser_dialog_button(world: &mut GameWorld, label: String) -> Result<()> {
    world
        .game()
        .browser()?
        .focus_puzzle_info_dom_button(&label)
        .await
}

#[then(expr = "browser and game focus agree on the dialog button {string}")]
async fn see_puzzle_info_dom_focus(world: &mut GameWorld, label: String) -> Result<()> {
    world
        .game()
        .browser()?
        .wait_for_puzzle_info_dom_focus(&label)
        .await
}

#[when(expr = "I press the key sequence {string}")]
async fn press_game_keys(world: &mut GameWorld, keys: String) -> Result<()> {
    let sequence = keys
        .split(", ")
        .map(|key| game_key(key).map(char::from))
        .collect::<Result<String>>()?;
    world.game().browser()?.send_keys(sequence).await
}

fn game_key(key: &str) -> Result<Key> {
    match key {
        "Arrow Down" => Ok(Key::Down),
        "Arrow Up" => Ok(Key::Up),
        "Arrow Right" => Ok(Key::Right),
        "Backspace" => Ok(Key::Backspace),
        "Delete" => Ok(Key::Delete),
        "Enter" => Ok(Key::Enter),
        "Space" => Ok(Key::Space),
        "Tab" => Ok(Key::Tab),
        _ => Err(format!("Unexpected game key {key:?}").into()),
    }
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

#[then("the browser exposes the focused Puzzle info button")]
async fn see_accessible_puzzle_info_opener(world: &mut GameWorld) -> Result<()> {
    world
        .game()
        .browser()?
        .wait_for_accessible_puzzle_info_opener()
        .await
}

#[then("the browser no longer exposes the Sudoku grid")]
async fn see_accessible_grid_close(world: &mut GameWorld) -> Result<()> {
    world
        .game()
        .browser()?
        .wait_for_accessible_grid_to_close()
        .await
}
