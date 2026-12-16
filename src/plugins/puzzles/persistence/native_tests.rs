use std::{thread, time::Duration};

use bevy::{prelude::*, state::app::StatesPlugin, tasks::block_on};

use super::*;
use crate::{
    plugins::{
        puzzles::{
            persistence::{
                install_repository, latest, request_start, Completion, HistorySaves,
                PlaythroughPersistence,
            },
            ActiveGame,
        },
        screens::ScreenState,
    },
    puzzles::{GameSession, PuzzleType},
};

fn app_with_repository(repository: Repository, screen: ScreenState) -> App {
    let mut app = App::new();
    app.add_plugins(StatesPlugin).insert_state(screen);
    install_repository(&mut app, repository);
    app
}

fn session() -> GameSession {
    GameSession::from_seed(PuzzleType::Classic, "test".into())
}

#[test]
fn independent_writers_keep_both_attempts_and_replace_only_the_matching_id() {
    let directory = tempfile::tempdir().unwrap();
    let first = Repository::at(directory.path());
    let second = Repository::at(directory.path());
    let mut original = session();
    let another = session();
    assert_ne!(original.playthrough_id(), another.playthrough_id());

    thread::scope(|scope| {
        scope.spawn(|| {
            block_on(first.save(&PlaythroughRecord::capture(&original, 10).unwrap())).unwrap()
        });
        scope.spawn(|| {
            block_on(second.save(&PlaythroughRecord::capture(&another, 10).unwrap())).unwrap()
        });
    });

    // Recreate the repository to read what another process would see on startup.
    let reopened = Repository::at(directory.path());
    let records = block_on(reopened.list()).unwrap();
    assert_eq!(records.len(), 2);
    assert_eq!(
        latest(records).unwrap().session.playthrough_id(),
        original.playthrough_id().max(another.playthrough_id())
    );

    assert!(original.set_entry(0, 1, Some(6)));
    block_on(second.save(&PlaythroughRecord::capture(&original, 5).unwrap())).unwrap();
    let replaced = block_on(reopened.load(original.playthrough_id()))
        .unwrap()
        .unwrap();
    assert_eq!(replaced.saved_at_ms, 5);
    assert_eq!(replaced.session.value(0, 1), Some(6));
    assert_eq!(block_on(reopened.list()).unwrap().len(), 2);
}

#[test]
fn skips_corrupt_and_unsupported_records_and_leaves_old_stores_alone() {
    let directory = tempfile::tempdir().unwrap();
    let legacy = directory.path().join("active-game.json");
    fs::write(&legacy, "development save").unwrap();
    let repository = Repository::at(directory.path());
    assert!(block_on(repository.list()).unwrap().is_empty());

    let record = PlaythroughRecord::capture(&session(), 10).unwrap();
    block_on(repository.save(&record)).unwrap();
    let playthroughs = repository.directory().unwrap();
    fs::write(
        playthroughs.join("00000000000000000000000000000000.json"),
        "{",
    )
    .unwrap();
    let mut unsupported = serde_json::to_value(record).unwrap();
    unsupported["version"] = serde_json::json!("99");
    fs::write(
        playthroughs.join("01010101010101010101010101010101.json"),
        unsupported.to_string(),
    )
    .unwrap();
    assert_eq!(block_on(repository.list()).unwrap().len(), 1);
    assert!(block_on(repository.load([0; 16])).unwrap().is_none());
    assert_eq!(fs::read_to_string(legacy).unwrap(), "development save");
}

