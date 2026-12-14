use std::{collections::VecDeque, time::Duration};

use bevy::{app::OnAppExitSystems, prelude::*};
use web_time::{Instant, SystemTime, UNIX_EPOCH};

use super::ActiveGame;
use crate::{
    plugins::screens::ScreenState,
    puzzles::{
        classic::grid::{NUM_COLS, NUM_ROWS},
        ArchivedSession, GameSession, Grid,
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

const SAVE_RETRY_DELAY: Duration = Duration::from_secs(1);

pub fn persistence_plugin(app: &mut App) {
    let Some(storage) = SaveStorage::new() else {
        return;
    };
    install_storage(app, storage);
}

fn install_storage(app: &mut App, storage: SaveStorage) {
    // Home's initial OnEnter runs before PreStartup and reads ActiveGame.
    let save_state = storage
        .load()
        .map(|json| restore_save(app.world_mut(), &json))
        .unwrap_or_default();
    app.insert_resource(storage)
        .insert_resource(save_state)
        .add_systems(Last, save_active_game.in_set(OnAppExitSystems));
}

pub(in crate::plugins) fn replace_active_game(world: &mut World, session: GameSession) {
    let outgoing = world.remove_resource::<ActiveGame>();
    if let Some(mut save_state) = world.get_resource_mut::<SaveState>() {
        save_state.active_retry_at = None;
        if let Some(outgoing) = outgoing {
            save_state.queue_archive(&outgoing);
        }
    }
    world.insert_resource(ActiveGame(session));
}

#[derive(Default, Resource)]
struct SaveState {
    pending_archives: VecDeque<ArchivedSession>,
    // Only the prefix already written alongside Continue may be published to History.
    staged_archive_count: usize,
    archive_retry_at: Option<Instant>,
    active_retry_at: Option<Instant>,
    checkpoint: Option<SaveCheckpoint>,
}

impl SaveState {
    fn queue_archive(&mut self, session: &GameSession) {
        let archived_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        if let Ok(archive) = ArchivedSession::new(session, archived_at_ms) {
            self.pending_archives.push_back(archive);
        }
    }

    fn flush_archives(&mut self, storage: &SaveStorage, now: Instant, exiting: bool) {
        if !exiting && self.archive_retry_at.is_some_and(|retry_at| now < retry_at) {
            return;
        }
        for _ in 0..self.staged_archive_count {
            let archive = self
                .pending_archives
                .front()
                .expect("staged archives are in the pending queue");
            if let Some(id) = archive.playthrough_id() {
                let id = u128::from_be_bytes(id);
                let saved = serde_json::to_string(archive)
                    .is_ok_and(|json| storage.save_archive(&format!("{id:032x}"), &json));
                if !saved {
                    self.archive_retry_at = Some(now + SAVE_RETRY_DELAY);
                    return;
                }
            }
            self.pending_archives.pop_front();
            self.staged_archive_count -= 1;
        }
        self.archive_retry_at = None;
    }
}

struct SaveCheckpoint {
    playthrough_id: [u8; 16],
    seed: String,
    givens: Grid<NUM_COLS, NUM_ROWS>,
    entries: Grid<NUM_COLS, NUM_ROWS>,
    elapsed: Duration,
    pending_archive_count: usize,
}

impl SaveCheckpoint {
    fn new(
        session: &GameSession,
        givens: &Grid<NUM_COLS, NUM_ROWS>,
        pending_archive_count: usize,
    ) -> Self {
        Self {
            playthrough_id: session.playthrough_id(),
            seed: session.seed().to_owned(),
            givens: *givens,
            entries: *session.entries(),
            elapsed: session.elapsed(),
            pending_archive_count,
        }
    }

    fn matches(
        &self,
        session: &GameSession,
        givens: &Grid<NUM_COLS, NUM_ROWS>,
        playing: bool,
        pending_archive_count: usize,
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
            && self.pending_archive_count == pending_archive_count
    }
}

fn restore_save(world: &mut World, json: &str) -> SaveState {
    let pending_archives = ArchivedSession::pending_from_save_json(json);
    let mut save_state = SaveState {
        staged_archive_count: pending_archives.len(),
        pending_archives,
        ..default()
    };
    if let Ok(session) = GameSession::from_save_json(json) {
        save_state.checkpoint = session.definition().map(|puzzle| {
            SaveCheckpoint::new(&session, puzzle.givens(), save_state.pending_archives.len())
        });
        world.insert_resource(ActiveGame(session));
    }
    save_state
}

fn save_active_game(
    storage: Res<SaveStorage>,
    mut save_state: ResMut<SaveState>,
    active_game: Option<Res<ActiveGame>>,
    screen: Res<State<ScreenState>>,
    mut exits: MessageReader<AppExit>,
) {
    let exiting = exits.read().next().is_some();
    let now = Instant::now();
    save_state.flush_archives(&storage, now, exiting);

    let Some(session) = active_game.as_deref() else {
        return;
    };
    let Some(puzzle) = session.definition() else {
        return;
    };
    let givens = puzzle.givens();
    let playing = *screen.get() == ScreenState::Game && !exiting;
    let pending_archive_count = save_state.pending_archives.len();
    if save_state
        .checkpoint
        .as_ref()
        .is_some_and(|saved| saved.matches(session, givens, playing, pending_archive_count))
    {
        return;
    }
    if !exiting
        && save_state
            .active_retry_at
            .is_some_and(|retry_at| now < retry_at)
    {
        return;
    }

    // Pending archives travel with Continue until their individual writes succeed.
    let saved = session
        .to_save_json_with_pending_archives(&save_state.pending_archives)
        .is_ok_and(|json| storage.save(&json));
    if saved {
        save_state.checkpoint = Some(SaveCheckpoint::new(session, givens, pending_archive_count));
        save_state.staged_archive_count = pending_archive_count;
        save_state.active_retry_at = None;
    } else {
        save_state.active_retry_at = Some(now + SAVE_RETRY_DELAY);
    }
}
