use std::time::Duration;

use bevy::{prelude::*, state::app::StatesPlugin, tasks::futures_lite::future::zip};
use wasm_bindgen_test::wasm_bindgen_test;

use super::*;
use crate::{
    plugins::{
        puzzles::{
            persistence::{
                install_repository, latest, request_start, Completion, PlaythroughPersistence,
            },
            ActiveGame,
        },
        screens::ScreenState,
    },
    puzzles::{GameSession, PuzzleType},
};

fn test_repository() -> Repository {
    Repository {
        database: format!("sudoku-machine-test-{:032x}", rand::random::<u128>()),
    }
}

#[wasm_bindgen_test]
async fn independent_connections_keep_both_attempts_and_reopen_the_latest_valid_record() {
    let first = test_repository();
    let second = first.clone();
    assert!(first.list().await.unwrap().is_empty());

    let mut original = GameSession::from_seed(PuzzleType::Classic, "test".into());
    let retry = GameSession::from_seed(PuzzleType::Classic, "test".into());
    let id = original.playthrough_id();
    let retry_id = retry.playthrough_id();
    assert_ne!(id, retry_id);
    let original_record = PlaythroughRecord::capture(&original, 10).unwrap();
    let retry_record = PlaythroughRecord::capture(&retry, 10).unwrap();
    let (first_write, second_write) =
        zip(first.save(&original_record), second.save(&retry_record)).await;
    first_write.unwrap();
    second_write.unwrap();

    let reopened = first.clone();
    let records = reopened.list().await.unwrap();
    assert_eq!(records.len(), 2);
    assert_eq!(
        latest(records).unwrap().session.playthrough_id(),
        id.max(retry_id)
    );

    first
        .transact(TransactionMode::ReadWrite, async |store| {
            store
                .put(
                    &JsValue::from_str("{"),
                    Some(&JsValue::from_str("malformed")),
                )
                .await?;
            Ok(())
        })
        .await
        .unwrap();

    assert!(original.set_entry(0, 1, Some(6)));
    let elapsed = std::time::Duration::from_millis(725);
    original.advance_time(elapsed);
    second
        .save(&PlaythroughRecord::capture(&original, 5).unwrap())
        .await
        .unwrap();

    let restored = reopened.load(id).await.unwrap().unwrap();
    assert_eq!(restored.saved_at_ms, 5);
    assert_eq!(restored.session.created_at_ms(), original.created_at_ms());
    assert_eq!(
        restored.session.last_played_at_ms(),
        original.last_played_at_ms()
    );
    assert_eq!(restored.session.value(0, 1), Some(6));
    assert_eq!(restored.session.elapsed(), elapsed);
    assert_eq!(
        restored.session.definition().unwrap().givens(),
        original.definition().unwrap().givens()
    );
    let records = reopened.list().await.unwrap();
    assert_eq!(records.len(), 2);
    assert_eq!(latest(records).unwrap().session.playthrough_id(), retry_id);

    Rexie::delete(&first.database).await.unwrap();
}

#[wasm_bindgen_test]
async fn failed_open_leaves_the_last_committed_record_intact() {
    let repository = test_repository();
    let mut original = GameSession::from_seed(PuzzleType::Classic, "test".into());
    let record = PlaythroughRecord::capture(&original, 10).unwrap();
    repository.save(&record).await.unwrap();

    // A connection requesting the old schema version now fails to open.
    let database = Rexie::builder(&repository.database)
        .version(2)
        .add_object_store(ObjectStore::new(STORE))
        .build()
        .await
        .unwrap();
    assert!(original.set_entry(0, 1, Some(6)));
    let update = PlaythroughRecord::capture(&original, 20).unwrap();
    assert!(repository.save(&update).await.is_err());

    let transaction = database
        .transaction(&[STORE], TransactionMode::ReadOnly)
        .unwrap();
    let saved = transaction
        .store(STORE)
        .unwrap()
        .get(JsValue::from_str(&storage_key(record.id())))
        .await
        .unwrap()
        .unwrap();
    assert!(transaction.done().await.unwrap().is_committed());
    assert_eq!(
        saved.as_string().unwrap(),
        serde_json::to_string(&record).unwrap()
    );
    database.close();
    Rexie::delete(&repository.database).await.unwrap();
}

