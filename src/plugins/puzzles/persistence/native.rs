use std::{
    fs,
    io::{self, Write},
    path::PathBuf,
};

use bevy::prelude::{debug, Resource};
use directories::ProjectDirs;
use tempfile::NamedTempFile;

const SAVE_FILENAME: &str = "active-game.json";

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

    pub(super) fn save(&self, json: &str) {
        if let Err(error) = self.replace_save(json) {
            debug!(
                "Could not save the active puzzle in {:?}: {error}",
                self.directory
            );
        }
    }

    fn replace_save(&self, json: &str) -> io::Result<()> {
        fs::create_dir_all(&self.directory)?;
        let mut staged = NamedTempFile::new_in(&self.directory)?;
        staged.write_all(json.as_bytes())?;
        staged.as_file().sync_all()?;
        staged.persist(self.directory.join(SAVE_FILENAME))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::{app::OnAppExitSystems, prelude::*, state::app::StatesPlugin};

    use super::*;
    use crate::{
        plugins::{
            puzzles::{persistence::save_active_game, ActiveGame},
            screens::ScreenState,
        },
        puzzles::{GameSession, PuzzleType},
    };

    #[test]
    fn exit_saves_the_exact_elapsed_time() {
        let directory = tempfile::tempdir().unwrap();
        let mut app = App::new();
        app.add_plugins(StatesPlugin)
            .insert_state(ScreenState::Game)
            .insert_resource(SaveStorage {
                directory: directory.path().join("save"),
            })
            .insert_resource(ActiveGame(GameSession::from_seed(
                PuzzleType::Classic,
                "test".into(),
            )))
            .add_systems(Last, save_active_game.in_set(OnAppExitSystems));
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
}
