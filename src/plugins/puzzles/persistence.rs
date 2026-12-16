//! Coordinates local autosaves and navigation over the playthrough repository.
//!
//! Keep at most one storage operation in flight per instance. Coalesce edits
//! into the next snapshot, and advance the checkpoint only on successful saves.
//! Preserve dirty local progress when switching puzzles or refreshing Continue;
//! do not add a separate Continue pointer, archive queue, or history index.
//! Refresh saved records on demand rather than scanning history on every save.
//!
//! Save during play rather than depending on exit. Browser shutdown is best
//! effort: an outstanding asynchronous write may not complete during teardown.
//! See the repository trait for the intentionally limited cross-instance
//! consistency contract.

use std::{future::Future, time::Duration};

use bevy::{app::OnAppExitSystems, ecs::message::MessageCursor, prelude::*};
use web_time::Instant;

use super::ActiveGame;
use crate::{
    plugins::screens::ScreenState,
    puzzles::{
        timestamp_ms, GameSession, PlaythroughId, PlaythroughRecord, PuzzleType, SavedPlaythrough,
    },
};

mod repository;
use repository::{latest, save_order, PlaythroughRepository, Repository, RepositoryResult};

const SAVE_RETRY_DELAY: Duration = Duration::from_secs(1);

pub fn persistence_plugin(app: &mut App) {
    install_repository(app, Repository::new());
}

fn install_repository(app: &mut App, repository: Repository) {
    app.insert_resource(PlaythroughPersistence {
        repository,
        has_saved_game: false,
        switch_failed: false,
        refresh: true,
        history_saves: HistorySaves::Loading,
        history_open_failed: false,
        game_request: None,
        pending: None,
        checkpoint: None,
        retry_at: None,
    })
    .add_systems(OnEnter(ScreenState::Home), refresh_on_enter)
    .add_systems(OnEnter(ScreenState::History), refresh_history_on_enter)
    .add_systems(OnExit(ScreenState::Game), flush_on_pause)
    .add_systems(Last, update_persistence.in_set(OnAppExitSystems));
}

#[derive(Resource)]
pub(in crate::plugins) struct PlaythroughPersistence {
    repository: Repository,
    has_saved_game: bool,
    pub(in crate::plugins) switch_failed: bool,
    refresh: bool,
    pub(in crate::plugins) history_saves: HistorySaves,
    pub(in crate::plugins) history_open_failed: bool,
    game_request: Option<GameRequest>,
    pending: Option<async_channel::Receiver<Completion>>,
    checkpoint: Option<PlaythroughRecord>,
    retry_at: Option<Instant>,
}

pub(in crate::plugins) enum HistorySaves {
    Loading,
    Ready(Vec<HistoryEntry>),
    Unavailable,
}

#[derive(Clone, PartialEq, Eq)]
pub(in crate::plugins) struct HistoryEntry {
    pub id: PlaythroughId,
    pub puzzle_type: PuzzleType,
    pub seed: String,
    pub elapsed: Duration,
    pub created_at_ms: u64,
    pub last_played_at_ms: u64,
}

impl From<&GameSession> for HistoryEntry {
    fn from(session: &GameSession) -> Self {
        Self {
            id: session.playthrough_id(),
            puzzle_type: session.puzzle_type(),
            seed: session.seed().to_owned(),
            elapsed: session.elapsed(),
            created_at_ms: session.created_at_ms(),
            last_played_at_ms: session.last_played_at_ms(),
        }
    }
}

enum GameRequest {
    Continue,
    History(HistoryRequest),
    Switch {
        source: ScreenState,
        session: Box<GameSession>,
    },
}

