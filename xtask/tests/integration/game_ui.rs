use std::time::Duration;

use serde_json::{json, Value};
use tokio::time::{sleep, Instant};
use xtask::Result;

pub(crate) const SCREEN: &str =
    "bevy_state::state::resources::State<sudoku_machine::plugins::screens::ScreenState>";
pub(crate) const FOCUS: &str = "bevy_input_focus::InputFocus";
pub(crate) const CONTROL: &str = "sudoku_machine::plugins::test_ui::UiControl";
const CONTINUE_REFRESHED: &str = "sudoku_machine::plugins::test_ui::ContinueRefreshed";
const INTERACTION_DISABLED: &str = "bevy_ui::interaction_states::InteractionDisabled";
const BOUNDS: &str = "sudoku_machine::plugins::test_ui::UiBounds";
pub(crate) const SEED_INPUT_VALUE: &str = "sudoku_machine::plugins::test_ui::SeedInputValue";
pub(crate) const GAME_SEED_LABEL: &str = "sudoku_machine::plugins::test_ui::GameSeedLabel";
const GAME_TIMER_START: &str = "sudoku_machine::plugins::test_ui::GameTimerStart";
const CELL_KIND: &str = "sudoku_machine::plugins::common::bundles::puzzle_cell::PuzzleCellKind";
pub(crate) const CELL_POSITION: &str =
    "sudoku_machine::plugins::common::bundles::puzzle_cell::PuzzleCellPosition";
pub(crate) const CELL_VALUE: &str =
    "sudoku_machine::plugins::common::bundles::puzzle_cell::PuzzleCellValue";
pub(crate) const CHILD_OF: &str = "bevy_ecs::hierarchy::ChildOf";
pub(crate) const TEXT: &str = "bevy_ui::widget::text::Text";
pub(crate) const UI_TIMEOUT: Duration = Duration::from_secs(10);
pub(crate) const POLL_INTERVAL: Duration = Duration::from_millis(100);

#[derive(PartialEq)]
pub(crate) struct TargetBounds {
    pub(crate) entity: u64,
    pub(crate) bounds: Value,
}

pub(crate) struct SavedBoard {
    pub(crate) givens: [[Option<u8>; 9]; 9],
    pub(crate) entries: [[Option<u8>; 9]; 9],
}

pub(crate) trait Game {
    async fn open(&self) -> Result<()>;
    async fn type_text(&self, text: &str) -> Result<()>;
    async fn set_clipboard_text(&self, text: &str) -> Result<()>;
    async fn press_paste(&self) -> Result<()>;
    async fn press_escape(&self) -> Result<()>;
    async fn capture_checkpoint(&self) -> Result<()>;
    async fn click_target(&self, label: &str, component: &str, value: Value) -> Result<()>;
    async fn brp_request(&self, method: &str, params: Value) -> Result<Value>;

    async fn wait_for_screen(&self, expected: &str) -> Result<()> {
        wait_for_ui("screen", json!(expected), async || {
            let result = self
                .brp_request("world.get_resources", json!({ "resource": SCREEN }))
                .await?;
            Ok(result["value"].clone())
        })
        .await
    }

    async fn wait_for_game_seed(&self, expected: &str) -> Result<()> {
        self.click_control("PuzzleInfo").await?;
        wait_for_ui("game seed", json!(expected), async || {
            let rows = self.query(&[TEXT], &[GAME_SEED_LABEL]).await?;
            let [label] = rows.as_slice() else {
                return Err(format!("Expected one game seed label, found {}", rows.len()).into());
            };
            Ok(label["components"][TEXT].clone())
        })
        .await?;
        self.click_control("ClosePuzzleInfo").await
    }

    async fn wait_for_continue_disabled(&self, disabled: bool) -> Result<()> {
        wait_for_ui(
            "whether Continue is disabled",
            json!(disabled),
            async || {
                let rows = self
                    .brp_request(
                        "world.query",
                        json!({
                            "data": { "components": [CONTROL], "has": [INTERACTION_DISABLED] },
                            "filter": { "with": [CONTINUE_REFRESHED] },
                            "strict": true,
                        }),
                    )
                    .await?;
                let rows: Vec<Value> = serde_json::from_value(rows)?;
                let button = matching_row(
                    &rows,
                    CONTROL,
                    &json!("Continue"),
                    "Continue button after storage refresh",
                )?;
                Ok(button["has"][INTERACTION_DISABLED].clone())
            },
        )
        .await
    }

    async fn game_time(&self) -> Result<u64> {
        let rows = self.query(&[CONTROL, TEXT], &[]).await?;
        let label = matching_row(&rows, CONTROL, &json!("GameTimer"), "game timer")?;
        let text = label["components"][TEXT]
            .as_str()
            .ok_or("The game timer has no text")?;
        let (minutes, seconds) = text.split_once(':').ok_or("Expected minutes and seconds")?;
        Ok(minutes.parse::<u64>()? * 60 + seconds.parse::<u64>()?)
    }

    async fn wait_for_timer_start(&self, expected: Duration) -> Result<()> {
        wait_for_ui("timer at game start", json!(expected), async || {
            let rows = self.query(&[CONTROL, GAME_TIMER_START], &[]).await?;
            let timer = matching_row(&rows, CONTROL, &json!("GameTimer"), "game timer")?;
            Ok(timer["components"][GAME_TIMER_START].clone())
        })
        .await
    }

