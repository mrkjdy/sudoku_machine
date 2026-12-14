use std::{cmp::Reverse, time::Duration};

use bevy::{app::OnAppExitSystems, prelude::*};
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
    let mut records = storage.load_playthroughs();
    records
        .sort_unstable_by_key(|record| Reverse((record.updated_at_ms(), record.playthrough_id())));
    records
        .into_iter()
        .find_map(|record| Some((record.updated_at_ms(), record.restore().ok()?)))
}

pub(in crate::plugins) fn replace_active_game(world: &mut World, mut session: GameSession) {
    let outgoing = world.remove_resource::<ActiveGame>();
    if let Some(mut state) = world.get_resource_mut::<SaveState>() {
        if let Some(outgoing) = outgoing {
            if outgoing.playthrough_id() != session.playthrough_id()
                && outgoing.definition().is_some()
                && !state
                    .checkpoint
                    .as_ref()
                    .is_some_and(|saved| saved.matches(&outgoing, false))
            {
                state
                    .unsaved_playthroughs
                    .retain(|game| game.playthrough_id() != outgoing.playthrough_id());
                state.unsaved_playthroughs.push(outgoing.0);
                state.outgoing_retry_at = None;
            }
        }
        if let Some(index) = state
            .unsaved_playthroughs
            .iter()
            .position(|game| game.playthrough_id() == session.playthrough_id())
        {
            session = state.unsaved_playthroughs.remove(index);
        }
        state.checkpoint = None;
        state.active_retry_at = None;
    }
    world.insert_resource(ActiveGame(session));
}

pub(in crate::plugins) fn continue_latest_game(world: &mut World) {
    let Some((updated_at_ms, session)) = world
        .get_resource::<SaveStorage>()
        .and_then(latest_saved_playthrough)
    else {
        return;
    };
    let id = session.playthrough_id();
    let mut state = world.resource_mut::<SaveState>();
    if state
        .checkpoint
        .as_ref()
        .is_some_and(|saved| saved.playthrough_id == id && saved.updated_at_ms == updated_at_ms)
    {
        return;
    }

    // Another instance may have saved while this one was on Home.
    state.latest_updated_at_ms = state.latest_updated_at_ms.max(updated_at_ms);
    state
        .unsaved_playthroughs
        .retain(|game| game.playthrough_id() != id);
    replace_active_game(world, session);
}

#[derive(Default, Resource)]
struct SaveState {
    checkpoint: Option<SaveCheckpoint>,
    latest_updated_at_ms: u64,
    active_retry_at: Option<Instant>,
    unsaved_playthroughs: Vec<GameSession>,
    outgoing_retry_at: Option<Instant>,
}

impl SaveState {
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

    fn retry_outgoing(&mut self, storage: &SaveStorage, now: Instant, exiting: bool) {
        if self.unsaved_playthroughs.is_empty()
            || (!exiting
                && self
                    .outgoing_retry_at
                    .is_some_and(|retry_at| now < retry_at))
        {
            return;
        }
        let mut unsaved = std::mem::take(&mut self.unsaved_playthroughs);
        unsaved.retain(|session| !self.save(storage, session));
        self.unsaved_playthroughs = unsaved;
        self.outgoing_retry_at = Some(now + SAVE_RETRY_DELAY);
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
    state.retry_outgoing(&storage, now, exiting);

    let Some(session) = active_game.filter(|game| game.definition().is_some()) else {
        return;
    };
    let playing = *screen.get() == ScreenState::Game && !exiting;
    if state
        .checkpoint
        .as_ref()
        .is_some_and(|saved| saved.matches(&session, playing))
        || (!exiting && state.active_retry_at.is_some_and(|retry_at| now < retry_at))
    {
        return;
    }

    if state.save(&storage, &session) {
        state.checkpoint = SaveCheckpoint::new(&session, state.latest_updated_at_ms);
        state.active_retry_at = None;
    } else {
        state.active_retry_at = Some(now + SAVE_RETRY_DELAY);
    }
}
