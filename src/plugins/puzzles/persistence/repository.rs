use crate::puzzles::{PlaythroughId, PlaythroughRecord, SavedPlaythrough};

#[cfg(target_family = "wasm")]
#[path = "browser.rs"]
mod platform;
#[cfg(not(target_family = "wasm"))]
#[path = "native.rs"]
mod platform;

pub(super) use platform::Repository;

pub(super) type RepositoryResult<T> = Result<T, String>;

/// Local storage shared by Continue and History.
///
/// Each playthrough is stored independently by ID, not by seed. A save
/// atomically replaces one complete record; a failed write must not replace
/// the previous committed record. Writes to distinct IDs must not interfere.
///
/// Concurrent writes to the same ID intentionally use last-write-wins, even
/// if the later write contains an older snapshot or timestamp. Cross-instance
/// locking, revision checks, and conflict resolution are not required.
/// Callers serialize saves within an instance and acknowledge them only after
/// successful completion.
///
/// Reads skip malformed or unsupported records but report storage I/O errors.
/// The repository does not provide live synchronization or guarantee that
/// uncommitted changes survive abrupt termination.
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

/// Select Continue by recorded wall-clock save time, then by playthrough ID.
/// This is not a global commit sequence: clock changes and overlapping writes
/// can affect the ordering. No cross-instance timestamp coordination is needed.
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