#[test]
fn continue_refreshes_and_pause_and_exit_save_exact_time() {
    let directory = tempfile::tempdir().unwrap();
    let repository = Repository::at(directory.path());
    let mut app = app_with_repository(repository.clone(), ScreenState::Game);
    let original = session();
    let id = original.playthrough_id();
    let created_at_ms = original.created_at_ms();
    app.insert_resource(ActiveGame(original));
    app.update();
    let elapsed = Duration::from_millis(375);
    app.world_mut()
        .resource_mut::<ActiveGame>()
        .advance_time(elapsed);
    app.update();
    let initial = block_on(repository.load(id)).unwrap().unwrap();
    assert_eq!(initial.session.elapsed(), Duration::ZERO);
    assert_eq!(initial.session.created_at_ms(), created_at_ms);
    assert_eq!(initial.session.last_played_at_ms(), created_at_ms);

    let last_played_at_ms = app.world().resource::<ActiveGame>().last_played_at_ms();
    app.world_mut().write_message(AppExit::Success);
    app.update();
    let exited = block_on(repository.load(id)).unwrap().unwrap();
    assert_eq!(exited.session.elapsed(), elapsed);
    assert_eq!(exited.session.last_played_at_ms(), last_played_at_ms);

    let mut reopened = app_with_repository(repository.clone(), ScreenState::Home);
    reopened.update();
    assert!(
        reopened
            .world()
            .resource::<PlaythroughPersistence>()
            .has_saved_game
    );

    let mut another = session();
    assert!(another.set_entry(0, 1, Some(7)));
    let another_id = another.playthrough_id();
    block_on(repository.save(&PlaythroughRecord::capture(&another, u64::MAX).unwrap())).unwrap();
    reopened
        .world_mut()
        .resource_mut::<PlaythroughPersistence>()
        .request_continue();
    reopened.update();
    reopened.update();
    assert_eq!(
        reopened.world().resource::<State<ScreenState>>().get(),
        &ScreenState::Game
    );
    let resumed = reopened.world().resource::<ActiveGame>();
    assert_eq!(resumed.playthrough_id(), another_id);
    assert_eq!(resumed.value(0, 1), Some(7));
    assert_eq!(resumed.created_at_ms(), another.created_at_ms());
    let resaved = block_on(repository.load(another_id)).unwrap().unwrap();
    assert_ne!(resaved.saved_at_ms, u64::MAX);
    assert_eq!(
        resaved.session.last_played_at_ms(),
        another.last_played_at_ms()
    );

    let mut resumed = reopened.world_mut().resource_mut::<ActiveGame>();
    resumed.advance_time(elapsed);
    let last_played_at_ms = resumed.last_played_at_ms();
    reopened
        .world_mut()
        .resource_mut::<NextState<ScreenState>>()
        .set(ScreenState::Home);
    reopened.update();
    let paused = block_on(repository.load(another_id)).unwrap().unwrap();
    assert_eq!(paused.session.elapsed(), elapsed);
    assert_eq!(paused.session.created_at_ms(), another.created_at_ms());
    assert_eq!(paused.session.last_played_at_ms(), last_played_at_ms);

    reopened
        .world_mut()
        .resource_mut::<NextState<ScreenState>>()
        .set(ScreenState::History);
    reopened.update();
    let viewed = block_on(repository.load(another_id)).unwrap().unwrap();
    assert_eq!(viewed.saved_at_ms, paused.saved_at_ms);
    assert_eq!(viewed.session.last_played_at_ms(), last_played_at_ms);
}

#[test]
fn continue_stays_home_when_a_record_cannot_be_read() {
    let directory = tempfile::tempdir().unwrap();
    let repository = Repository::at(directory.path());
    let mut app = app_with_repository(repository.clone(), ScreenState::Home);
    let original = session();
    let original_id = original.playthrough_id();
    app.insert_resource(ActiveGame(original));
    app.update();

    let newer = session();
    let newer_id = newer.playthrough_id();
    let filename = format!("{}.json", storage_key(newer_id));
    let path = repository.directory().unwrap().join(&filename);
    // Reading a directory as a record produces an I/O error without relying on permissions.
    fs::create_dir(&path).unwrap();

    app.world_mut()
        .resource_mut::<PlaythroughPersistence>()
        .request_continue();
    app.update();
    app.update();
    assert_eq!(
        app.world().resource::<State<ScreenState>>().get(),
        &ScreenState::Home
    );
    assert_eq!(
        app.world().resource::<ActiveGame>().playthrough_id(),
        original_id
    );
    let error = block_on(repository.list())
        .err()
        .expect("record read error");
    assert!(error.contains(&filename));

    fs::remove_dir(&path).unwrap();
    block_on(repository.save(&PlaythroughRecord::capture(&newer, u64::MAX).unwrap())).unwrap();
    app.world_mut()
        .resource_mut::<PlaythroughPersistence>()
        .request_continue();
    app.update();
    app.update();
    assert_eq!(
        app.world().resource::<State<ScreenState>>().get(),
        &ScreenState::Game
    );
    assert_eq!(
        app.world().resource::<ActiveGame>().playthrough_id(),
        newer_id
    );
}