#[wasm_bindgen_test]
async fn failed_save_keeps_local_progress_and_switch_retries_with_the_latest_edits() {
    let repository = test_repository();
    let mut app = App::new();
    app.add_plugins(StatesPlugin)
        .insert_state(ScreenState::Game);
    install_repository(&mut app, repository.clone());
    // This test starts in Game and exercises only save operations.
    app.world_mut()
        .resource_mut::<PlaythroughPersistence>()
        .refresh = false;

    let mut original = GameSession::from_seed(PuzzleType::Classic, "test".into());
    assert!(original.set_entry(0, 1, Some(5)));
    let original_id = original.playthrough_id();
    app.insert_resource(ActiveGame(original));
    app.update();
    await_save_completion(&mut app).await;
    app.update();
    let committed = repository.load(original_id).await.unwrap().unwrap();

    let tick = Duration::from_millis(125);
    let mut active = app.world_mut().resource_mut::<ActiveGame>();
    assert!(active.set_entry(0, 1, Some(6)));
    active.advance_time(tick);
    // Hold the first edit's save in flight while the later edits are made.
    let (failure, pending) = async_channel::bounded(1);
    app.world_mut()
        .resource_mut::<PlaythroughPersistence>()
        .pending = Some(pending);
    for digit in [7, 8] {
        let mut active = app.world_mut().resource_mut::<ActiveGame>();
        assert!(active.set_entry(0, 1, Some(digit)));
        active.advance_time(tick);
        app.update();
    }
    assert!(checkpoint(&app).matches(&committed.session, false));

    app.world_mut()
        .resource_mut::<NextState<ScreenState>>()
        .set(ScreenState::NewPuzzle);
    app.update();
    request_start(
        app.world_mut(),
        GameSession::from_seed(PuzzleType::Classic, "replacement".into()),
    );
    app.update();
    assert_eq!(
        app.world().resource::<ActiveGame>().playthrough_id(),
        original_id
    );

    assert!(failure
        .try_send(Completion::Save(Err("injected save failure".into())))
        .is_ok());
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
    assert_eq!(active.playthrough_id(), original_id);
    assert_eq!(active.value(0, 1), Some(8));
    let last_played_at_ms = active.last_played_at_ms();
    let elapsed = tick * 3;
    assert_eq!(active.elapsed(), elapsed);
    assert!(checkpoint(&app).matches(&committed.session, false));
    let saved = repository.load(original_id).await.unwrap().unwrap();
    assert_eq!(saved.saved_at_ms, committed.saved_at_ms);
    assert_eq!(
        saved.session.last_played_at_ms(),
        committed.session.last_played_at_ms()
    );
    assert_eq!(saved.session.value(0, 1), Some(5));
    assert_eq!(saved.session.elapsed(), Duration::ZERO);

    let replacement = GameSession::from_seed(PuzzleType::Classic, "replacement".into());
    let replacement_id = replacement.playthrough_id();
    request_start(app.world_mut(), replacement);
    app.update();
    assert_eq!(
        app.world().resource::<ActiveGame>().playthrough_id(),
        original_id
    );
    assert!(checkpoint(&app).matches(&committed.session, false));

    await_save_completion(&mut app).await;
    let retried = repository.load(original_id).await.unwrap().unwrap();
    assert_eq!(retried.session.value(0, 1), Some(8));
    assert_eq!(retried.session.elapsed(), elapsed);
    assert_eq!(retried.session.last_played_at_ms(), last_played_at_ms);
    app.update();

    await_save_completion(&mut app).await;
    app.update();
    assert_eq!(
        app.world().resource::<State<ScreenState>>().get(),
        &ScreenState::Game
    );
    let active = app.world().resource::<ActiveGame>();
    assert_eq!(active.playthrough_id(), replacement_id);
    assert!(checkpoint(&app).matches(active, false));
    assert_eq!(repository.list().await.unwrap().len(), 2);
    Rexie::delete(&repository.database).await.unwrap();
}

