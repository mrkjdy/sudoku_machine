use std::time::Duration;
use web_time::{SystemTime, UNIX_EPOCH};

use super::{
    classic::{grid::NUM_ROWS, ClassicRules},
    CellValue, Grid, Puzzle, PuzzleType,
};

mod save;

pub(crate) use save::{PlaythroughRecord, SavedPlaythrough};

pub type ClassicDefinition = Puzzle<ClassicRules, NUM_ROWS>;
pub(crate) type PlaythroughId = [u8; 16];

pub(crate) fn timestamp_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// The state of one playthrough, independent of the screen showing it.
pub struct GameSession {
    playthrough_id: PlaythroughId,
    created_at_ms: u64,
    last_played_at_ms: u64,
    puzzle_type: PuzzleType,
    seed: String,
    classic: Option<ClassicDefinition>,
    entries: Grid<NUM_ROWS, NUM_ROWS>,
    elapsed: Duration,
}

impl GameSession {
    pub fn from_seed(puzzle_type: PuzzleType, seed: String) -> Self {
        let classic = match puzzle_type {
            PuzzleType::Classic => Some(
                Puzzle::from_seed(&seed, ClassicRules)
                    .expect("Classic Sudoku rules admit a complete board"),
            ),
            #[cfg(debug_assertions)]
            PuzzleType::FullKropki | PuzzleType::Knight => None,
        };
        Self::new_attempt(puzzle_type, seed, classic)
    }

    pub(crate) fn retry(&self) -> Self {
        Self::new_attempt(self.puzzle_type, self.seed.clone(), self.classic.clone())
    }

    fn new_attempt(
        puzzle_type: PuzzleType,
        seed: String,
        classic: Option<ClassicDefinition>,
    ) -> Self {
        let created_at_ms = timestamp_ms();
        Self {
            playthrough_id: rand::random(),
            created_at_ms,
            last_played_at_ms: created_at_ms,
            puzzle_type,
            seed,
            classic,
            entries: Grid::default(),
            elapsed: Duration::ZERO,
        }
    }

    pub(crate) fn playthrough_id(&self) -> PlaythroughId {
        self.playthrough_id
    }

    pub(crate) fn created_at_ms(&self) -> u64 {
        self.created_at_ms
    }

    pub(crate) fn last_played_at_ms(&self) -> u64 {
        self.last_played_at_ms
    }

    pub fn puzzle_type(&self) -> PuzzleType {
        self.puzzle_type
    }

    pub fn seed(&self) -> &str {
        &self.seed
    }

    pub fn definition(&self) -> Option<&ClassicDefinition> {
        self.classic.as_ref()
    }

    pub fn entries(&self) -> &Grid<NUM_ROWS, NUM_ROWS> {
        &self.entries
    }

    pub fn value(&self, row: usize, col: usize) -> CellValue {
        let given = self.definition()?.givens().get(row)?.get(col)?;
        given.or(self.entries[row][col])
    }

    /// Applies an edit to a playable, editable cell. Conflicting entries are allowed.
    pub fn set_entry(&mut self, row: usize, col: usize, value: CellValue) -> bool {
        let Some(definition) = self.definition() else {
            return false;
        };
        let Some(given) = definition.givens().get(row).and_then(|row| row.get(col)) else {
            return false;
        };
        if given.is_some() || value.is_some_and(|digit| !definition.digits().contains(&digit)) {
            return false;
        }
        self.entries[row][col] = value;
        true
    }

    pub fn elapsed(&self) -> Duration {
        self.elapsed
    }

    pub fn advance_time(&mut self, delta: Duration) {
        let elapsed = self.elapsed.saturating_add(delta);
        if elapsed > self.elapsed {
            self.elapsed = elapsed;
            self.last_played_at_ms = timestamp_ms();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_and_elapsed_belong_to_one_playthrough() {
        let mut session = GameSession::from_seed(PuzzleType::Classic, "test".into());
        let givens = *session.definition().unwrap().givens();
        assert_eq!(givens[0][0], Some(5));
        assert_eq!(givens[0][1], None);
        assert!(!session.set_entry(0, 0, None));
        assert!(!session.set_entry(NUM_ROWS, 0, Some(5)));
        assert!(session.set_entry(0, 1, Some(5)));
        assert!(!session.set_entry(0, 1, Some(0)));
        session.advance_time(Duration::from_millis(1500));
        assert_eq!(session.value(0, 0), Some(5));
        assert_eq!(session.value(0, 1), Some(5));
        assert!(session.set_entry(0, 1, None));
        assert_eq!(session.value(0, 1), None);
        assert!(session.set_entry(0, 1, Some(6)));
        session.advance_time(Duration::from_millis(750));
        assert_eq!(session.definition().unwrap().givens(), &givens);
        assert_eq!(session.entries()[0][1], Some(6));
        assert_eq!(session.elapsed(), Duration::from_millis(2250));

        let replacement = GameSession::from_seed(PuzzleType::Classic, "test".into());
        assert_eq!(replacement.definition().unwrap().givens(), &givens);
        assert_eq!(replacement.value(0, 1), None);
        assert_eq!(replacement.elapsed(), Duration::ZERO);
    }
}
