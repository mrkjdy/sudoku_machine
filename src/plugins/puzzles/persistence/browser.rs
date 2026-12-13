use bevy::prelude::Resource;
use web_sys::Storage;

const SAVE_KEY: &str = "sudoku-machine.active-game";
const HISTORY_KEY_PREFIX: &str = "sudoku-machine.history.";

#[derive(Resource)]
pub(super) struct SaveStorage;

impl SaveStorage {
    pub(super) fn new() -> Option<Self> {
        web_sys::window().map(|_| Self)
    }

    pub(super) fn load(&self) -> Option<String> {
        local_storage()?.get_item(SAVE_KEY).ok().flatten()
    }

    pub(super) fn save(&self, json: &str) {
        if let Some(storage) = local_storage() {
            let _ = storage.set_item(SAVE_KEY, json);
        }
    }

    pub(super) fn save_archive(&self, key: &str, json: &str) -> bool {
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
