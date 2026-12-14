use std::{collections::VecDeque, error::Error, fmt, time::Duration};

use serde::{Deserialize, Serialize};

use super::{ClassicDefinition, ClassicRules, GameSession, Grid, PuzzleType, NUM_ROWS};
use crate::puzzles::PuzzleError;

#[derive(Debug)]
pub enum SessionSaveError {
    Json(serde_json::Error),
    UnsupportedPuzzleType(PuzzleType),
    InvalidGivens(PuzzleError),
    InvalidEntry { row: usize, col: usize, digit: u8 },
}

impl fmt::Display for SessionSaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(f, "Invalid save record: {error}"),
            Self::UnsupportedPuzzleType(puzzle_type) => {
                write!(f, "Saving {puzzle_type:?} sessions is unsupported")
            }
            Self::InvalidGivens(error) => write!(f, "Invalid saved givens: {error}"),
            Self::InvalidEntry { row, col, digit } => {
                write!(
                    f,
                    "Invalid saved entry {digit} at row {}, column {}",
                    row + 1,
                    col + 1
                )
            }
        }
    }
}

impl Error for SessionSaveError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            Self::InvalidGivens(error) => Some(error),
            _ => None,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "version")]
enum SaveRecord {
    #[serde(rename = "1")]
    V1 {
        #[serde(default)]
        playthrough_id: Option<[u8; 16]>,
        seed: String,
        elapsed: Duration,
        puzzle: SavedPuzzle,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "variant", rename_all = "snake_case")]
enum SavedPuzzle {
    Classic {
        givens: Grid<NUM_ROWS, NUM_ROWS>,
        entries: Grid<NUM_ROWS, NUM_ROWS>,
    },
}

#[derive(Serialize, Deserialize)]
pub(crate) struct ArchivedSession {
    archived_at_ms: u64,
    session: SaveRecord,
}

impl ArchivedSession {
    pub(crate) fn new(
        session: &GameSession,
        archived_at_ms: u64,
    ) -> Result<Self, SessionSaveError> {
        Ok(Self {
            archived_at_ms,
            session: session.save_record()?,
        })
    }

    pub(crate) fn playthrough_id(&self) -> Option<[u8; 16]> {
        let SaveRecord::V1 { playthrough_id, .. } = &self.session;
        *playthrough_id
    }

    pub(crate) fn pending_from_save_json(json: &str) -> VecDeque<Self> {
        serde_json::from_str::<PendingArchiveRecords>(json)
            .unwrap_or_default()
            .pending_archives
    }
}

#[derive(Serialize)]
struct ActiveSave<'a> {
    #[serde(flatten)]
    session: SaveRecord,
    #[serde(skip_serializing_if = "VecDeque::is_empty")]
    pending_archives: &'a VecDeque<ArchivedSession>,
}

#[derive(Default, Deserialize)]
struct PendingArchiveRecords {
    #[serde(default)]
    pending_archives: VecDeque<ArchivedSession>,
}

impl GameSession {
    /// Encodes a playable session as versioned JSON for storage.
    pub fn to_save_json(&self) -> Result<String, SessionSaveError> {
        self.to_save_json_with_pending_archives(&VecDeque::new())
    }

    pub(crate) fn to_save_json_with_pending_archives(
        &self,
        pending_archives: &VecDeque<ArchivedSession>,
    ) -> Result<String, SessionSaveError> {
        let save = ActiveSave {
            session: self.save_record()?,
            pending_archives,
        };
        serde_json::to_string(&save).map_err(SessionSaveError::Json)
    }

    fn save_record(&self) -> Result<SaveRecord, SessionSaveError> {
        let definition = self
            .definition()
            .ok_or(SessionSaveError::UnsupportedPuzzleType(self.puzzle_type()))?;
        Ok(SaveRecord::V1 {
            playthrough_id: Some(self.playthrough_id()),
            seed: self.seed().to_owned(),
            elapsed: self.elapsed(),
            puzzle: SavedPuzzle::Classic {
                givens: *definition.givens(),
                entries: *self.entries(),
            },
        })
    }

    /// Restores the saved givens and entries, keeping the seed for display and sharing.
    pub fn from_save_json(json: &str) -> Result<Self, SessionSaveError> {
        let SaveRecord::V1 {
            playthrough_id,
            seed,
            elapsed,
            puzzle,
        } = serde_json::from_str(json).map_err(SessionSaveError::Json)?;
        let SavedPuzzle::Classic { givens, entries } = puzzle;
        let classic = ClassicDefinition::new(givens, ClassicRules)
            .map_err(SessionSaveError::InvalidGivens)?;
        if classic.count_solutions_bounded(1) == 0 {
            return Err(SessionSaveError::InvalidGivens(PuzzleError::NoSolution));
        }
        let mut session = Self {
            // If a legacy save is reopened before its next autosave, reuse the same archive ID.
            playthrough_id: playthrough_id
                .unwrap_or_else(|| rand_seeder::Seeder::from(json).make_seed()),
            puzzle_type: PuzzleType::Classic,
            seed,
            classic: Some(classic),
            entries: Grid::default(),
            elapsed,
        };
        for (row, values) in entries.into_iter().enumerate() {
            for (col, value) in values.into_iter().enumerate() {
                let Some(digit) = value else { continue };
                if !session.set_entry(row, col, value) {
                    return Err(SessionSaveError::InvalidEntry { row, col, digit });
                }
            }
        }
        Ok(session)
    }
}

#[cfg(test)]
mod tests;
