use std::{collections::VecDeque, time::Duration};

use bevy::{app::OnAppExitSystems, prelude::*};
use web_time::{Instant, SystemTime, UNIX_EPOCH};

use super::ActiveGame;
use crate::{
    plugins::screens::ScreenState,
    puzzles::{
        classic::grid::{NUM_COLS, NUM_ROWS},
        GameSession, Grid,
    },
};

#[cfg(target_family = "wasm")]
mod browser;
#[cfg(not(target_family = "wasm"))]
mod native;

#[cfg(target_family = "wasm")]
use browser::SaveStorage;
#[cfg(not(target_family = "wasm"))]
use native::SaveStorage;

pub fn persistence_plugin(app: &mut App) {
    let Some(storage) = SaveStorage::new() else {
        return;
    };
    install_storage(app, storage);
}

fn install_storage(app: &mut App, storage: SaveStorage) {
    // Home's initial OnEnter runs before PreStartup and reads ActiveGame.
    if let Some(json) = storage.load() {
        restore_save(app.world_mut(), &json);
    }
    app.insert_resource(storage)
        .init_resource::<PendingArchives>()
        .add_systems(Last, save_active_game.in_set(OnAppExitSystems));
}

pub(in crate::plugins) fn replace_active_game(world: &mut World, session: GameSession) {
    if let Some(outgoing) = world.remove_resource::<ActiveGame>() {
        if let Some(mut archives) = world.get_resource_mut::<PendingArchives>() {
            archives.push(&outgoing);
        }
    }
    world.insert_resource(ActiveGame(session));
}

#[derive(Default, Resource)]
struct PendingArchives {
    records: VecDeque<PendingArchive>,
    retry_at: Option<Instant>,
}

struct PendingArchive {
    key: String,
    json: String,
}

impl PendingArchives {
    fn push(&mut self, session: &GameSession) {
        let archived_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        if let Ok(json) = session.to_archive_json(archived_at_ms) {
            let id = u128::from_be_bytes(session.playthrough_id());
            self.records.push_back(PendingArchive {
                key: format!("{id:032x}"),
                json,
            });
        }
    }

    fn save(&mut self, storage: &SaveStorage, exiting: bool) -> bool {
        if self.records.is_empty() {
            return true;
        }
        let now = Instant::now();
        if !exiting && self.retry_at.is_some_and(|retry_at| now < retry_at) {
            return false;
        }
        while let Some(archive) = self.records.front() {
            if !storage.save_archive(&archive.key, &archive.json) {
                self.retry_at = Some(now + Duration::from_secs(1));
                return false;
            }
            self.records.pop_front();
        }
        self.retry_at = None;
        true
    }
}

#[derive(Resource)]
struct SaveCheckpoint {
    playthrough_id: [u8; 16],
    seed: String,
    givens: Grid<NUM_COLS, NUM_ROWS>,
    entries: Grid<NUM_COLS, NUM_ROWS>,
    elapsed: Duration,
}

impl SaveCheckpoint {
    fn new(session: &GameSession, givens: &Grid<NUM_COLS, NUM_ROWS>) -> Self {
        Self {
            playthrough_id: session.playthrough_id(),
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
        // duration when paused, on exit, or when a replacement resets the timer.
        let same_time = self.elapsed == elapsed
            || (playing && self.elapsed < elapsed && self.elapsed.as_secs() == elapsed.as_secs());
        same_time
            && self.playthrough_id == session.playthrough_id()
            && self.seed == session.seed()
            && self.givens == *givens
            && self.entries == *session.entries()
    }
}

fn restore_save(world: &mut World, json: &str) {
    let Ok(session) = GameSession::from_save_json(json) else {
        return;
    };
    if let Some(puzzle) = session.definition() {
        world.insert_resource(SaveCheckpoint::new(&session, puzzle.givens()));
    }
    world.insert_resource(ActiveGame(session));
}

fn save_active_game(
    mut commands: Commands,
    storage: Res<SaveStorage>,
    mut archives: ResMut<PendingArchives>,
    active_game: Option<Res<ActiveGame>>,
    screen: Res<State<ScreenState>>,
    checkpoint: Option<Res<SaveCheckpoint>>,
    mut exits: MessageReader<AppExit>,
) {
    let exiting = exits.read().next().is_some();
    // Keep the previous Continue save until the outgoing playthrough is archived.
    if !archives.save(&storage, exiting) {
        return;
    }
    let Some(session) = active_game.as_deref() else {
        return;
    };
    let Some(puzzle) = session.definition() else {
        return;
    };
    let givens = puzzle.givens();
    let playing = *screen.get() == ScreenState::Game && !exiting;
    if checkpoint.is_some_and(|saved| saved.matches(session, givens, playing)) {
        return;
    }
    if let Ok(json) = session.to_save_json() {
        storage.save(&json);
    }
    // Remember the attempt even when storage is unavailable. Retry on the next
    // change instead of trying to write every frame.
    commands.insert_resource(SaveCheckpoint::new(session, givens));
}
