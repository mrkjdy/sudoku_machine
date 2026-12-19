use std::time::Duration;
use web_time::{SystemTime, UNIX_EPOCH};

use crate::utility::bitset::BitSet16;

use super::{
    classic::{grid::NUM_ROWS, ClassicRules},
    CellValue, Grid, Puzzle, PuzzleType,
};

mod save;

pub(crate) use save::{PlaythroughRecord, SavedPlaythrough};

pub type ClassicDefinition = Puzzle<ClassicRules, NUM_ROWS>;
pub(crate) type PlaythroughId = [u8; 16];
pub(crate) type ClassicCandidates = [[BitSet16; NUM_ROWS]; NUM_ROWS];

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
    candidates: ClassicCandidates,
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
            candidates: ClassicCandidates::default(),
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

    pub(crate) fn candidates(&self) -> &ClassicCandidates {
        &self.candidates
    }

    pub fn value(&self, row: usize, col: usize) -> CellValue {
        let given = self.definition()?.givens().get(row)?.get(col)?;
        given.or(self.entries[row][col])
    }

    /// Applies an edit to a playable, editable cell. Conflicting entries are allowed.
    pub fn set_entry(&mut self, row: usize, col: usize, value: CellValue) -> bool {
        if !self.can_edit(row, col, value) {
            return false;
        }
        self.entries[row][col] = value;
        if value.is_some() {
            self.candidates[row][col] = BitSet16::default();
        }
        true
    }

    /// Clears the placed digit and all candidates from an editable cell.
    pub(crate) fn clear_cell(&mut self, row: usize, col: usize) -> bool {
        if !self.can_edit(row, col, None)
            || (self.entries[row][col].is_none() && self.candidates[row][col].is_empty())
        {
            return false;
        }
        self.entries[row][col] = None;
        self.candidates[row][col] = BitSet16::default();
        true
    }

    /// Clears a placed digit, then toggles a candidate mark.
    pub(crate) fn toggle_candidate(&mut self, row: usize, col: usize, digit: u8) -> bool {
        if !self.can_edit(row, col, Some(digit)) {
            return false;
        }
        self.entries[row][col] = None;
        let candidates = &mut self.candidates[row][col];
        if candidates.has(digit) {
            candidates.remove(digit);
        } else {
            candidates.insert(digit);
        }
        true
    }

    fn can_edit(&self, row: usize, col: usize, digit: CellValue) -> bool {
        self.definition().is_some_and(|definition| {
            definition.givens().get(row).and_then(|row| row.get(col)) == Some(&None)
                && digit.is_none_or(|digit| definition.digits().contains(&digit))
        })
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

    #[test]
    fn candidates_toggle_on_empty_editable_cells_and_clear_when_a_digit_is_placed() {
        let mut session = GameSession::from_seed(PuzzleType::Classic, "test".into());
        assert!(!session.toggle_candidate(0, 0, 5));
        assert!(!session.toggle_candidate(NUM_ROWS, 0, 5));
        assert!(!session.toggle_candidate(0, 1, 0));
        assert!(!session.toggle_candidate(0, 1, 10));
        assert!(session.toggle_candidate(0, 1, 2));
        assert!(session.toggle_candidate(0, 1, 9));
        assert!(session.toggle_candidate(0, 1, 2));
        assert_eq!(session.value(0, 1), None);
        assert_eq!(session.candidates()[0][1].iter().collect::<Vec<_>>(), [9]);
        assert!(session.set_entry(0, 1, None));
        assert!(session.candidates()[0][1].has(9));
        assert!(session.set_entry(0, 1, Some(6)));
        assert!(session.candidates()[0][1].is_empty());
        assert!(session.toggle_candidate(0, 1, 9));
        assert_eq!(session.value(0, 1), None);
        assert!(session.candidates()[0][1].has(9));
        assert!(session.set_entry(0, 1, Some(6)));
        assert!(session.clear_cell(0, 1));
        assert_eq!(session.value(0, 1), None);
        assert!(session.toggle_candidate(0, 1, 4));
        assert!(session.clear_cell(0, 1));
        assert!(session.candidates()[0][1].is_empty());
        assert!(!session.clear_cell(0, 1));
        assert!(!session.clear_cell(0, 0));
        assert!(!session.clear_cell(NUM_ROWS, 0));
    }
}
