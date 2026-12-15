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
    puzzles::{timestamp_ms, GameSession, PlaythroughRecord, SavedPlaythrough},
};

mod repository;
use repository::{latest, PlaythroughRepository, Repository, RepositoryResult};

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
        game_request: None,
        pending: None,
        checkpoint: None,
        retry_at: None,
    })
    .add_systems(OnEnter(ScreenState::Home), refresh_on_enter)
    .add_systems(OnEnter(ScreenState::History), refresh_on_enter)
    .add_systems(OnExit(ScreenState::Game), flush_on_pause)
    .add_systems(Last, update_persistence.in_set(OnAppExitSystems));
}

#[derive(Resource)]
pub(in crate::plugins) struct PlaythroughPersistence {
    repository: Repository,
    has_saved_game: bool,
    pub(in crate::plugins) switch_failed: bool,
    refresh: bool,
    game_request: Option<GameRequest>,
    pending: Option<async_channel::Receiver<Completion>>,
    checkpoint: Option<PlaythroughRecord>,
    retry_at: Option<Instant>,
}

enum GameRequest {
    Continue,
    Switch {
        source: ScreenState,
        session: Box<GameSession>,
    },
}

impl GameRequest {
    fn source(&self) -> ScreenState {
        match self {
            Self::Continue => ScreenState::Home,
            Self::Switch { source, .. } => source.clone(),
        }
    }
}

enum Completion {
    Save(RepositoryResult<PlaythroughRecord>),
    Read {
        resume: bool,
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
}

fn refresh_on_enter(mut persistence: ResMut<PlaythroughPersistence>) {
    persistence.refresh = true;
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
        if !can_navigate || screen != ScreenState::NewPuzzle {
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
                        if matches!(persistence.game_request, Some(GameRequest::Switch { .. })) {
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

            if !dirty {
                if let Some(GameRequest::Switch { session, .. }) = persistence.game_request.take() {
                    world.insert_resource(ActiveGame(*session));
                    persistence.checkpoint = None;
                    persistence.open_game(world);
                    continue;
                }
            }

            let force_save =
                exiting || matches!(persistence.game_request, Some(GameRequest::Switch { .. }));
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
                persistence.read_latest(false);
                continue;
            }
            return;
        }
    });
}
