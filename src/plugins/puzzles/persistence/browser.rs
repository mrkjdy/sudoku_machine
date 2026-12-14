use std::io;

use bevy::prelude::Resource;
use wasm_bindgen::prelude::wasm_bindgen;
use web_sys::Storage;

use crate::puzzles::SavedPlaythrough;

const HISTORY_KEY_PREFIX: &str = "sudoku-machine.history.";

// Web Locks grants the lock asynchronously. Hold it for the next Bevy frame,
// with a timeout and visibility cleanup in case the frame doesn't run.
#[wasm_bindgen(inline_js = "
    let lockPending = false;
    let releaseLock;
    let lockFailed = false;

    export function try_save_lock() {
        // Use the durable clock alone on origins without Web Locks.
        if (!navigator.locks || releaseLock) return 1;
        if (lockFailed) {
            lockFailed = false;
            return -1;
        }
        if (!lockPending) {
            lockPending = true;
            navigator.locks.request('sudoku-machine.history', { ifAvailable: true }, lock => {
                if (!lock || document.hidden) return;
                return new Promise(resolve => {
                    const timer = setTimeout(release_save_lock, 250);
                    releaseLock = () => {
                        clearTimeout(timer);
                        releaseLock = undefined;
                        resolve();
                    };
                });
            }).catch(() => { lockFailed = true; }).finally(() => { lockPending = false; });
        }
        return 0;
    }

    export function release_save_lock() {
        releaseLock?.();
    }

    document.addEventListener('visibilitychange', () => {
        if (document.hidden) release_save_lock();
    });
")]
extern "C" {
    fn try_save_lock() -> i32;
    fn release_save_lock();
}

pub(super) struct WriteLock;

impl Drop for WriteLock {
    fn drop(&mut self) {
        release_save_lock();
    }
}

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

    pub(super) fn try_write_lock(&self, _exiting: bool) -> io::Result<Option<WriteLock>> {
        match try_save_lock() {
            0 => Ok(None),
            1 => Ok(Some(WriteLock)),
            _ => Err(io::Error::other("Web Locks request failed")),
        }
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

#[cfg(test)]
mod tests {
    use js_sys::Promise;
    use wasm_bindgen_futures::JsFuture;
    use wasm_bindgen_test::wasm_bindgen_test;

    use super::*;

    #[wasm_bindgen(inline_js = "
        export function next_task() {
            return new Promise(resolve => setTimeout(resolve, 0));
        }

        export function another_writer_can_lock(wait) {
            const options = wait ? { signal: AbortSignal.timeout(1000) } : { ifAvailable: true };
            return navigator.locks.request('sudoku-machine.history', options, Boolean);
        }
    ")]
    extern "C" {
        fn next_task() -> Promise;
        fn another_writer_can_lock(wait: bool) -> Promise;
    }

    #[wasm_bindgen_test]
    async fn write_lock_excludes_another_browser_writer_until_released() {
        let storage = SaveStorage::new().unwrap();
        assert!(storage.try_write_lock(false).unwrap().is_none());

        let mut lock = None;
        for _ in 0..50 {
            JsFuture::from(next_task()).await.unwrap();
            lock = storage.try_write_lock(false).unwrap();
            if lock.is_some() {
                break;
            }
        }
        let lock = lock.expect("Web Locks should grant the write lock");
        assert_eq!(
            JsFuture::from(another_writer_can_lock(false))
                .await
                .unwrap()
                .as_bool(),
            Some(false)
        );

        drop(lock);
        assert!(storage.try_write_lock(false).unwrap().is_none());
        assert_eq!(
            JsFuture::from(another_writer_can_lock(true))
                .await
                .unwrap()
                .as_bool(),
            Some(true)
        );
    }
}
