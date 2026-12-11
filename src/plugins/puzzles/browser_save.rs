use std::time::Duration;

use bevy::prelude::*;
use web_sys::Storage;

use super::ActiveGame;
use crate::{
    plugins::screens::ScreenState,
    puzzles::{
        classic::grid::{NUM_COLS, NUM_ROWS},
        GameSession, Grid,
    },
};

const SAVE_KEY: &str = "sudoku-machine.active-game";

pub fn browser_save_plugin(app: &mut App) {
    // Home's initial OnEnter runs before PreStartup and reads ActiveGame.
    restore_save(app.world_mut());
    app.add_systems(Last, save_active_game);
}

#[derive(Resource)]
struct SaveCheckpoint {
    seed: String,
    givens: Grid<NUM_COLS, NUM_ROWS>,
    entries: Grid<NUM_COLS, NUM_ROWS>,
    elapsed: Duration,
}

impl SaveCheckpoint {
    fn new(session: &GameSession, givens: &Grid<NUM_COLS, NUM_ROWS>) -> Self {
        Self {
            seed: session.seed().to_owned(),
            givens: *givens,
            entries: *session.entries(),
            elapsed: session.elapsed(),
        }
    }

    fn matches(
        &self,
        session: &GameSession,
        givens: &Grid<NUM_COLS, NUM_ROWS>,
        playing: bool,
    ) -> bool {
        let elapsed = session.elapsed();
        // While playing, save when the displayed second advances. Save the exact
        // duration when paused or when a replacement resets the timer.
        let same_time = self.elapsed == elapsed
            || (playing && self.elapsed < elapsed && self.elapsed.as_secs() == elapsed.as_secs());
        same_time
            && self.seed == session.seed()
            && self.givens == *givens
            && self.entries == *session.entries()
    }
}

fn storage() -> Option<Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

fn restore_save(world: &mut World) {
    let Some(json) = storage().and_then(|storage| storage.get_item(SAVE_KEY).ok().flatten()) else {
        return;
    };
    let Ok(session) = GameSession::from_save_json(&json) else {
        return;
    };
    if let Some(puzzle) = session.definition() {
        world.insert_resource(SaveCheckpoint::new(&session, puzzle.givens()));
    }
    world.insert_resource(ActiveGame(session));
}

fn save_active_game(
    mut commands: Commands,
    active_game: Option<Res<ActiveGame>>,
    screen: Res<State<ScreenState>>,
    checkpoint: Option<Res<SaveCheckpoint>>,
) {
    let Some(session) = active_game.as_deref() else {
        return;
    };
    let Some(puzzle) = session.definition() else {
        return;
    };
    let givens = puzzle.givens();
    let playing = *screen.get() == ScreenState::Game;
    if checkpoint.is_some_and(|saved| saved.matches(session, givens, playing)) {
        return;
    }
    if let Some(storage) = storage() {
        if let Ok(json) = session.to_save_json() {
            let _ = storage.set_item(SAVE_KEY, &json);
        }
    }
    // Remember the attempt even when storage is unavailable. Retry on the next
    // change instead of calling into browser storage every frame.
    commands.insert_resource(SaveCheckpoint::new(session, givens));
}
