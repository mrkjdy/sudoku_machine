use std::io;

use bevy::prelude::*;
use wasm_bindgen::{closure::Closure, prelude::wasm_bindgen, JsCast, JsValue};
use web_sys::{Document, Event, Storage, Window};

use super::Persistence;
use crate::puzzles::SavedPlaythrough;

const HISTORY_KEY_PREFIX: &str = "sudoku-machine.history.";
const HISTORY_CLOCK_KEY: &str = "sudoku-machine.history-clock";

#[wasm_bindgen(inline_js = "
    export async function write_with_save_lock(write) {
        // Keep saves available on origins without Web Locks.
        if (!navigator.locks) {
            write(true);
            return;
        }
        let granted = false;
        try {
            await navigator.locks.request('sudoku-machine.history', () => {
                granted = true;
                write(true);
            });
        } catch (error) {
            if (granted) throw error;
            write(false);
        }
    }
")]
extern "C" {
    fn write_with_save_lock(write: &JsValue);
}

struct FlushHandler {
    window: Window,
    document: Document,
    callback: Closure<dyn FnMut(Event)>,
}

impl Drop for FlushHandler {
    fn drop(&mut self) {
        let callback = self.callback.as_ref().unchecked_ref();
        let _ = self
            .document
            .remove_event_listener_with_callback("visibilitychange", callback);
        let _ = self
            .window
            .remove_event_listener_with_callback("pagehide", callback);
    }
}

#[derive(Resource)]
pub(super) struct SaveStorage;

impl SaveStorage {
    pub(super) fn new() -> Option<Self> {
        web_sys::window().map(|_| Self)
    }

    pub(super) fn install_flush_handler(&self, app: &mut App, persistence: &Persistence) {
        let Some(window) = web_sys::window() else {
            return;
        };
        let Some(document) = window.document() else {
            return;
        };
        let visibility = document.clone();
        let persistence = persistence.clone();
        let callback = Closure::new(move |event: Event| {
            if event.type_() == "pagehide" || visibility.hidden() {
                persistence.save_when_ready(&SaveStorage, true);
            }
        });
        let listener = callback.as_ref().unchecked_ref();
        let visibility_registered =
            document.add_event_listener_with_callback("visibilitychange", listener);
        let pagehide_registered = window.add_event_listener_with_callback("pagehide", listener);
        if visibility_registered.is_err() || pagehide_registered.is_err() {
            warn!("Could not register browser save flush listeners");
        }
        app.insert_non_send(FlushHandler {
            window,
            document,
            callback,
        });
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

    pub(super) fn load_playthrough(&self, key: &str) -> Option<SavedPlaythrough> {
        let json = local_storage()?
            .get_item(&format!("{HISTORY_KEY_PREFIX}{key}"))
            .ok()??;
        serde_json::from_str(&json).ok()
    }

    pub(super) fn read_clock(&self) -> Option<u64> {
        local_storage()?
            .get_item(HISTORY_CLOCK_KEY)
            .ok()??
            .parse()
            .ok()
    }

    pub(super) fn reserve_timestamp(&self, timestamp: u64) -> bool {
        local_storage().is_some_and(|storage| {
            storage
                .set_item(HISTORY_CLOCK_KEY, &timestamp.to_string())
                .is_ok()
        })
    }

    pub(super) fn with_write_lock(
        &self,
        _exiting: bool,
        write: impl FnOnce(&Self, io::Result<bool>) + 'static,
    ) {
        let callback = Closure::once_into_js(move |granted: bool| {
            let result = if granted {
                Ok(true)
            } else {
                Err(io::Error::other("Web Locks request failed"))
            };
            write(&SaveStorage, result);
        });
        write_with_save_lock(&callback);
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
    use std::time::Duration;

    use bevy::state::app::StatesPlugin;
    use js_sys::{Function, Promise};
    use wasm_bindgen_futures::JsFuture;
    use wasm_bindgen_test::wasm_bindgen_test;

    use super::*;
    use crate::{
        plugins::{
            puzzles::persistence::{
                install_storage, playthrough_key, replace_active_game, ActiveGame,
            },
            screens::ScreenState,
        },
        puzzles::{GameSession, PuzzleType},
    };

    #[wasm_bindgen(inline_js = "
        export function hold_history_lock() {
            return new Promise(granted => {
                navigator.locks.request('sudoku-machine.history', () => new Promise(release => granted(release)));
            });
        }

        export function wait_for_history_writes() {
            return navigator.locks.request('sudoku-machine.history', () => {});
        }
    ")]
    extern "C" {
        fn hold_history_lock() -> Promise;
        fn wait_for_history_writes() -> Promise;
    }

    #[wasm_bindgen_test]
    async fn lock_grant_and_pagehide_save_without_another_frame() {
        let release = JsFuture::from(hold_history_lock())
            .await
            .unwrap()
            .dyn_into::<Function>()
            .unwrap();
        let mut app = App::new();
        app.add_plugins(StatesPlugin)
            .insert_state(ScreenState::Game);
        install_storage(&mut app, SaveStorage);
        let session = GameSession::from_seed(PuzzleType::Classic, "test".into());
        let key = playthrough_key(session.playthrough_id());
        replace_active_game(app.world_mut(), session);
        app.update();
        assert!(app
            .world_mut()
            .resource_mut::<ActiveGame>()
            .set_entry(0, 1, Some(7)));
        app.update();
        assert!(SaveStorage.load_playthrough(&key).is_none());

        release.call0(&JsValue::UNDEFINED).unwrap();
        JsFuture::from(wait_for_history_writes()).await.unwrap();
        let restored = SaveStorage
            .load_playthrough(&key)
            .unwrap()
            .restore()
            .unwrap();
        assert_eq!(restored.entries()[0][1], Some(7));
        assert_eq!(restored.elapsed(), Duration::ZERO);

        let elapsed = Duration::from_millis(375);
        app.world_mut()
            .resource_mut::<ActiveGame>()
            .advance_time(elapsed);
        app.update();
        web_sys::window()
            .unwrap()
            .dispatch_event(&Event::new("pagehide").unwrap())
            .unwrap();
        JsFuture::from(wait_for_history_writes()).await.unwrap();
        assert_eq!(
            SaveStorage
                .load_playthrough(&key)
                .unwrap()
                .restore()
                .unwrap()
                .elapsed(),
            elapsed
        );
        local_storage()
            .unwrap()
            .remove_item(&format!("{HISTORY_KEY_PREFIX}{key}"))
            .unwrap();
    }
}
