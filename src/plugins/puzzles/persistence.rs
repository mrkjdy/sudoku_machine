use std::{
    cmp::Reverse,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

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
        state.checkpoint = SaveCheckpoint::new(&session, updated_at_ms);
        app.insert_resource(ActiveGame(session));
    }
    let persistence = Persistence(Arc::new(Mutex::new(state)));
    #[cfg(target_family = "wasm")]
    storage.install_flush_handler(app, &persistence);
    app.insert_resource(storage)
        .insert_resource(persistence)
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
    if let Some(persistence) = world.get_resource::<Persistence>() {
        let mut state = persistence.lock();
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
        state.active = session.definition().is_some().then(|| session.clone());
    }
    world.insert_resource(ActiveGame(session));
}

pub(in crate::plugins) fn continue_latest_game(world: &mut World) {
    let latest = world
        .get_resource::<SaveStorage>()
        .and_then(latest_saved_playthrough);
    let Some(persistence) = world.get_resource::<Persistence>().cloned() else {
        return;
    };
    let mut state = persistence.lock();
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
    state.unsaved_playthroughs.retain(|pending| {
        pending.session.playthrough_id() != id || !pending.is_superseded_by(updated_at_ms)
    });
    let checkpoint = SaveCheckpoint::new(&session, updated_at_ms);
    drop(state);
    replace_active_game(world, session);
    let mut state = persistence.lock();
    if state.checkpoint.is_none() {
        state.checkpoint = checkpoint;
    }
}

#[derive(Clone, Resource)]
struct Persistence(Arc<Mutex<SaveState>>);

impl Persistence {
    fn lock(&self) -> MutexGuard<'_, SaveState> {
        self.0.lock().expect("save state should be available")
    }

    fn save_when_ready(&self, storage: &SaveStorage, flush: bool) {
        let mut state = self.lock();
        state.flush_requested |= flush;
        let now = Instant::now();
        if state.write_pending {
            return;
        }
        if !state.active_due(now) && !state.outgoing_due(now) {
            state.flush_requested = false;
            return;
        }
        state.write_pending = true;
        drop(state);

        let persistence = self.clone();
        storage.with_write_lock(flush, move |storage, locked| {
            let mut state = persistence.lock();
            let now = Instant::now();
            state.write_pending = false;
            match locked {
                Ok(true) => state.write_pending_saves(storage, now),
                Ok(false) => return,
                Err(error) => {
                    debug!("Could not lock save storage: {error}");
                    if state.outgoing_due(now) {
                        state.outgoing_retry_at = Some(now + SAVE_RETRY_DELAY);
                    }
                    if state.active_due(now) {
                        state.active_retry_at = Some(now + SAVE_RETRY_DELAY);
                    }
                }
            }
            state.flush_requested = false;
        });
    }
}

#[derive(Default)]
struct SaveState {
    active: Option<GameSession>,
    playing: bool,
    write_pending: bool,
    flush_requested: bool,
    checkpoint: Option<SaveCheckpoint>,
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

    fn active_due(&self, now: Instant) -> bool {
        self.active.as_ref().is_some_and(|session| {
            (self.flush_requested || self.active_retry_at.is_none_or(|retry_at| now >= retry_at))
                && (self.active_save_requested
                    || !self.checkpoint.as_ref().is_some_and(|saved| {
                        saved.matches(session, self.playing && !self.flush_requested)
                    }))
        })
    }

    fn outgoing_due(&self, now: Instant) -> bool {
        !self.unsaved_playthroughs.is_empty()
            && (self.flush_requested
                || self
                    .outgoing_retry_at
                    .is_none_or(|retry_at| now >= retry_at))
    }

    fn write_pending_saves(&mut self, storage: &SaveStorage, now: Instant) {
        let outgoing_due = self.outgoing_due(now);
        let active_due = self.active_due(now);
        if !outgoing_due && !active_due {
            return;
        }
        // Re-read the shared clock under the write lock. Scan history only to rebuild it.
        let mut latest = storage.read_clock().unwrap_or_else(|| {
            latest_saved_playthrough(storage).map_or(0, |(timestamp, _)| timestamp)
        });
        if outgoing_due {
            self.retry_outgoing(storage, &mut latest);
            self.outgoing_retry_at = Some(now + SAVE_RETRY_DELAY);
        }
        if let Some(session) = self.active.as_ref().filter(|_| active_due) {
            if let Some(updated_at_ms) = save(storage, session, &mut latest) {
                self.checkpoint = SaveCheckpoint::new(session, updated_at_ms);
                self.active_save_requested = false;
                self.active_retry_at = None;
            } else {
                self.active_retry_at = Some(now + SAVE_RETRY_DELAY);
            }
        }
    }

    fn retry_outgoing(&mut self, storage: &SaveStorage, latest: &mut u64) {
        self.unsaved_playthroughs.retain(|pending| {
            let id = pending.session.playthrough_id();
            let superseded = storage
                .load_playthrough(&playthrough_key(id))
                .is_some_and(|record| {
                    record.playthrough_id() == id
                        && pending.is_superseded_by(record.updated_at_ms())
                        && record.restore().is_ok()
                });
            !superseded && save(storage, &pending.session, latest).is_none()
        });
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

fn playthrough_key(id: [u8; 16]) -> String {
    format!("{:032x}", u128::from_be_bytes(id))
}

fn save(storage: &SaveStorage, session: &GameSession, latest: &mut u64) -> Option<u64> {
    let wall_time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let updated_at_ms = wall_time.max(latest.saturating_add(1));
    let record = SavedPlaythrough::new(session, updated_at_ms).ok()?;
    // Reserve before publishing the record so interruption can leave a gap but cannot
    // leave a published timestamp ahead of the shared clock.
    if !storage.reserve_timestamp(updated_at_ms) {
        return None;
    }
    *latest = updated_at_ms;
    write_playthrough(storage, &record).then_some(updated_at_ms)
}

fn write_playthrough(storage: &SaveStorage, record: &SavedPlaythrough) -> bool {
    let key = playthrough_key(record.playthrough_id());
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
    persistence: Res<Persistence>,
    active_game: Option<Res<ActiveGame>>,
    screen: Res<State<ScreenState>>,
    mut exits: MessageReader<AppExit>,
) {
    let exiting = exits.read().next().is_some();
    {
        let mut state = persistence.lock();
        state.playing = *screen.get() == ScreenState::Game;
        if state.active.is_none() || active_game.as_ref().is_none_or(|game| game.is_changed()) {
            state.active = active_game
                .filter(|game| game.definition().is_some())
                .map(|game| game.0.clone());
        }
    }
    persistence.save_when_ready(&storage, exiting);
}
