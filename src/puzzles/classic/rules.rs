use crate::{
    puzzles::{CellIndex, PuzzleRules},
    utility::element_set::ElementSet,
};

use super::grid::ClassicGrid;

/// Row, column, and 3×3 box constraints for Classic Sudoku.
#[derive(Clone, Copy, Debug, Default)]
pub struct ClassicRules;

impl PuzzleRules<9> for ClassicRules {
    fn affected_cells(&self, cell: CellIndex) -> impl Iterator<Item = CellIndex> {
        ClassicGrid::neighbor_indices(cell)
    }

    fn restrict_candidates(
        &self,
        _cell: CellIndex,
        digit: u8,
        _peer: CellIndex,
        mut candidates: ElementSet,
    ) -> ElementSet {
        candidates.remove(digit);
        candidates
    }
}