#[test]
fn failed_switch_preserves_committed_and_unsaved_progress_for_retry() {
    let directory = tempfile::tempdir().unwrap();
    let repository = Repository::at(directory.path());
    let mut app = app_with_repository(repository.clone(), ScreenState::NewPuzzle);
    let mut original = session();
    assert!(original.set_entry(0, 1, Some(5)));
    let id = original.playthrough_id();
    app.insert_resource(ActiveGame(original));
    app.update();

    // Make the next staging write fail while keeping the previous record.
    let backup = directory.path().join("backup");
    let playthroughs = repository.directory().unwrap();
    fs::rename(playthroughs, &backup).unwrap();
    fs::write(playthroughs, "blocks the playthroughs directory").unwrap();
    let mut active = app.world_mut().resource_mut::<ActiveGame>();
    assert!(active.set_entry(0, 1, Some(6)));
    let elapsed = Duration::from_millis(375);
    active.advance_time(elapsed);
    request_start(app.world_mut(), session());
    app.update();
    assert!(
        app.world()
            .resource::<PlaythroughPersistence>()
            .switch_failed
    );
    assert_eq!(
        app.world().resource::<State<ScreenState>>().get(),
        &ScreenState::NewPuzzle
    );
    let active = app.world().resource::<ActiveGame>();
    assert_eq!(active.playthrough_id(), id);
    assert_eq!(active.value(0, 1), Some(6));

    fs::remove_file(playthroughs).unwrap();
    fs::rename(backup, playthroughs).unwrap();
    assert_eq!(
        block_on(repository.load(id))
            .unwrap()
            .unwrap()
            .session
            .value(0, 1),
        Some(5)
    );

    let retry = session();
    let retry_id = retry.playthrough_id();
    request_start(app.world_mut(), retry);
    app.update();
    app.update();
    let saved = block_on(repository.load(id)).unwrap().unwrap();
    assert_eq!(saved.session.value(0, 1), Some(6));
    assert_eq!(saved.session.elapsed(), elapsed);
    assert_eq!(
        app.world().resource::<ActiveGame>().playthrough_id(),
        retry_id
    );
    assert_eq!(block_on(repository.list()).unwrap().len(), 2);
}

#[test]
fn latest_start_request_waits_for_the_outgoing_save() {
    let directory = tempfile::tempdir().unwrap();
    let repository = Repository::at(directory.path());
    let mut app = app_with_repository(repository.clone(), ScreenState::NewPuzzle);
    let original = session();
    let original_id = original.playthrough_id();
    app.insert_resource(ActiveGame(original));
    app.update();

    let mut active = app.world_mut().resource_mut::<ActiveGame>();
    assert!(active.set_entry(0, 1, Some(6)));
    let outgoing = PlaythroughRecord::capture(&active, 10).unwrap();
    let (completion, pending) = async_channel::bounded(1);
    app.world_mut()
        .resource_mut::<PlaythroughPersistence>()
        .pending = Some(pending);

    request_start(
        app.world_mut(),
        GameSession::from_seed(PuzzleType::Classic, "first seed".into()),
    );
    app.update();
    request_start(
        app.world_mut(),
        GameSession::from_seed(PuzzleType::Classic, "latest seed".into()),
    );
    app.update();
    assert_eq!(
        app.world().resource::<ActiveGame>().playthrough_id(),
        original_id
    );
    assert_eq!(
        app.world().resource::<State<ScreenState>>().get(),
        &ScreenState::NewPuzzle
    );

    block_on(repository.save(&outgoing)).unwrap();
    assert!(completion.try_send(Completion::Save(Ok(outgoing))).is_ok());
    app.update();
    app.update();
    assert_eq!(
        app.world().resource::<State<ScreenState>>().get(),
        &ScreenState::Game
    );
    assert_eq!(app.world().resource::<ActiveGame>().seed(), "latest seed");
    let saved = block_on(repository.load(original_id)).unwrap().unwrap();
    assert_eq!(saved.session.value(0, 1), Some(6));
    assert_eq!(block_on(repository.list()).unwrap().len(), 2);
}