#[wasm_bindgen_test]
async fn returning_home_requires_a_fresh_continue_read() {
    let repository = test_repository();
    let older = GameSession::from_seed(PuzzleType::Classic, "older".into());
    repository
        .save(&PlaythroughRecord::capture(&older, 10).unwrap())
        .await
        .unwrap();

    let mut app = App::new();
    app.add_plugins(StatesPlugin)
        .insert_state(ScreenState::Home);
    install_repository(&mut app, repository.clone());
    app.update();
    let (ready, initial_read) = hold_completion(&mut app).await;
    assert!(ready.try_send(initial_read).is_ok());
    app.update();
    assert!(app
        .world()
        .resource::<PlaythroughPersistence>()
        .can_continue(None));

    app.world_mut()
        .resource_mut::<PlaythroughPersistence>()
        .request_continue();
    app.update();
    // IndexedDB has read the old snapshot, but Bevy has yet to receive it.
    let (ready, first_continue) = hold_completion(&mut app).await;
    for screen in [ScreenState::History, ScreenState::Home] {
        app.world_mut()
            .resource_mut::<NextState<ScreenState>>()
            .set(screen);
        app.update();
    }

    let newer = GameSession::from_seed(PuzzleType::Classic, "newer".into());
    let newer_id = newer.playthrough_id();
    repository
        .save(&PlaythroughRecord::capture(&newer, 20).unwrap())
        .await
        .unwrap();
    app.world_mut()
        .resource_mut::<PlaythroughPersistence>()
        .request_continue();
    assert!(ready.try_send(first_continue).is_ok());
    app.update();
    assert!(!app.world().contains_resource::<ActiveGame>());

    let (ready, second_continue) = hold_completion(&mut app).await;
    assert!(ready.try_send(second_continue).is_ok());
    app.update();
    assert_eq!(
        app.world().resource::<ActiveGame>().playthrough_id(),
        newer_id
    );
    await_save_completion(&mut app).await;
    app.update();
    assert_eq!(
        app.world().resource::<State<ScreenState>>().get(),
        &ScreenState::Game
    );
    Rexie::delete(&repository.database).await.unwrap();
}

#[wasm_bindgen_test]
async fn continue_keeps_local_edits_made_while_the_read_is_pending() {
    let repository = test_repository();
    let original = GameSession::from_seed(PuzzleType::Classic, "test".into());
    let original_id = original.playthrough_id();
    let another = GameSession::from_seed(PuzzleType::Classic, "another".into());
    repository
        .save(&PlaythroughRecord::capture(&another, u64::MAX).unwrap())
        .await
        .unwrap();

    let mut app = App::new();
    app.add_plugins(StatesPlugin)
        .insert_state(ScreenState::Home)
        .insert_resource(ActiveGame(original));
    install_repository(&mut app, repository.clone());
    app.update();
    await_save_completion(&mut app).await;
    app.update();
    let (sender, refresh) = hold_completion(&mut app).await;
    assert!(sender.try_send(refresh).is_ok());
    app.update();

    app.world_mut()
        .resource_mut::<PlaythroughPersistence>()
        .request_continue();
    app.update();
    let (sender, read) = hold_completion(&mut app).await;
    let elapsed = Duration::from_millis(375);
    let mut active = app.world_mut().resource_mut::<ActiveGame>();
    assert!(active.set_entry(0, 1, Some(6)));
    active.advance_time(elapsed);
    assert!(sender.try_send(read).is_ok());
    app.update();
    await_save_completion(&mut app).await;
    app.update();

    assert_eq!(
        app.world().resource::<State<ScreenState>>().get(),
        &ScreenState::Game
    );
    let active = app.world().resource::<ActiveGame>();
    assert_eq!(active.playthrough_id(), original_id);
    let saved = repository.load(original_id).await.unwrap().unwrap();
    assert_eq!(saved.session.value(0, 1), Some(6));
    assert_eq!(saved.session.elapsed(), elapsed);
    Rexie::delete(&repository.database).await.unwrap();
}

#[wasm_bindgen_test]
async fn history_uses_the_latest_selection_while_another_attempt_is_loading() {
    let repository = test_repository();
    let first = GameSession::from_seed(PuzzleType::Classic, "test".into());
    let mut second = GameSession::from_seed(PuzzleType::Classic, "test".into());
    let elapsed = Duration::from_secs(12);
    assert!(second.set_entry(0, 1, Some(6)));
    second.advance_time(elapsed);
    for (session, saved_at) in [(&first, 10), (&second, 20)] {
        repository
            .save(&PlaythroughRecord::capture(session, saved_at).unwrap())
            .await
            .unwrap();
    }

    let mut app = App::new();
    app.add_plugins(StatesPlugin)
        .insert_state(ScreenState::History);
    install_repository(&mut app, repository.clone());
    app.update();
    let (sender, history) = hold_completion(&mut app).await;
    assert!(sender.try_send(history).is_ok());
    app.update();

    app.world_mut()
        .resource_mut::<PlaythroughPersistence>()
        .request_resume(first.playthrough_id());
    app.update();
    let (sender, first_read) = hold_completion(&mut app).await;
    app.world_mut()
        .resource_mut::<PlaythroughPersistence>()
        .request_resume(second.playthrough_id());
    assert!(sender.try_send(first_read).is_ok());
    app.update();
    assert!(!app.world().contains_resource::<ActiveGame>());

    let (sender, second_read) = hold_completion(&mut app).await;
    assert!(sender.try_send(second_read).is_ok());
    app.update();
    await_save_completion(&mut app).await;
    app.update();
    assert_eq!(
        app.world().resource::<State<ScreenState>>().get(),
        &ScreenState::Game
    );
    let active = app.world().resource::<ActiveGame>();
    assert_eq!(active.playthrough_id(), second.playthrough_id());
    assert_eq!(active.value(0, 1), Some(6));
    assert_eq!(active.elapsed(), elapsed);
    Rexie::delete(&repository.database).await.unwrap();
}

