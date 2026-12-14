use bevy::prelude::Resource;
use web_sys::Storage;

use crate::puzzles::SavedPlaythrough;

const HISTORY_KEY_PREFIX: &str = "sudoku-machine.history.";

#[derive(Resource)]
pub(super) struct SaveStorage;

impl SaveStorage {
    pub(super) fn new() -> Option<Self> {
        web_sys::window().map(|_| Self)
    }

    pub(super) fn load_playthroughs(&self) -> Vec<SavedPlaythrough> {
        let Some(storage) = local_storage() else {
            return Vec::new();
        };
        (0..storage.length().unwrap_or_default())
            .filter_map(|index| storage.key(index).ok().flatten())
            .filter(|key| key.starts_with(HISTORY_KEY_PREFIX))
            .filter_map(|key| storage.get_item(&key).ok().flatten())
            .filter_map(|json| serde_json::from_str(&json).ok())
            .collect()
    }

    pub(super) fn save_playthrough(&self, key: &str, json: &str) -> bool {
        local_storage().is_some_and(|storage| {
            storage
                .set_item(&format!("{HISTORY_KEY_PREFIX}{key}"), json)
                .is_ok()
        })
    }
}

fn local_storage() -> Option<Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}