#[test]
fn history_resumes_the_selected_attempt_by_id_after_a_failed_switch() {
    let directory = tempfile::tempdir().unwrap();
    let repository = Repository::at(directory.path());
    let mut older = session();
    assert!(older.set_entry(0, 1, Some(4)));
    let older_time = Duration::from_secs(37);
    older.advance_time(older_time);
    let older_id = older.playthrough_id();
    let older_clues = *older.definition().unwrap().givens();
    block_on(repository.save(&PlaythroughRecord::capture(&older, 10).unwrap())).unwrap();

    let newer = session();
    let newer_id = newer.playthrough_id();
    let mut app = app_with_repository(repository.clone(), ScreenState::History);
    app.insert_resource(ActiveGame(newer));
    app.update();
    let HistorySaves::Ready(entries) = &app
        .world()
        .resource::<PlaythroughPersistence>()
        .history_saves
    else {
        panic!("History should finish loading");
    };
    assert_eq!(
        entries.iter().map(|entry| entry.id).collect::<Vec<_>>(),
        [newer_id, older_id]
    );

    let mut active = app.world_mut().resource_mut::<ActiveGame>();
    assert!(active.set_entry(0, 1, Some(6)));
    let (completion, pending) = async_channel::bounded(1);
    let mut persistence = app.world_mut().resource_mut::<PlaythroughPersistence>();
    persistence.pending = Some(pending);
    persistence.request_resume(older_id);
    assert!(completion
        .try_send(Completion::Save(Err("injected save failure".into())))
        .is_ok());
    app.update();
    app.update();
    assert_eq!(
        app.world().resource::<State<ScreenState>>().get(),
        &ScreenState::History
    );
    let active = app.world().resource::<ActiveGame>();
    assert_eq!(active.playthrough_id(), newer_id);
    assert_eq!(active.value(0, 1), Some(6));
    assert!(
        app.world()
            .resource::<PlaythroughPersistence>()
            .switch_failed
    );

    app.world_mut()
        .resource_mut::<PlaythroughPersistence>()
        .request_resume(older_id);
    app.update();
    app.update();
    assert_eq!(
        app.world().resource::<State<ScreenState>>().get(),
        &ScreenState::Game
    );
    let active = app.world().resource::<ActiveGame>();
    assert_eq!(active.playthrough_id(), older_id);
    assert_eq!(active.definition().unwrap().givens(), &older_clues);
    assert_eq!(active.value(0, 1), Some(4));
    assert_eq!(active.elapsed(), older_time);
    let saved = block_on(repository.load(newer_id)).unwrap().unwrap();
    assert_eq!(saved.session.value(0, 1), Some(6));
}

#[test]
fn history_retry_of_current_attempt_waits_for_a_successful_save() {
    let directory = tempfile::tempdir().unwrap();
    let repository = Repository::at(directory.path());
    let mut app = app_with_repository(repository.clone(), ScreenState::History);
    let original = session();
    let original_id = original.playthrough_id();
    let clues = *original.definition().unwrap().givens();
    app.insert_resource(ActiveGame(original));
    app.update();

    let elapsed = Duration::from_millis(12_345);
    let mut active = app.world_mut().resource_mut::<ActiveGame>();
    assert!(active.set_entry(0, 1, Some(6)));
    active.advance_time(elapsed);
    let last_played_at_ms = active.last_played_at_ms();

    let (completion, pending) = async_channel::bounded(1);
    let mut persistence = app.world_mut().resource_mut::<PlaythroughPersistence>();
    persistence.pending = Some(pending);
    persistence.request_retry(original_id);
    assert!(completion
        .try_send(Completion::Save(Err("injected save failure".into())))
        .is_ok());
    app.update();
    app.update();

    let world = app.world();
    assert_eq!(
        world.resource::<State<ScreenState>>().get(),
        &ScreenState::History
    );
    assert!(world.resource::<PlaythroughPersistence>().switch_failed);
    let active = world.resource::<ActiveGame>();
    assert_eq!(active.playthrough_id(), original_id);
    assert_eq!(active.value(0, 1), Some(6));
    assert_eq!(active.elapsed(), elapsed);

    app.world_mut()
        .resource_mut::<PlaythroughPersistence>()
        .request_retry(original_id);
    app.update();
    app.update();

    let world = app.world();
    assert_eq!(
        world.resource::<State<ScreenState>>().get(),
        &ScreenState::Game
    );
    let retry = world.resource::<ActiveGame>();
    assert_ne!(retry.playthrough_id(), original_id);
    assert_eq!(retry.definition().unwrap().givens(), &clues);
    assert_eq!(retry.value(0, 1), None);
    assert_eq!(retry.elapsed(), Duration::ZERO);
    assert_eq!(retry.last_played_at_ms(), retry.created_at_ms());
    let records = block_on(repository.list()).unwrap();
    assert_eq!(records.len(), 2);
    let original = block_on(repository.load(original_id))
        .unwrap()
        .unwrap()
        .session;
    assert_eq!(original.seed(), retry.seed());
    assert_eq!(original.value(0, 1), Some(6));
    assert_eq!(original.elapsed(), elapsed);
    assert_eq!(original.last_played_at_ms(), last_played_at_ms);
}
