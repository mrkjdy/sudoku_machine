use rexie::{ObjectStore, Rexie, Store, TransactionMode};
use wasm_bindgen::JsValue;

use super::{decode, storage_key, PlaythroughRepository, RepositoryResult};
use crate::puzzles::{PlaythroughId, PlaythroughRecord, SavedPlaythrough};

const DATABASE: &str = "sudoku-machine";
const STORE: &str = "playthroughs";

#[derive(Clone)]
pub(in crate::plugins::puzzles::persistence) struct Repository {
    database: String,
}

impl Repository {
    pub(in crate::plugins::puzzles::persistence) fn new() -> Self {
        Self {
            database: DATABASE.into(),
        }
    }

    async fn transact<T>(
        &self,
        mode: TransactionMode,
        operation: impl AsyncFnOnce(Store) -> rexie::Result<T>,
    ) -> RepositoryResult<T> {
        let database = Rexie::builder(&self.database)
            .version(1)
            .add_object_store(ObjectStore::new(STORE))
            .build()
            .await
            .map_err(|error| error.to_string())?;
        let result = async {
            let transaction = database.transaction(&[STORE], mode)?;
            let result = operation(transaction.store(STORE)?).await;
            let completion = transaction.done().await;
            Ok::<_, rexie::Error>((result?, completion?))
        }
        .await;
        database.close();
        let (value, completion) = result.map_err(|error| error.to_string())?;
        if !completion.is_committed() {
            return Err("IndexedDB transaction aborted".into());
        }
        Ok(value)
    }
}

impl PlaythroughRepository for Repository {
    async fn save(&self, record: &PlaythroughRecord) -> RepositoryResult<()> {
        let key = JsValue::from_str(&storage_key(record.id()));
        let json = serde_json::to_string(record).map_err(|error| error.to_string())?;
        self.transact(TransactionMode::ReadWrite, async |store| {
            store.put(&JsValue::from_str(&json), Some(&key)).await?;
            Ok(())
        })
        .await
    }

    async fn load(&self, id: PlaythroughId) -> RepositoryResult<Option<SavedPlaythrough>> {
        let key = storage_key(id);
        let value = self
            .transact(TransactionMode::ReadOnly, async |store| {
                store.get(JsValue::from_str(&key)).await
            })
            .await?;
        Ok(value.and_then(|value| decode(&key, value.as_string()?.as_bytes())))
    }

    async fn list(&self) -> RepositoryResult<Vec<SavedPlaythrough>> {
        let records = self
            .transact(TransactionMode::ReadOnly, async |store| {
                store.scan(None, None, None, None).await
            })
            .await?;
        Ok(records
            .into_iter()
            .filter_map(|(key, value)| decode(&key.as_string()?, value.as_string()?.as_bytes()))
            .collect())
    }
}

#[cfg(test)]
#[path = "browser_tests.rs"]
mod tests;
