use std::{error::Error, fmt, time::Duration};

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

impl GameSession {
    /// Encodes a playable session as versioned JSON for storage.
    pub fn to_save_json(&self) -> Result<String, SessionSaveError> {
        let definition = self
            .definition()
            .ok_or(SessionSaveError::UnsupportedPuzzleType(self.puzzle_type()))?;
        let record = SaveRecord::V1 {
            seed: self.seed().to_owned(),
            elapsed: self.elapsed(),
            puzzle: SavedPuzzle::Classic {
                givens: *definition.givens(),
                entries: *self.entries(),
            },
        };
        serde_json::to_string(&record).map_err(SessionSaveError::Json)
    }

    /// Restores the saved givens and entries, keeping the seed for display and sharing.
    pub fn from_save_json(json: &str) -> Result<Self, SessionSaveError> {
        let SaveRecord::V1 {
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
