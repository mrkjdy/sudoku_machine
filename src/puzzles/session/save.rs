use std::{error::Error, fmt, time::Duration};

use serde::{Deserialize, Serialize};

use super::{ClassicDefinition, ClassicRules, GameSession, Grid, PuzzleType, NUM_ROWS};
use crate::puzzles::PuzzleError;

#[derive(Debug)]
pub(crate) enum SessionSaveError {
    UnsupportedPuzzleType(PuzzleType),
    InvalidGivens(PuzzleError),
    InvalidEntry { row: usize, col: usize, digit: u8 },
}

impl fmt::Display for SessionSaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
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
        playthrough_id: [u8; 16],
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
pub(crate) struct SavedPlaythrough {
    updated_at_ms: u64,
    session: SaveRecord,
}

impl SavedPlaythrough {
    pub(crate) fn new(session: &GameSession, updated_at_ms: u64) -> Result<Self, SessionSaveError> {
        let definition = session
            .definition()
            .ok_or(SessionSaveError::UnsupportedPuzzleType(
                session.puzzle_type(),
            ))?;
        Ok(Self {
            updated_at_ms,
            session: SaveRecord::V1 {
                playthrough_id: session.playthrough_id(),
                seed: session.seed().to_owned(),
                elapsed: session.elapsed(),
                puzzle: SavedPuzzle::Classic {
                    givens: *definition.givens(),
                    entries: *session.entries(),
                },
            },
        })
    }

    pub(crate) fn playthrough_id(&self) -> [u8; 16] {
        let SaveRecord::V1 { playthrough_id, .. } = &self.session;
        *playthrough_id
    }

    pub(crate) fn updated_at_ms(&self) -> u64 {
        self.updated_at_ms
    }

    /// Restores the saved givens and entries, keeping the seed for sharing.
    pub(crate) fn restore(&self) -> Result<GameSession, SessionSaveError> {
        let SaveRecord::V1 {
            playthrough_id,
            seed,
            elapsed,
            puzzle,
        } = &self.session;
        let SavedPuzzle::Classic { givens, entries } = puzzle;
        let classic = ClassicDefinition::new(*givens, ClassicRules)
            .map_err(SessionSaveError::InvalidGivens)?;
        if classic.count_solutions_bounded(1) == 0 {
            return Err(SessionSaveError::InvalidGivens(PuzzleError::NoSolution));
        }
        let mut session = GameSession {
            playthrough_id: *playthrough_id,
            puzzle_type: PuzzleType::Classic,
            seed: seed.clone(),
            classic: Some(classic),
            entries: Grid::default(),
            elapsed: *elapsed,
        };
        for (row, values) in entries.iter().enumerate() {
            for (col, &value) in values.iter().enumerate() {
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
