use indoc::indoc;

use crate::utility::element_set::ElementSet;

use super::{
    classic::{
        grid::{BOX_SIZE, NUM_COLS, NUM_ROWS},
        ClassicRules,
    },
    model::cell_position,
    CellIndex, PuzzleMeta, PuzzleRules,
};

/// Classic 9×9 rules with an additional constraint on knight moves.
#[derive(Clone, Copy, Debug, Default)]
pub struct KnightRules;

impl PuzzleRules<9> for KnightRules {
    fn affected_cells(&self, cell: CellIndex) -> impl Iterator<Item = CellIndex> {
        const MOVES: [(isize, isize); 8] = [
            (-2, -1),
            (-2, 1),
            (-1, -2),
            (-1, 2),
            (1, -2),
            (1, 2),
            (2, -1),
            (2, 1),
        ];
        let (row, col) = cell_position::<9>(cell);
        let knight_peers = MOVES.into_iter().filter_map(move |(dr, dc)| {
            let r = row.checked_add_signed(dr)?;
            let c = col.checked_add_signed(dc)?;
            let same_box = r / BOX_SIZE == row / BOX_SIZE && c / BOX_SIZE == col / BOX_SIZE;
            (r < NUM_ROWS && c < NUM_COLS && !same_box).then_some((r * NUM_COLS + c) as CellIndex)
        });
        ClassicRules.affected_cells(cell).chain(knight_peers)
    }

    fn restrict_candidates(
        &self,
        cell: CellIndex,
        digit: u8,
        peer: CellIndex,
        candidates: ElementSet,
    ) -> ElementSet {
        ClassicRules.restrict_candidates(cell, digit, peer, candidates)
    }
}

#[derive(Default)]
pub struct KnightPuzzle {}

impl PuzzleMeta for KnightPuzzle {
    fn title() -> &'static str {
        "Knight"
    }

    fn description() -> &'static str {
        indoc! {"
            Classic rules plus no identical numbers can be a knight’s move apart, like in chess.
        "}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::puzzles::{classic::grid::ClassicGrid, Puzzle, PuzzleError};

    #[test]
    fn generates_a_unique_knight_puzzle_from_a_fixed_seed() {
        let puzzle = Puzzle::from_seed("knight-test", KnightRules).unwrap();
        let repeated = Puzzle::from_seed("knight-test", KnightRules).unwrap();
        assert_eq!(puzzle.givens(), repeated.givens());
        assert!(puzzle.givens().iter().flatten().any(Option::is_none));

        let mut solution = None;
        puzzle.visit_solutions(|board| {
            assert!(solution.replace(*board).is_none());
            true
        });
        let solution = solution.unwrap();
        for (row, values) in solution.iter().enumerate() {
            for (col, &value) in values.iter().enumerate() {
                assert!(value.is_some());
                if let Some(digit) = puzzle.givens()[row][col] {
                    assert_eq!(value, Some(digit));
                }
                for (dr, dc) in [(1, -2), (1, 2), (2, -1), (2, 1)] {
                    if let Some(peer) = col
                        .checked_add_signed(dc)
                        .and_then(|c| solution.get(row + dr)?.get(c))
                    {
                        assert_ne!(&value, peer);
                    }
                }
            }
        }
        assert!(Puzzle::new(solution, ClassicRules).is_ok());
    }

    #[test]
    fn knight_rules_reject_a_conflict_allowed_by_classic() {
        let mut givens = [[None; 9]; 9];
        givens[0][1] = Some(5);
        givens[1][3] = Some(5);

        assert!(Puzzle::new(givens, ClassicRules).is_ok());
        assert_eq!(
            Puzzle::new(givens, KnightRules).unwrap_err(),
            PuzzleError::ConflictingGivens { cell: 1, peer: 12 },
        );
    }

    #[test]
    fn knight_rules_eliminate_a_classic_solution() {
        let grid = indoc! {"
            123456789
            456789123
            789123456
            234567891
            567891234
            891234567
            3.56789.2
            6789.23.5
            9.23.5678
        "}
        .parse::<ClassicGrid>()
        .unwrap();
        let classic = Puzzle::new(grid.0, ClassicRules).unwrap();
        let knight = Puzzle::new(grid.0, KnightRules).unwrap();
        assert_eq!(classic.count_solutions_bounded(3), 2);
        assert_eq!(knight.count_solutions_bounded(0), 0);

        let expected = std::array::from_fn(|row| {
            std::array::from_fn(|col| Some(((row * 3 + row / 3 + col) % 9 + 1) as u8))
        });
        let mut solutions = Vec::new();
        knight.visit_solutions(|board| {
            solutions.push(*board);
            true
        });
        assert_eq!(solutions, [expected]);
        assert_eq!(knight.givens(), &grid.0);
    }
}
