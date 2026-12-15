use crate::puzzles::{PlaythroughId, PlaythroughRecord, SavedPlaythrough};

#[cfg(target_family = "wasm")]
#[path = "browser.rs"]
mod platform;
#[cfg(not(target_family = "wasm"))]
#[path = "native.rs"]
mod platform;

pub(super) use platform::Repository;

pub(super) type RepositoryResult<T> = Result<T, String>;

/// Each write replaces one complete record. For the same ID, the last successful write wins.
pub(super) trait PlaythroughRepository {
    async fn save(&self, record: &PlaythroughRecord) -> RepositoryResult<()>;

    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "History actions will load an individual playthrough"
        )
    )]
    async fn load(&self, id: PlaythroughId) -> RepositoryResult<Option<SavedPlaythrough>>;

    async fn list(&self) -> RepositoryResult<Vec<SavedPlaythrough>>;
}

pub(super) fn latest(records: Vec<SavedPlaythrough>) -> Option<SavedPlaythrough> {
    records
        .into_iter()
        .max_by_key(|record| (record.saved_at_ms, record.session.playthrough_id()))
}

fn storage_key(id: PlaythroughId) -> String {
    format!("{:032x}", u128::from_be_bytes(id))
}

fn decode(key: &str, json: &[u8]) -> Option<SavedPlaythrough> {
    let record = serde_json::from_slice::<PlaythroughRecord>(json).ok()?;
    if storage_key(record.id()) != key {
        return None;
    }
    record.restore()
}
