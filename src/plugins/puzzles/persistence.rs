use std::{cmp::Reverse, time::Duration};

use bevy::{app::OnAppExitSystems, ecs::system::SystemParam, prelude::*};
use web_time::{Instant, SystemTime, UNIX_EPOCH};

use super::ActiveGame;
use crate::{
    plugins::screens::ScreenState,
    puzzles::{
        classic::grid::{NUM_COLS, NUM_ROWS},
        GameSession, Grid, SavedPlaythrough,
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

#[derive(SystemParam)]
pub(in crate::plugins) struct ContinueAvailability<'w> {
    active_game: Option<Res<'w, ActiveGame>>,
    storage: Option<Res<'w, SaveStorage>>,
}

impl ContinueAvailability<'_> {
    pub(in crate::plugins) fn is_available(&self) -> bool {
        self.active_game
            .as_ref()
            .is_some_and(|game| game.definition().is_some())
            || self
                .storage
                .as_deref()
                .and_then(latest_saved_playthrough)
                .is_some()
    }
}

pub fn persistence_plugin(app: &mut App) {
    if let Some(storage) = SaveStorage::new() {
        install_storage(app, storage);
    }
}

fn install_storage(app: &mut App, storage: SaveStorage) {
    // Home's initial OnEnter runs before PreStartup and reads ActiveGame.
    let mut state = SaveState::default();
    if let Some((updated_at_ms, session)) = latest_saved_playthrough(&storage) {
        state.latest_updated_at_ms = updated_at_ms;
        state.checkpoint = SaveCheckpoint::new(&session, updated_at_ms);
        app.insert_resource(ActiveGame(session));
    }
    app.insert_resource(storage)
        .insert_resource(state)
        .add_systems(Last, save_active_game.in_set(OnAppExitSystems));
}

fn latest_saved_playthrough(storage: &SaveStorage) -> Option<(u64, GameSession)> {
    saved_in_play_order(storage)
        .into_iter()
        .find_map(|record| Some((record.updated_at_ms(), record.restore().ok()?)))
}

fn saved_in_play_order(storage: &SaveStorage) -> Vec<SavedPlaythrough> {
    let mut records = storage.load_playthroughs();
    records
        .sort_unstable_by_key(|record| Reverse((record.updated_at_ms(), record.playthrough_id())));
    records
}

pub(in crate::plugins) fn replace_active_game(world: &mut World, mut session: GameSession) {
    let outgoing = world.remove_resource::<ActiveGame>();
    if let Some(mut state) = world.get_resource_mut::<SaveState>() {
        let checkpoint = state.checkpoint.take();
        if let Some(outgoing) = outgoing {
            if outgoing.playthrough_id() != session.playthrough_id()
                && outgoing.definition().is_some()
                && !checkpoint
                    .as_ref()
                    .is_some_and(|saved| saved.matches(&outgoing, false))
            {
                state.unsaved_playthroughs.retain(|pending| {
                    pending.session.playthrough_id() != outgoing.playthrough_id()
                });
                state.unsaved_playthroughs.push(UnsavedPlaythrough {
                    session: outgoing.0,
                    checkpoint,
                });
                state.outgoing_retry_at = None;
            }
        }
        if let Some(index) = state
            .unsaved_playthroughs
            .iter()
            .position(|pending| pending.session.playthrough_id() == session.playthrough_id())
        {
            let pending = state.unsaved_playthroughs.remove(index);
            session = pending.session;
            state.checkpoint = pending.checkpoint;
        }
        state.request_active_save();
    }
    world.insert_resource(ActiveGame(session));
}

pub(in crate::plugins) fn continue_latest_game(world: &mut World) {
    let latest = world
        .get_resource::<SaveStorage>()
        .and_then(latest_saved_playthrough);
    let Some(mut state) = world.get_resource_mut::<SaveState>() else {
        return;
    };
    state.request_active_save();
    let Some((updated_at_ms, session)) = latest else {
        return;
    };
    let id = session.playthrough_id();
    if state
        .checkpoint
        .as_ref()
        .is_some_and(|saved| saved.playthrough_id == id && saved.updated_at_ms >= updated_at_ms)
    {
        return;
    }

    // Another instance may have saved while this one was on Home.
    state.latest_updated_at_ms = state.latest_updated_at_ms.max(updated_at_ms);
    state.unsaved_playthroughs.retain(|pending| {
        pending.session.playthrough_id() != id || !pending.is_superseded_by(updated_at_ms)
    });
    let checkpoint = SaveCheckpoint::new(&session, updated_at_ms);
    replace_active_game(world, session);
    let mut state = world.resource_mut::<SaveState>();
    if state.checkpoint.is_none() {
        state.checkpoint = checkpoint;
    }
}

#[derive(Default, Resource)]
struct SaveState {
    checkpoint: Option<SaveCheckpoint>,
    latest_updated_at_ms: u64,
    active_save_requested: bool,
    active_retry_at: Option<Instant>,
    unsaved_playthroughs: Vec<UnsavedPlaythrough>,
    outgoing_retry_at: Option<Instant>,
}

impl SaveState {
    fn request_active_save(&mut self) {
        self.active_save_requested = true;
        self.active_retry_at = None;
    }