    async fn check_saved_board(&self, board: &SavedBoard) -> Result<()> {
        let cells = self.query(&[CELL_POSITION, CELL_KIND], &[]).await?;
        let values = self.query(&[CHILD_OF, TEXT], &[CELL_VALUE]).await?;
        for (row, (givens, entries)) in board.givens.iter().zip(&board.entries).enumerate() {
            for (col, (&given, &entry)) in givens.iter().zip(entries).enumerate() {
                let label = format!("row {}, column {}", row + 1, col + 1);
                let position = cell_position(row + 1, col + 1)?;
                let cell = matching_row(&cells, CELL_POSITION, &position, &label)?;
                let value = matching_row(&values, CHILD_OF, &cell["entity"], &label)?;
                let kind = if given.is_some() { "Given" } else { "Editable" };
                let text = given
                    .or(entry)
                    .map_or_else(String::new, |digit| digit.to_string());
                let observed_kind = &cell["components"][CELL_KIND];
                let observed_text = &value["components"][TEXT];
                if observed_kind != kind || observed_text.as_str() != Some(&text) {
                    return Err(format!(
                        "Expected {label} to be {kind} with text {text:?}, got {observed_kind} with text {observed_text}"
                    )
                    .into());
                }
            }
        }
        Ok(())
    }

    async fn wait_for_seed_input(&self, expected: &str) -> Result<()> {
        wait_for_ui("seed field", json!(expected), async || {
            let rows = self.query(&[CONTROL, SEED_INPUT_VALUE], &[]).await?;
            let input = matching_row(&rows, CONTROL, &json!("SeedInput"), "seed field")?;
            Ok(input["components"][SEED_INPUT_VALUE].clone())
        })
        .await
    }

    async fn wait_for_cell_text(&self, row: usize, column: usize, expected: &str) -> Result<()> {
        let position = cell_position(row, column)?;
        let cell = format!("row {row}, column {column}");
        wait_for_ui(&format!("text at {cell}"), json!(expected), async || {
            let cells = self.query(&[CELL_POSITION], &[]).await?;
            let target = matching_row(&cells, CELL_POSITION, &position, &cell)?;
            let values = self.query(&[CHILD_OF, TEXT], &[CELL_VALUE]).await?;
            let value = matching_row(&values, CHILD_OF, &target["entity"], "cell text")?;
            Ok(value["components"][TEXT].clone())
        })
        .await
    }

    async fn wait_for_focus_clear(&self) -> Result<()> {
        wait_for_ui("focused entity", Value::Null, async || {
            let result = self
                .brp_request("world.get_resources", json!({ "resource": FOCUS }))
                .await?;
            result
                .pointer("/value/current_focus")
                .cloned()
                .ok_or_else(|| format!("Missing current focus in {result}").into())
        })
        .await
    }

    async fn enter_seed(&self, seed: &str) -> Result<()> {
        self.click_control("SeedInput").await?;
        self.type_text(seed).await
    }

    async fn click_control(&self, control: &str) -> Result<()> {
        self.click_target(control, CONTROL, json!(control)).await
    }

    async fn click_cell(&self, row: usize, column: usize) -> Result<()> {
        self.click_target(
            &format!("row {row}, column {column}"),
            CELL_POSITION,
            cell_position(row, column)?,
        )
        .await
    }

    async fn query(&self, components: &[&str], with: &[&str]) -> Result<Vec<Value>> {
        let rows = self
            .brp_request(
                "world.query",
                json!({
                    "data": { "components": components },
                    "filter": { "with": with },
                    "strict": true,
                }),
            )
            .await?;
        Ok(serde_json::from_value(rows)?)
    }

    async fn target_bounds(
        &self,
        label: &str,
        component: &str,
        value: &Value,
    ) -> Result<TargetBounds> {
        let rows = self.query(&[component, BOUNDS], &[]).await?;
        let target = matching_row(&rows, component, value, label)?;
        Ok(TargetBounds {
            entity: target["entity"].as_u64().ok_or("Missing entity ID")?,
            bounds: target["components"][BOUNDS].clone(),
        })
    }
}

pub(crate) fn cell_position(row: usize, column: usize) -> Result<Value> {
    let row = row.checked_sub(1).ok_or("Row numbers start at 1")?;
    let col = column.checked_sub(1).ok_or("Column numbers start at 1")?;
    Ok(json!({ "row": row, "col": col }))
}

fn matching_row<'a>(
    rows: &'a [Value],
    component: &str,
    expected: &Value,
    label: &str,
) -> Result<&'a Value> {
    let mut matches = rows
        .iter()
        .filter(|row| &row["components"][component] == expected);
    matches
        .next()
        .filter(|_| matches.next().is_none())
        .ok_or_else(|| format!("Expected exactly one match for {label:?} with {expected}").into())
}

pub(crate) async fn wait_for_ui(
    label: &str,
    expected: Value,
    mut read: impl AsyncFnMut() -> Result<Value>,
) -> Result<()> {
    let deadline = Instant::now() + UI_TIMEOUT;
    loop {
        let observed = match read().await {
            Ok(value) if value == expected => return Ok(()),
            Ok(value) => value.to_string(),
            Err(error) => error.to_string(),
        };
        if Instant::now() >= deadline {
            return Err(format!("Expected {label} to be {expected}, observed {observed}").into());
        }
        sleep(POLL_INTERVAL).await;
    }
}
