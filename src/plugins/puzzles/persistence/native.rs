use std::{
    fs::{self, File, OpenOptions, TryLockError},
    io::{self, Write},
    path::{Path, PathBuf},
};

use bevy::prelude::{debug, Resource};
use directories::ProjectDirs;
use tempfile::NamedTempFile;

use crate::puzzles::SavedPlaythrough;

const HISTORY_DIRECTORY: &str = "history";
const HISTORY_CLOCK: &str = ".history-clock";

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

    pub(super) fn load_playthroughs(&self) -> Vec<SavedPlaythrough> {
        let Ok(entries) = fs::read_dir(self.directory.join(HISTORY_DIRECTORY)) else {
            return Vec::new();
        };
        entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "json")
            })
            .filter_map(|path| fs::read(path).ok())
            .filter_map(|json| serde_json::from_slice(&json).ok())
            .collect()
    }

    pub(super) fn load_playthrough(&self, key: &str) -> Option<SavedPlaythrough> {
        let bytes = fs::read(
            self.directory
                .join(HISTORY_DIRECTORY)
                .join(format!("{key}.json")),
        )
        .ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    pub(super) fn read_clock(&self) -> Option<u64> {
        fs::read_to_string(self.directory.join(HISTORY_CLOCK))
            .ok()?
            .parse()
            .ok()
    }

    pub(super) fn reserve_timestamp(&self, timestamp: u64) -> bool {
        replace_save(&self.directory, HISTORY_CLOCK, &timestamp.to_string())
    }

    pub(super) fn with_write_lock(
        &self,
        exiting: bool,
        write: impl FnOnce(&Self, io::Result<bool>),
    ) {
        match self.try_write_lock(exiting) {
            Ok(Some(_lock)) => write(self, Ok(true)),
            Ok(None) => write(self, Ok(false)),
            Err(error) => write(self, Err(error)),
        }
    }

    fn try_write_lock(&self, exiting: bool) -> io::Result<Option<File>> {
        fs::create_dir_all(&self.directory)?;
        let lock = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.directory.join(".history.lock"))?;
        if exiting {
            lock.lock()?;
        } else {
            match lock.try_lock() {
                Ok(()) => {}
                Err(TryLockError::WouldBlock) => return Ok(None),
                Err(TryLockError::Error(error)) => return Err(error),
            }
        }
        Ok(Some(lock))
    }

    pub(super) fn save_playthrough(&self, key: &str, json: &str) -> bool {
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

    use bevy::{
        input::InputPlugin, input_focus::InputFocusPlugin, prelude::*, scene::ScenePlugin,
        state::app::StatesPlugin, text::TextPlugin, time::TimeUpdateStrategy,
        ui::InteractionDisabled, ui_widgets::Activate,
    };
    use serde_json::json;

    use super::*;
    use crate::{
        plugins::{
            keyboard_navigation::MenuTarget,
            puzzles::{
                persistence::{
                    continue_latest_game, install_storage, replace_active_game, write_playthrough,
                },
                ActiveGame,
            },
            screens::{screen_plugin, ScreenState},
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

    fn classic_playthrough() -> GameSession {
        GameSession::from_seed(PuzzleType::Classic, "test".into())
    }

    fn record_for(app: &App, id: [u8; 16]) -> SavedPlaythrough {
        app.world()
            .resource::<SaveStorage>()
            .load_playthroughs()
            .into_iter()
            .find(|record| record.playthrough_id() == id)
            .unwrap()
    }

    fn stored_records(directory: &Path) -> Vec<SavedPlaythrough> {
        SaveStorage {
            directory: directory.into(),
        }
        .load_playthroughs()
    }

    fn fail_replacement_save(app: &mut App, directory: &Path) {
        let history = directory.join(HISTORY_DIRECTORY);
        let backup = directory.join("saved-history");
        fs::rename(&history, &backup).unwrap();
        fs::write(&history, "blocks creation of the save directory").unwrap();
        replace_active_game(app.world_mut(), classic_playthrough());
        app.update();
        fs::remove_file(&history).unwrap();
        fs::rename(backup, history).unwrap();
    }

    #[test]
    fn exit_saves_the_exact_elapsed_time() {
        let directory = tempfile::tempdir().unwrap();
        let mut app = app_with_storage(directory.path());
        let session = classic_playthrough();
        let id = session.playthrough_id();
        replace_active_game(app.world_mut(), session);
        app.update();

        let elapsed = Duration::from_millis(375);
        app.world_mut()
            .resource_mut::<ActiveGame>()
            .advance_time(elapsed);
        app.update();
        assert_eq!(
            record_for(&app, id).restore().unwrap().elapsed(),
            Duration::ZERO
        );

        app.world_mut().write_message(AppExit::Success);
        app.update();
        assert_eq!(record_for(&app, id).restore().unwrap().elapsed(), elapsed);
    }

    #[test]
    fn starting_and_resuming_updates_the_latest_save_in_place() {
        let directory = tempfile::tempdir().unwrap();
        let mut app = app_with_storage(directory.path());
        let mut first = classic_playthrough();
        let first_id = first.playthrough_id();
        assert!(first.set_entry(0, 1, Some(6)));
        replace_active_game(app.world_mut(), first);
        app.update();
        let first_saved_at = record_for(&app, first_id).updated_at_ms();

        let second = classic_playthrough();
        let second_id = second.playthrough_id();
        replace_active_game(app.world_mut(), second);
        app.update();
        let second_saved_at = record_for(&app, second_id).updated_at_ms();
        assert!(first_saved_at < second_saved_at);
        drop(app);

        let mut reopened = app_with_storage(directory.path());
        assert_eq!(
            reopened.world().resource::<ActiveGame>().playthrough_id(),
            second_id
        );
        let first = record_for(&reopened, first_id).restore().unwrap();
        replace_active_game(reopened.world_mut(), first);
        reopened.update();
        assert!(second_saved_at < record_for(&reopened, first_id).updated_at_ms());
        drop(reopened);

        let restored = app_with_storage(directory.path());
        let active = restored.world().resource::<ActiveGame>();
        assert_eq!(active.playthrough_id(), first_id);
        assert_eq!(active.entries()[0][1], Some(6));
        assert_eq!(stored_records(directory.path()).len(), 2);
    }

    #[test]
    fn failed_replacement_write_preserves_the_latest_good_save() {
        let directory = tempfile::tempdir().unwrap();
        let mut app = app_with_storage(directory.path());
        let mut first = classic_playthrough();
        assert!(first.set_entry(0, 1, Some(6)));
        let first_id = first.playthrough_id();
        replace_active_game(app.world_mut(), first);
        app.update();

        let replacement = classic_playthrough();
        let replacement_id = replacement.playthrough_id();
        let blocked_path = directory
            .path()
            .join(HISTORY_DIRECTORY)
            .join(format!("{:032x}.json", u128::from_be_bytes(replacement_id)));
        fs::create_dir(&blocked_path).unwrap();
        replace_active_game(app.world_mut(), replacement);
        app.update();
        app.world_mut().write_message(AppExit::Success);
        app.update();

        let reopened = app_with_storage(directory.path());
        assert_eq!(
            reopened.world().resource::<ActiveGame>().playthrough_id(),
            first_id
        );
        assert_eq!(
            reopened.world().resource::<ActiveGame>().entries()[0][1],
            Some(6)
        );

        fs::remove_dir(blocked_path).unwrap();
        app.world_mut().write_message(AppExit::Success);
        app.update();
        let reopened = app_with_storage(directory.path());
        assert_eq!(
            reopened.world().resource::<ActiveGame>().playthrough_id(),
            replacement_id
        );
        assert_eq!(stored_records(directory.path()).len(), 2);
    }

    #[test]
    fn continue_skips_a_newer_save_with_invalid_progress() {
        let directory = tempfile::tempdir().unwrap();
        let storage = SaveStorage {
            directory: directory.path().into(),
        };
        let playable = classic_playthrough();
        let newer = classic_playthrough();
        let good = SavedPlaythrough::new(&playable, 1).unwrap();
        assert!(write_playthrough(&storage, &good));
        let key = format!("{:032x}", u128::from_be_bytes(newer.playthrough_id()));
        let mut invalid = serde_json::to_value(SavedPlaythrough::new(&newer, 2).unwrap()).unwrap();
        invalid["session"]["puzzle"]["entries"][0][0] = json!(9);
        assert!(storage.save_playthrough(&key, &invalid.to_string()));

        let app = app_with_storage(directory.path());
        assert_eq!(
            app.world().resource::<ActiveGame>().playthrough_id(),
            playable.playthrough_id()
        );
    }

    #[test]
    fn continue_picks_up_a_newer_save_from_another_instance() {
        let directory = tempfile::tempdir().unwrap();
        let mut app = app_with_storage(directory.path());
        let first = classic_playthrough();
        let first_id = first.playthrough_id();
        replace_active_game(app.world_mut(), first);
        app.update();

        let mut newer = classic_playthrough();
        let newer_id = newer.playthrough_id();
        assert!(newer.set_entry(0, 1, Some(7)));
        let first_saved_at = record_for(&app, first_id).updated_at_ms();
        let newer_record = SavedPlaythrough::new(&newer, first_saved_at + 1).unwrap();
        assert!(write_playthrough(
            app.world().resource::<SaveStorage>(),
            &newer_record
        ));

        continue_latest_game(app.world_mut());
        let active = app.world().resource::<ActiveGame>();
        assert_eq!(active.playthrough_id(), newer_id);
        assert_eq!(active.entries()[0][1], Some(7));
    }

    #[test]
    fn later_save_advances_past_another_instances_future_timestamp() {
        let directory = tempfile::tempdir().unwrap();
        let mut app = app_with_storage(directory.path());
        let storage = app.world().resource::<SaveStorage>();
        let future = u64::MAX / 2;
        let newer = SavedPlaythrough::new(&classic_playthrough(), future).unwrap();
        assert!(write_playthrough(storage, &newer));

        let mut invalid = serde_json::to_value(
            SavedPlaythrough::new(&classic_playthrough(), future + 2).unwrap(),
        )
        .unwrap();
        invalid["session"]["puzzle"]["entries"][0][0] = json!(9);
        assert!(storage.save_playthrough("invalid", &invalid.to_string()));

        let session = classic_playthrough();
        let id = session.playthrough_id();
        replace_active_game(app.world_mut(), session);
        app.update();

        assert_eq!(record_for(&app, id).updated_at_ms(), future + 1);
        assert_eq!(
            app_with_storage(directory.path())
                .world()
                .resource::<ActiveGame>()
                .playthrough_id(),
            id
        );
    }

    #[test]
    fn later_save_advances_past_an_uncommitted_timestamp_reservation() {
        let directory = tempfile::tempdir().unwrap();
        let mut app = app_with_storage(directory.path());
        let storage = app.world().resource::<SaveStorage>();
        let future = u64::MAX / 2;
        assert!(storage.reserve_timestamp(future));

        let session = classic_playthrough();
        let id = session.playthrough_id();
        replace_active_game(app.world_mut(), session);
        app.update();

        assert_eq!(record_for(&app, id).updated_at_ms(), future + 1);
        assert_eq!(
            app.world().resource::<SaveStorage>().read_clock(),
            Some(future + 1)
        );
        assert_eq!(stored_records(directory.path()).len(), 1);
    }

    #[test]
    fn save_waits_for_another_writer_and_retries_after_release() {
        let directory = tempfile::tempdir().unwrap();
        let mut app = app_with_storage(directory.path());
        let lock = app
            .world()
            .resource::<SaveStorage>()
            .try_write_lock(false)
            .unwrap()
            .unwrap();
        replace_active_game(app.world_mut(), classic_playthrough());
        app.update();
        assert!(stored_records(directory.path()).is_empty());

        drop(lock);
        app.update();
        assert_eq!(stored_records(directory.path()).len(), 1);
    }

    #[test]
    fn home_enables_continue_when_another_instance_writes_its_first_save() {
        let directory = tempfile::tempdir().unwrap();
        let mut home = App::new();
        home.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            ScenePlugin,
            StatesPlugin,
            InputPlugin,
            InputFocusPlugin,
            TextPlugin,
            screen_plugin,
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(1)));
        install_storage(
            &mut home,
            SaveStorage {
                directory: directory.path().into(),
            },
        );
        home.update();
        let world = home.world_mut();
        let button = world
            .query::<(Entity, &MenuTarget)>()
            .iter(world)
            .find_map(|(entity, target)| (*target == MenuTarget::Continue).then_some(entity))
            .unwrap();
        assert!(world.get::<InteractionDisabled>(button).is_some());

        let mut writer = app_with_storage(directory.path());
        let mut session = classic_playthrough();
        let id = session.playthrough_id();
        assert!(session.set_entry(0, 1, Some(7)));
        replace_active_game(writer.world_mut(), session);
        writer.update();
        home.update();

        let world = home.world_mut();
        assert!(world.get::<InteractionDisabled>(button).is_none());
        world.trigger(Activate { entity: button });
        world.flush();
        let active = world.resource::<ActiveGame>();
        assert_eq!(active.playthrough_id(), id);
        assert_eq!(active.entries()[0][1], Some(7));
        assert!(matches!(
            world.resource::<NextState<ScreenState>>(),
            NextState::Pending(ScreenState::Game)
        ));
    }

    #[test]
    fn continue_recovers_queued_progress_after_a_failed_replacement() {
        let directory = tempfile::tempdir().unwrap();
        let mut app = app_with_storage(directory.path());
        let session = classic_playthrough();
        let id = session.playthrough_id();
        replace_active_game(app.world_mut(), session);
        app.update();

        let elapsed = Duration::from_millis(375);
        let mut active = app.world_mut().resource_mut::<ActiveGame>();
        assert!(active.set_entry(0, 1, Some(6)));
        active.advance_time(elapsed);
        fail_replacement_save(&mut app, directory.path());

        continue_latest_game(app.world_mut());
        let active = app.world().resource::<ActiveGame>();
        assert_eq!(active.playthrough_id(), id);
        assert_eq!(active.entries()[0][1], Some(6));
        assert_eq!(active.elapsed(), elapsed);

        app.update();
        let restored = record_for(&app, id).restore().unwrap();
        assert_eq!(restored.entries()[0][1], Some(6));
        assert_eq!(restored.elapsed(), elapsed);
    }

    #[test]
    fn continue_uses_a_newer_durable_save_of_a_queued_playthrough() {
        let directory = tempfile::tempdir().unwrap();
        let mut app = app_with_storage(directory.path());
        let session = classic_playthrough();
        let id = session.playthrough_id();
        replace_active_game(app.world_mut(), session);
        app.update();
        let original = record_for(&app, id);
        assert!(app
            .world_mut()
            .resource_mut::<ActiveGame>()
            .set_entry(0, 1, Some(6)));
        fail_replacement_save(&mut app, directory.path());

        let mut external = original.restore().unwrap();
        assert!(external.set_entry(0, 1, Some(7)));
        let newer = SavedPlaythrough::new(&external, original.updated_at_ms() + 1).unwrap();
        assert!(write_playthrough(
            app.world().resource::<SaveStorage>(),
            &newer
        ));

        continue_latest_game(app.world_mut());
        app.update();
        assert_eq!(app.world().resource::<ActiveGame>().playthrough_id(), id);
        assert_eq!(
            record_for(&app, id).restore().unwrap().entries()[0][1],
            Some(7)
        );
    }

    #[test]
    fn retry_preserves_a_newer_durable_save_of_a_queued_playthrough() {
        let directory = tempfile::tempdir().unwrap();
        let mut app = app_with_storage(directory.path());
        let session = classic_playthrough();
        let id = session.playthrough_id();
        replace_active_game(app.world_mut(), session);
        app.update();
        let original = record_for(&app, id);
        assert!(app
            .world_mut()
            .resource_mut::<ActiveGame>()
            .set_entry(0, 1, Some(6)));
        fail_replacement_save(&mut app, directory.path());

        let mut external = original.restore().unwrap();
        assert!(external.set_entry(0, 1, Some(7)));
        let saved_at = original.updated_at_ms() + 1;
        let newer = SavedPlaythrough::new(&external, saved_at).unwrap();
        assert!(write_playthrough(
            app.world().resource::<SaveStorage>(),
            &newer
        ));

        app.world_mut().write_message(AppExit::Success);
        app.update();
        let record = record_for(&app, id);
        assert_eq!(record.updated_at_ms(), saved_at);
        assert_eq!(record.restore().unwrap().entries()[0][1], Some(7));
    }

    #[test]
    fn continue_saves_immediately_even_without_edits_or_timer_changes() {
        let directory = tempfile::tempdir().unwrap();
        let mut app = app_with_storage(directory.path());
        let session = classic_playthrough();
        let id = session.playthrough_id();
        replace_active_game(app.world_mut(), session);
        app.update();
        let first_saved_at = record_for(&app, id).updated_at_ms();
        drop(app);

        let mut reopened = app_with_storage(directory.path());
        continue_latest_game(reopened.world_mut());
        reopened.update();
        let reopened_saved_at = record_for(&reopened, id).updated_at_ms();
        assert!(reopened_saved_at > first_saved_at);

        continue_latest_game(reopened.world_mut());
        reopened.update();
        assert!(record_for(&reopened, id).updated_at_ms() > reopened_saved_at);
    }
}
