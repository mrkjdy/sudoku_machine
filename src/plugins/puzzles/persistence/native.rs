use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use directories::ProjectDirs;
use tempfile::NamedTempFile;

use super::{decode, storage_key, PlaythroughRepository, RepositoryResult};
use crate::puzzles::{PlaythroughId, PlaythroughRecord, SavedPlaythrough};

const PLAYTHROUGHS_DIRECTORY: &str = "playthroughs";

#[derive(Clone)]
pub(in crate::plugins::puzzles::persistence) struct Repository {
    directory: Option<PathBuf>,
}

impl Repository {
    pub(in crate::plugins::puzzles::persistence) fn new() -> Self {
        #[cfg(feature = "native-test-ui")]
        if let Some(directory) = std::env::var_os("SUDOKU_MACHINE_TEST_SAVE_DIR") {
            return Self::at(Path::new(&directory));
        }
        Self {
            directory: ProjectDirs::from("dev", "mrkjdy", env!("CARGO_PKG_NAME"))
                .map(|project| project.data_local_dir().join(PLAYTHROUGHS_DIRECTORY)),
        }
    }

    #[cfg(any(test, feature = "native-test-ui"))]
    pub(in crate::plugins::puzzles::persistence) fn at(data_dir: &Path) -> Self {
        Self {
            directory: Some(data_dir.join(PLAYTHROUGHS_DIRECTORY)),
        }
    }

    fn directory(&self) -> RepositoryResult<&Path> {
        self.directory
            .as_deref()
            .ok_or_else(|| "Application data directory is unavailable".into())
    }
}

impl PlaythroughRepository for Repository {
    async fn save(&self, record: &PlaythroughRecord) -> RepositoryResult<()> {
        let directory = self.directory()?;
        let destination = directory.join(format!("{}.json", storage_key(record.id())));
        let json = serde_json::to_vec(record).map_err(|error| error.to_string())?;
        write_save(directory, &destination, &json)
            .map_err(|error| format!("{}: {error}", destination.display()))
    }

    async fn load(&self, id: PlaythroughId) -> RepositoryResult<Option<SavedPlaythrough>> {
        let key = storage_key(id);
        let path = self.directory()?.join(format!("{key}.json"));
        match fs::read(&path) {
            Ok(json) => Ok(decode(&key, &json)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(format!("{}: {error}", path.display())),
        }
    }

    async fn list(&self) -> RepositoryResult<Vec<SavedPlaythrough>> {
        let directory = self.directory()?;
        let files = match fs::read_dir(directory) {
            Ok(files) => files,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(format!("{}: {error}", directory.display())),
        };
        Ok(files
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                if path.extension()?.to_str()? != "json" {
                    return None;
                }
                let key = path.file_stem()?.to_str()?;
                decode(key, &fs::read(&path).ok()?)
            })
            .collect())
    }
}

fn write_save(directory: &Path, destination: &Path, json: &[u8]) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    let mut staged = NamedTempFile::new_in(directory)?;
    staged.write_all(json)?;
    staged.as_file().sync_all()?;
    staged.persist(destination)?;
    Ok(())
}

#[cfg(test)]
#[path = "native_tests.rs"]
mod tests;
