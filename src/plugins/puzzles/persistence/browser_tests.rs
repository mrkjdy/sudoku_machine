use bevy::tasks::futures_lite::future::zip;
use wasm_bindgen_test::wasm_bindgen_test;

use super::*;
use crate::{
    plugins::puzzles::persistence::latest,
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
