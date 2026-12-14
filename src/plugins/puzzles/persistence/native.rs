use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use bevy::prelude::{debug, Resource};
use directories::ProjectDirs;
use tempfile::NamedTempFile;

const SAVE_FILENAME: &str = "active-game.json";
const HISTORY_DIRECTORY: &str = "history";

#[derive(Resource)]
pub(super) struct SaveStorage {
    directory: PathBuf,
}

impl SaveStorage {
    pub(super) fn new() -> Option<Self> {
        #[cfg(feature = "native-test-ui")]
        if let Some(directory) = std::env::var_os("SUDOKU_MACHINE_TEST_SAVE_DIR") {
            return Some(Self {
                directory: directory.into(),
            });
        }
        let project = ProjectDirs::from("dev", "mrkjdy", env!("CARGO_PKG_NAME"))?;
        Some(Self {
            directory: project.data_local_dir().to_path_buf(),
        })
    }

    pub(super) fn load(&self) -> Option<String> {
        fs::read_to_string(self.directory.join(SAVE_FILENAME)).ok()
    }

    pub(super) fn save(&self, json: &str) -> bool {
        replace_save(&self.directory, SAVE_FILENAME, json)
    }

    pub(super) fn save_archive(&self, key: &str, json: &str) -> bool {
        replace_save(
            &self.directory.join(HISTORY_DIRECTORY),
            &format!("{key}.json"),
            json,
        )
    }
}

fn replace_save(directory: &Path, filename: &str, json: &str) -> bool {
    let destination = directory.join(filename);
    if let Err(error) = write_save(directory, &destination, json) {
        debug!("Could not write save {:?}: {error}", destination);
        return false;
    }
    true
}