    fn save(&mut self, storage: &SaveStorage, session: &GameSession) -> bool {
        let wall_time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let updated_at_ms = wall_time.max(self.latest_updated_at_ms.saturating_add(1));
        let written = SavedPlaythrough::new(session, updated_at_ms)
            .is_ok_and(|record| write_playthrough(storage, &record));
        if written {
            self.latest_updated_at_ms = updated_at_ms;
        }
        written
    }

    fn retry_outgoing(&mut self, storage: &SaveStorage, saved: &[SavedPlaythrough]) {
        let mut unsaved = std::mem::take(&mut self.unsaved_playthroughs);
        unsaved.retain(|pending| {
            let superseded = saved.iter().any(|record| {
                record.playthrough_id() == pending.session.playthrough_id()
                    && pending.is_superseded_by(record.updated_at_ms())
                    && record.restore().is_ok()
            });
            !superseded && !self.save(storage, &pending.session)
        });
        self.unsaved_playthroughs = unsaved;
    }
}

struct UnsavedPlaythrough {
    session: GameSession,
    checkpoint: Option<SaveCheckpoint>,
}

impl UnsavedPlaythrough {
    fn is_superseded_by(&self, updated_at_ms: u64) -> bool {
        // The checkpoint identifies the saved snapshot the pending edits build on.
        self.checkpoint
            .as_ref()
            .is_none_or(|saved| updated_at_ms > saved.updated_at_ms)
    }
}

fn write_playthrough(storage: &SaveStorage, record: &SavedPlaythrough) -> bool {
    let key = format!("{:032x}", u128::from_be_bytes(record.playthrough_id()));
    serde_json::to_string(record).is_ok_and(|json| storage.save_playthrough(&key, &json))
}

struct SaveCheckpoint {
    playthrough_id: [u8; 16],
    updated_at_ms: u64,
    seed: String,
    givens: Grid<NUM_COLS, NUM_ROWS>,
    entries: Grid<NUM_COLS, NUM_ROWS>,
    elapsed: Duration,
}

impl SaveCheckpoint {
    fn new(session: &GameSession, updated_at_ms: u64) -> Option<Self> {
        Some(Self {
            playthrough_id: session.playthrough_id(),
            updated_at_ms,
            seed: session.seed().to_owned(),
            givens: *session.definition()?.givens(),
            entries: *session.entries(),
            elapsed: session.elapsed(),
        })
    }

    fn matches(&self, session: &GameSession, playing: bool) -> bool {
        let elapsed = session.elapsed();
        // Save when the displayed second advances during play and save the
        // exact duration on pause, exit, or replacement.
        let same_time = self.elapsed == elapsed
            || (playing && self.elapsed < elapsed && self.elapsed.as_secs() == elapsed.as_secs());
        same_time
            && self.playthrough_id == session.playthrough_id()
            && self.seed == session.seed()
            && session
                .definition()
                .is_some_and(|puzzle| self.givens == *puzzle.givens())
            && self.entries == *session.entries()
    }
}

fn save_active_game(
    storage: Res<SaveStorage>,
    mut state: ResMut<SaveState>,
    active_game: Option<Res<ActiveGame>>,
    screen: Res<State<ScreenState>>,
    mut exits: MessageReader<AppExit>,
) {
    let exiting = exits.read().next().is_some();
    let now = Instant::now();
    let playing = *screen.get() == ScreenState::Game && !exiting;
    let active_save = active_game.filter(|session| {
        session.definition().is_some()
            && (exiting || state.active_retry_at.is_none_or(|retry_at| now >= retry_at))
            && (state.active_save_requested
                || !state
                    .checkpoint
                    .as_ref()
                    .is_some_and(|saved| saved.matches(session, playing)))
    });
    let outgoing_due = !state.unsaved_playthroughs.is_empty()
        && (exiting
            || state
                .outgoing_retry_at
                .is_none_or(|retry_at| now >= retry_at));
    if active_save.is_none() && !outgoing_due {
        return;
    }

    let _lock = match storage.try_write_lock(exiting) {
        Ok(Some(lock)) => lock,
        Ok(None) => return,
        Err(error) => {
            debug!("Could not lock save storage: {error}");
            if outgoing_due {
                state.outgoing_retry_at = Some(now + SAVE_RETRY_DELAY);
            }
            if active_save.is_some() {
                state.active_retry_at = Some(now + SAVE_RETRY_DELAY);
            }
            return;
        }
    };
    // Allocate the next timestamp and commit the save under the same lock.
    let saved = saved_in_play_order(&storage);
    let latest_external = saved
        .iter()
        .take_while(|record| record.updated_at_ms() > state.latest_updated_at_ms)
        .find(|record| record.restore().is_ok());
    if let Some(record) = latest_external {
        state.latest_updated_at_ms = record.updated_at_ms();
    }
    if outgoing_due {
        state.retry_outgoing(&storage, &saved);
        state.outgoing_retry_at = Some(now + SAVE_RETRY_DELAY);
    }
    if let Some(session) = active_save {
        if state.save(&storage, &session) {
            state.checkpoint = SaveCheckpoint::new(&session, state.latest_updated_at_ms);
            state.active_save_requested = false;
            state.active_retry_at = None;
        } else {
            state.active_retry_at = Some(now + SAVE_RETRY_DELAY);
        }
    }
}