#[wasm_bindgen_test]
async fn history_retries_the_selected_saved_board_when_a_resume_read_is_already_pending() {
    let repository = test_repository();
    let current = GameSession::from_seed(PuzzleType::Classic, "test".into());
    let mut older = GameSession::from_seed(PuzzleType::Classic, "older-board".into());
    let older_id = older.playthrough_id();
    let clues = *older.definition().unwrap().givens();
    assert_ne!(&clues, current.definition().unwrap().givens());
    let elapsed = Duration::from_secs(12);
    older.advance_time(elapsed);
    // Model a historical board whose saved seed now generates the current board.
    let mut record = serde_json::to_value(PlaythroughRecord::capture(&older, 10).unwrap()).unwrap();
    record["seed"] = serde_json::json!(current.seed());
    repository
        .save(&serde_json::from_value(record).unwrap())
        .await
        .unwrap();
    repository
        .save(&PlaythroughRecord::capture(&current, 20).unwrap())
        .await
        .unwrap();

    let mut app = App::new();
    app.add_plugins(StatesPlugin)
        .insert_state(ScreenState::History);
    install_repository(&mut app, repository.clone());
    app.update();
    let (sender, history) = hold_completion(&mut app).await;
    assert!(sender.try_send(history).is_ok());
    app.update();

    app.world_mut()
        .resource_mut::<PlaythroughPersistence>()
        .request_resume(older_id);
    app.update();
    let (sender, resume) = hold_completion(&mut app).await;
    app.world_mut()
        .resource_mut::<PlaythroughPersistence>()
        .request_retry(older_id);
    assert!(sender.try_send(resume).is_ok());
    app.update();
    assert!(!app.world().contains_resource::<ActiveGame>());

    let (sender, retry) = hold_completion(&mut app).await;
    assert!(sender.try_send(retry).is_ok());
    app.update();
    await_save_completion(&mut app).await;
    app.update();
    assert_eq!(
        app.world().resource::<State<ScreenState>>().get(),
        &ScreenState::Game
    );
    let active = app.world().resource::<ActiveGame>();
    assert_ne!(active.playthrough_id(), older_id);
    assert_ne!(active.playthrough_id(), current.playthrough_id());
    assert_eq!(active.seed(), current.seed());
    assert_eq!(active.definition().unwrap().givens(), &clues);
    assert_eq!(active.elapsed(), Duration::ZERO);
    assert_eq!(
        repository
            .load(older_id)
            .await
            .unwrap()
            .unwrap()
            .session
            .elapsed(),
        elapsed
    );
    assert_eq!(repository.list().await.unwrap().len(), 3);
    Rexie::delete(&repository.database).await.unwrap();
}

fn checkpoint(app: &App) -> &PlaythroughRecord {
    app.world()
        .resource::<PlaythroughPersistence>()
        .checkpoint
        .as_ref()
        .unwrap()
}

async fn await_save_completion(app: &mut App) {
    let (sender, completion) = hold_completion(app).await;
    assert!(matches!(completion, Completion::Save(Ok(_))));
    assert!(sender.try_send(completion).is_ok());
}

async fn hold_completion(app: &mut App) -> (async_channel::Sender<Completion>, Completion) {
    // Wait for IndexedDB while controlling when Bevy receives the result.
    let (sender, ready) = async_channel::bounded(1);
    let pending = app
        .world_mut()
        .resource_mut::<PlaythroughPersistence>()
        .pending
        .replace(ready)
        .unwrap();
    (sender, pending.recv().await.unwrap())
}