fn write_save(directory: &Path, destination: &Path, json: &str) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    let mut staged = NamedTempFile::new_in(directory)?;
    staged.write_all(json.as_bytes())?;
    staged.as_file().sync_all()?;
    staged.persist(destination)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::{prelude::*, state::app::StatesPlugin};
    use serde_json::Value;

    use super::*;
    use crate::{
        plugins::{
            puzzles::{
                persistence::{install_storage, replace_active_game},
                ActiveGame,
            },
            screens::ScreenState,
        },
        puzzles::{GameSession, PuzzleType},
    };

    fn app_with_storage(directory: &Path) -> App {
        let mut app = App::new();
        app.add_plugins(StatesPlugin)
            .insert_state(ScreenState::Game);
        install_storage(
            &mut app,
            SaveStorage {
                directory: directory.into(),
            },
        );
        app
    }

    fn only_archived_session(history: &Path) -> GameSession {
        let [archive] = fs::read_dir(history)
            .unwrap()
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
        read_archived_session(&archive.unwrap().path())
    }

    fn read_archived_session(path: &Path) -> GameSession {
        let archive: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        GameSession::from_save_json(&archive["session"].to_string()).unwrap()
    }

    #[test]
    fn exit_saves_the_exact_elapsed_time() {
        let directory = tempfile::tempdir().unwrap();
        let mut app = app_with_storage(&directory.path().join("save"));
        app.insert_resource(ActiveGame(GameSession::from_seed(
            PuzzleType::Classic,
            "test".into(),
        )));
        app.update();

        let elapsed = Duration::from_millis(375);
        app.world_mut()
            .resource_mut::<ActiveGame>()
            .advance_time(elapsed);
        app.update();
        let record = app.world().resource::<SaveStorage>().load().unwrap();
        assert_eq!(
            GameSession::from_save_json(&record).unwrap().elapsed(),
            Duration::ZERO
        );

        app.world_mut().write_message(AppExit::Success);
        app.update();
        let record = app.world().resource::<SaveStorage>().load().unwrap();
        assert_eq!(
            GameSession::from_save_json(&record).unwrap().elapsed(),
            elapsed
        );
    }

    #[test]
    fn replacement_and_pending_history_survive_an_archive_failure_through_exit() {
        let directory = tempfile::tempdir().unwrap();
        let history = directory.path().join(HISTORY_DIRECTORY);
        fs::write(&history, "blocks creation of the history directory").unwrap();

        let mut app = app_with_storage(directory.path());
        let mut original = GameSession::from_seed(PuzzleType::Classic, "test".into());
        assert!(original.set_entry(0, 1, Some(6)));
        original.advance_time(Duration::from_millis(375));
        let original_id = original.playthrough_id();
        app.insert_resource(ActiveGame(original));
        app.update();

        let mut replacement = GameSession::from_seed(PuzzleType::Classic, "test".into());
        assert!(replacement.set_entry(0, 1, Some(7)));
        let replacement_id = replacement.playthrough_id();
        assert_ne!(original_id, replacement_id);
        replace_active_game(app.world_mut(), replacement);
        app.update();
        let replacement_elapsed = Duration::from_millis(750);
        app.world_mut()
            .resource_mut::<ActiveGame>()
            .advance_time(replacement_elapsed);

        app.world_mut().write_message(AppExit::Success);
        app.update();
        drop(app);

        let mut reopened = app_with_storage(directory.path());
        let active = reopened.world().resource::<ActiveGame>();
        assert_eq!(active.playthrough_id(), replacement_id);
        assert_eq!(active.entries()[0][1], Some(7));
        assert_eq!(active.elapsed(), replacement_elapsed);
        reopened.update();
        assert!(history.is_file());

        fs::remove_file(&history).unwrap();
        reopened.world_mut().write_message(AppExit::Success);
        reopened.update();

        let archived = only_archived_session(&history);
        assert_eq!(archived.playthrough_id(), original_id);
        assert_eq!(archived.entries()[0][1], Some(6));
        assert_eq!(archived.elapsed(), Duration::from_millis(375));

        let record = reopened.world().resource::<SaveStorage>().load().unwrap();
        let saved: Value = serde_json::from_str(&record).unwrap();
        assert!(saved.get("pending_archives").is_none());
        assert_eq!(
            GameSession::from_save_json(&record)
                .unwrap()
                .playthrough_id(),
            replacement_id
        );
    }

    #[test]
    fn history_waits_for_a_successful_replacement_save() {
        let directory = tempfile::tempdir().unwrap();
        let history = directory.path().join(HISTORY_DIRECTORY);
        fs::create_dir(&history).unwrap();

        let mut app = app_with_storage(directory.path());
        let original = GameSession::from_seed(PuzzleType::Classic, "test".into());
        let original_id = original.playthrough_id();
        app.insert_resource(ActiveGame(original));
        app.update();

        let active_save = directory.path().join(SAVE_FILENAME);
        let previous_save = directory.path().join("previous-active-game.json");
        fs::rename(&active_save, &previous_save).unwrap();
        fs::create_dir(&active_save).unwrap();

        let mut original = app.world_mut().resource_mut::<ActiveGame>();
        assert!(original.set_entry(0, 1, Some(6)));
        let original_elapsed = Duration::from_millis(375);
        original.advance_time(original_elapsed);
        let replacement = GameSession::from_seed(PuzzleType::Classic, "test".into());
        let replacement_id = replacement.playthrough_id();
        replace_active_game(app.world_mut(), replacement);
        app.update();
        assert_eq!(fs::read_dir(&history).unwrap().count(), 0);

        fs::remove_dir(&active_save).unwrap();
        fs::rename(previous_save, &active_save).unwrap();
        app.world_mut().write_message(AppExit::Success);
        app.update();
        drop(app);

        let mut reopened = app_with_storage(directory.path());
        assert_eq!(
            reopened.world().resource::<ActiveGame>().playthrough_id(),
            replacement_id
        );
        reopened.update();
        let archived = only_archived_session(&history);
        assert_eq!(archived.playthrough_id(), original_id);
        assert_eq!(archived.entries()[0][1], Some(6));
        assert_eq!(archived.elapsed(), original_elapsed);
    }

    #[test]
    fn identical_same_seed_playthroughs_get_separate_archives() {
        let directory = tempfile::tempdir().unwrap();
        let mut app = app_with_storage(directory.path());
        let mut playthrough_ids = Vec::new();
        for _ in 0..3 {
            let session = GameSession::from_seed(PuzzleType::Classic, "test".into());
            playthrough_ids.push(session.playthrough_id());
            replace_active_game(app.world_mut(), session);
            app.update();
        }

        let mut reopened = app_with_storage(directory.path());
        assert_eq!(
            reopened.world().resource::<ActiveGame>().playthrough_id(),
            playthrough_ids[2]
        );
        reopened.update();
        let mut archived_ids: Vec<_> = fs::read_dir(directory.path().join(HISTORY_DIRECTORY))
            .unwrap()
            .map(|entry| read_archived_session(&entry.unwrap().path()).playthrough_id())
            .collect();
        archived_ids.sort_unstable();
        playthrough_ids[..2].sort_unstable();
        assert_eq!(archived_ids, playthrough_ids[..2]);
    }
}