impl GameRequest {
    fn source(&self) -> ScreenState {
        match self {
            Self::Continue => ScreenState::Home,
            Self::History(_) => ScreenState::History,
            Self::Switch { source, .. } => source.clone(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HistoryRequest {
    Resume(PlaythroughId),
    Retry(PlaythroughId),
}

impl HistoryRequest {
    fn id(self) -> PlaythroughId {
        match self {
            Self::Resume(id) | Self::Retry(id) => id,
        }
    }
}

enum Completion {
    Save(RepositoryResult<PlaythroughRecord>),
    Read {
        resume: bool,
        result: RepositoryResult<Option<SavedPlaythrough>>,
    },
    History(RepositoryResult<Vec<HistoryEntry>>),
    HistoryPlaythrough {
        request: HistoryRequest,
        result: RepositoryResult<Option<SavedPlaythrough>>,
    },
}

pub(in crate::plugins) fn request_start(world: &mut World, session: GameSession) {
    let next = world.resource::<NextState<ScreenState>>();
    if !matches!(next, NextState::Unchanged) {
        return;
    }
    if let Some(mut persistence) = world.get_resource_mut::<PlaythroughPersistence>() {
        persistence.request_switch(ScreenState::NewPuzzle, session);
    } else {
        world.insert_resource(ActiveGame(session));
        enter_game(world);
    }
}

impl PlaythroughPersistence {
    pub(in crate::plugins) fn can_continue(&self, active: Option<&ActiveGame>) -> bool {
        self.has_saved_game || active.is_some_and(|game| self.dirty(game, false))
    }

    #[cfg(any(
        all(target_family = "wasm", feature = "browser-test-ui"),
        all(not(target_family = "wasm"), feature = "native-test-ui"),
    ))]
    pub(in crate::plugins) fn refresh_complete(&self) -> bool {
        !self.refresh && self.pending.is_none()
    }

    pub(in crate::plugins) fn request_continue(&mut self) {
        self.game_request = Some(GameRequest::Continue);
    }

    pub(in crate::plugins) fn request_resume(&mut self, id: PlaythroughId) {
        self.request_history_playthrough(HistoryRequest::Resume(id));
    }

    pub(in crate::plugins) fn request_retry(&mut self, id: PlaythroughId) {
        self.request_history_playthrough(HistoryRequest::Retry(id));
    }

    fn request_history_playthrough(&mut self, request: HistoryRequest) {
        self.game_request = Some(GameRequest::History(request));
        self.switch_failed = false;
        self.history_open_failed = false;
    }

    fn request_switch(&mut self, source: ScreenState, session: GameSession) {
        self.game_request = Some(GameRequest::Switch {
            source,
            session: Box::new(session),
        });
        self.switch_failed = false;
    }

    fn dirty(&self, session: &GameSession, playing: bool) -> bool {
        session.definition().is_some()
            && !self
                .checkpoint
                .as_ref()
                .is_some_and(|saved| saved.matches(session, playing))
    }

    fn save(&mut self, record: PlaythroughRecord) {
        let repository = self.repository.clone();
        self.pending = Some(run_operation(async move {
            Completion::Save(repository.save(&record).await.map(|()| record))
        }));
    }

    fn read_latest(&mut self, resume: bool) {
        let repository = self.repository.clone();
        self.refresh = false;
        self.pending = Some(run_operation(async move {
            Completion::Read {
                resume,
                result: repository.list().await.map(latest),
            }
        }));
    }

    fn read_history(&mut self) {
        let repository = self.repository.clone();
        self.refresh = false;
        self.pending = Some(run_operation(async move {
            Completion::History(repository.list().await.map(|mut records| {
                records.sort_unstable_by_key(|record| std::cmp::Reverse(save_order(record)));
                records
                    .iter()
                    .map(|record| HistoryEntry::from(&record.session))
                    .collect()
            }))
        }));
    }

    fn read_playthrough(&mut self, request: HistoryRequest) {
        let repository = self.repository.clone();
        self.pending = Some(run_operation(async move {
            Completion::HistoryPlaythrough {
                request,
                result: repository.load(request.id()).await,
            }
        }));
    }

    fn finish_read(
        &mut self,
        world: &mut World,
        resume: bool,
        result: RepositoryResult<Option<SavedPlaythrough>>,
    ) {
        // Re-entering Home queues a refresh and invalidates the earlier resume.
        let resume =
            resume && matches!(self.game_request, Some(GameRequest::Continue)) && !self.refresh;
        if resume {
            self.game_request = None;
        }
        let record = match result {
            Ok(record) => record,
            Err(error) => {
                warn!("Could not read playthroughs: {error}");
                return;
            }
        };
        self.has_saved_game = record.is_some();
        if !resume {
            return;
        }
        // Recheck local progress after an asynchronous read.
        if world
            .get_resource::<ActiveGame>()
            .is_some_and(|active| self.dirty(active, false))
        {
            self.open_game(world);
        } else if let Some(record) = record {
            self.request_switch(ScreenState::Home, record.session);
        } else {
            world.remove_resource::<ActiveGame>();
        }
    }

    fn open_game(&mut self, world: &mut World) {
        self.retry_at = None;
        enter_game(world);
    }

    fn finish_history(&mut self, result: RepositoryResult<Vec<HistoryEntry>>) {
        self.history_saves = match result {
            Ok(entries) => {
                self.has_saved_game = !entries.is_empty();
                HistorySaves::Ready(entries)
            }
            Err(error) => {
                warn!("Could not read playthrough history: {error}");
                HistorySaves::Unavailable
            }
        };
    }

    fn finish_history_playthrough(
        &mut self,
        request: HistoryRequest,
        result: RepositoryResult<Option<SavedPlaythrough>>,
    ) {
        if self.refresh
            || !matches!(self.game_request, Some(GameRequest::History(current)) if current == request)
        {
            return;
        }
        if let Ok(Some(record)) = result {
            let session = match request {
                HistoryRequest::Resume(_) => record.session,
                HistoryRequest::Retry(_) => record.session.retry(),
            };
            self.request_switch(ScreenState::History, session);
        } else {
            if let Err(error) = result {
                warn!("Could not read playthrough: {error}");
            }
            self.game_request = None;
            self.history_open_failed = true;
            self.refresh = true;
        }
    }

    fn switching_away(&self, active: Option<&ActiveGame>) -> bool {
        match self.game_request {
            Some(GameRequest::Switch { .. } | GameRequest::History(HistoryRequest::Retry(_))) => {
                true
            }
            Some(GameRequest::History(HistoryRequest::Resume(id))) => {
                active.is_some_and(|game| game.playthrough_id() != id)
            }
            _ => false,
        }
    }
}

fn refresh_on_enter(mut persistence: ResMut<PlaythroughPersistence>) {
    persistence.refresh = true;
}

fn refresh_history_on_enter(mut persistence: ResMut<PlaythroughPersistence>) {
    persistence.refresh = true;
    persistence.history_saves = HistorySaves::Loading;
    persistence.history_open_failed = false;
}

fn flush_on_pause(mut persistence: ResMut<PlaythroughPersistence>) {
    persistence.retry_at = None;
}

fn enter_game(world: &mut World) {
    world
        .resource_mut::<NextState<ScreenState>>()
        .set(ScreenState::Game);
}

fn run_operation(
    operation: impl Future<Output = Completion> + 'static,
) -> async_channel::Receiver<Completion> {
    let (sender, receiver) = async_channel::bounded(1);
    let run = async move {
        let _ = sender.try_send(operation.await);
    };
    // The desktop write completes before Bevy exits. IndexedDB must yield to the browser.
    #[cfg(not(target_family = "wasm"))]
    bevy::tasks::block_on(run);
    #[cfg(target_family = "wasm")]
    wasm_bindgen_futures::spawn_local(run);
    receiver
}

fn update_persistence(world: &mut World, mut exits: Local<MessageCursor<AppExit>>) {
    let exiting = exits
        .read(world.resource::<Messages<AppExit>>())
        .next()
        .is_some();
    let screen = world.resource::<State<ScreenState>>().get().clone();
    let can_navigate = !exiting
        && matches!(
            world.resource::<NextState<ScreenState>>(),
            NextState::Unchanged
        );

    world.resource_scope(|world, mut persistence: Mut<PlaythroughPersistence>| {
        if !can_navigate || !matches!(screen, ScreenState::NewPuzzle | ScreenState::History) {
            persistence.switch_failed = false;
        }
        if persistence
            .game_request
            .as_ref()
            .is_some_and(|request| !can_navigate || request.source() != screen)
        {
            persistence.game_request = None;
        }

        // At most one operation is in flight. Build the next snapshot from the live
        // session only after the previous operation completes, coalescing intervening edits.
        loop {
            if let Some(pending) = &persistence.pending {
                let Ok(completion) = pending.try_recv() else {
                    return;
                };
                persistence.pending = None;
                match completion {
                    Completion::Save(Ok(record)) => {
                        persistence.checkpoint = Some(record);
                        persistence.has_saved_game = true;
                        persistence.retry_at = None;
                    }
                    Completion::Save(Err(error)) => {
                        warn!("Could not save playthrough: {error}");
                        persistence.retry_at = Some(Instant::now() + SAVE_RETRY_DELAY);
                        if persistence.switching_away(world.get_resource::<ActiveGame>()) {
                            persistence.game_request = None;
                            persistence.switch_failed = true;
                        }
                        if exiting {
                            return;
                        }
                    }
                    Completion::Read { resume, result } => {
                        persistence.finish_read(world, resume, result);
                    }
                    Completion::History(result) => {
                        if screen == ScreenState::History && !persistence.refresh {
                            persistence.finish_history(result);
                        }
                    }
                    Completion::HistoryPlaythrough { request, result } => {
                        persistence.finish_history_playthrough(request, result);
                    }
                }
            }

            let active = world.get_resource::<ActiveGame>();
            let playing = screen == ScreenState::Game && !exiting;
            let dirty = active.is_some_and(|session| persistence.dirty(session, playing));

            if matches!(persistence.game_request, Some(GameRequest::Continue)) {
                if dirty {
                    // A storage refresh must never replace unsaved local progress.
                    persistence.game_request = None;
                    persistence.open_game(world);
                } else {
                    persistence.read_latest(true);
                }
                continue;
            }

            if let Some(GameRequest::History(request)) = persistence.game_request {
                if let Some(active) = active.filter(|game| game.playthrough_id() == request.id()) {
                    match request {
                        HistoryRequest::Resume(_) => {
                            persistence.game_request = None;
                            persistence.open_game(world);
                        }
                        HistoryRequest::Retry(_) => {
                            persistence.request_switch(ScreenState::History, active.retry());
                        }
                    }
                    continue;
                }
                if !dirty && !persistence.refresh {
                    persistence.read_playthrough(request);
                    continue;
                }
            }

            if !dirty {
                if let Some(GameRequest::Switch { session, .. }) = persistence
                    .game_request
                    .take_if(|request| matches!(request, GameRequest::Switch { .. }))
                {
                    world.insert_resource(ActiveGame(*session));
                    persistence.checkpoint = None;
                    persistence.open_game(world);
                    continue;
                }
            }

            let force_save = exiting || persistence.switching_away(active);
            let retry_ready = persistence
                .retry_at
                .is_none_or(|retry_at| Instant::now() >= retry_at);
            if dirty && (force_save || retry_ready) {
                let record = PlaythroughRecord::capture(active.unwrap(), timestamp_ms())
                    .expect("only playable sessions can be dirty");
                persistence.save(record);
                continue;
            }

            if persistence.refresh && !exiting {
                if screen == ScreenState::History {
                    persistence.read_history();
                } else {
                    persistence.read_latest(false);
                }
                continue;
            }
            return;
        }
    });
}
