use std::fmt::{self, Display};

use rand::{seq::SliceRandom, Rng};
use rand_seeder::{SipHasher, SipRng};

use crate::utility::element_set::ElementSet;

use super::{solver, CellIndex, Grid};

pub(super) const MAX_SIDE: usize = 16;

/// Pairwise constraints for an `N × N` board with digits 1 through `N`.
///
/// Cell indices are in row-major order. Every constraint must be reported from both
/// ends so a placement can narrow its peers regardless of solve order.
pub trait PuzzleRules<const N: usize> {
    /// Returns each peer of this cell once. Indices must be on the board and exclude
    /// the cell itself.
    fn affected_cells(&self, cell: CellIndex) -> impl Iterator<Item = CellIndex>;

    /// Returns the subset of a peer's candidates compatible with assigning `digit`
    /// to `cell`.
    fn restrict_candidates(
        &self,
        cell: CellIndex,
        digit: u8,
        peer: CellIndex,
        candidates: ElementSet,
    ) -> ElementSet;
}

/// Validated givens and their rules for a square Sudoku board.
#[derive(Clone, Debug)]
pub struct Puzzle<R, const N: usize> {
    givens: Grid<N, N>,
    rules: R,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PuzzleError {
    UnsupportedSize(usize),
    InvalidDigit { cell: CellIndex, digit: u8 },
    ConflictingGivens { cell: CellIndex, peer: CellIndex },
    NoSolution,
}

impl Display for PuzzleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::UnsupportedSize(size) => write!(f, "Unsupported board size {size}"),
            Self::InvalidDigit { cell, digit } => write!(f, "Invalid digit {digit} at cell {cell}"),
            Self::ConflictingGivens { cell, peer } => {
                write!(f, "Conflicting givens at cells {cell} and {peer}")
            }
            Self::NoSolution => write!(f, "The rules admit no complete board"),
        }
    }
}

impl std::error::Error for PuzzleError {}

impl<R: PuzzleRules<N>, const N: usize> Puzzle<R, N> {
    /// Checks the dimensions, digits, and the constraints between givens.
    pub fn new(givens: Grid<N, N>, rules: R) -> Result<Self, PuzzleError> {
        Self::check_size()?;
        let digits = ElementSet::from(1..=N as u8);
        for (index, &value) in givens.iter().flatten().enumerate() {
            let Some(digit) = value else { continue };
            if !(1..=N as u8).contains(&digit) {
                return Err(PuzzleError::InvalidDigit {
                    cell: index as CellIndex,
                    digit,
                });
            }
        }
        for (index, &value) in givens.iter().flatten().enumerate() {
            let Some(digit) = value else { continue };
            let cell = index as CellIndex;
            for peer in rules.affected_cells(cell) {
                let (row, col) = cell_position::<N>(peer);
                if let Some(other) = givens[row][col] {
                    if !rules
                        .restrict_candidates(cell, digit, peer, digits)
                        .has(other)
                    {
                        return Err(PuzzleError::ConflictingGivens { cell, peer });
                    }
                }
            }
        }
        Ok(Self::from_validated_givens(givens, rules))
    }

    /// Adapts an existing board whose givens have already been checked with these rules.
    pub(super) fn from_validated_givens(givens: Grid<N, N>, rules: R) -> Self {
        Self { givens, rules }
    }

    /// Generates a puzzle with exactly one solution from the given seed and rules.
    pub fn from_seed(seed: &str, rules: R) -> Result<Self, PuzzleError> {
        let mut rng: SipRng = SipHasher::from(seed).into_rng();
        let mut puzzle = Self::fill_from_rng(rules, &mut rng)?;
        puzzle.minimize_from_rng(&mut rng);
        Ok(puzzle)
    }

    /// Generates a complete board that satisfies the rules.
    pub fn fill_from_rng(rules: R, rng: &mut impl Rng) -> Result<Self, PuzzleError> {
        Self::check_size()?;
        let givens = solver::fill_from_rng(&rules, rng).ok_or(PuzzleError::NoSolution)?;
        Ok(Self::from_validated_givens(givens, rules))
    }

    /// Tries removing each given in a random order, retaining removals with one solution.
    pub fn minimize_from_rng(&mut self, rng: &mut impl Rng) {
        let mut filled: Vec<_> = self
            .givens
            .iter()
            .flatten()
            .enumerate()
            .filter_map(|(index, value)| value.map(|digit| (index as CellIndex, digit)))
            .collect();
        filled.shuffle(rng);

        for (cell, digit) in filled.into_iter().rev() {
            let (row, col) = cell_position::<N>(cell);
            self.givens[row][col] = None;
            if self.count_solutions_bounded(2) != 1 {
                self.givens[row][col] = Some(digit);
            }
        }
    }

    fn check_size() -> Result<(), PuzzleError> {
        if !(1..=MAX_SIDE).contains(&N) {
            return Err(PuzzleError::UnsupportedSize(N));
        }
        Ok(())
    }

    #[must_use]
    pub fn givens(&self) -> &Grid<N, N> {
        &self.givens
    }

    #[must_use]
    pub const fn side(&self) -> usize {
        N
    }

    pub fn digits(&self) -> std::ops::RangeInclusive<u8> {
        1..=N as u8
    }

    /// Returns the positions of the cells constrained by a placement at this position.
    pub fn peers(&self, row: usize, col: usize) -> impl Iterator<Item = (usize, usize)> + '_ {
        (row < N && col < N)
            .then(|| (row * N + col) as CellIndex)
            .into_iter()
            .flat_map(|cell| self.rules.affected_cells(cell))
            .map(cell_position::<N>)
    }

    /// Visits solutions until the visitor returns false or the search is exhausted.
    pub fn visit_solutions(&self, visit: impl FnMut(&Grid<N, N>) -> bool) {
        solver::visit_solutions(self.givens, &self.rules, visit);
    }

    /// Counts solutions up to `limit`.
    #[must_use]
    pub fn count_solutions_bounded(&self, limit: usize) -> usize {
        if limit == 0 {
            return 0;
        }
        let mut count = 0;
        self.visit_solutions(|_| {
            count += 1;
            count < limit
        });
        count
    }
}

pub(super) fn cell_position<const N: usize>(cell: CellIndex) -> (usize, usize) {
    let index = usize::from(cell);
    (index / N, index % N)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct ImpossibleRules;

    impl PuzzleRules<2> for ImpossibleRules {
        fn affected_cells(&self, cell: CellIndex) -> impl Iterator<Item = CellIndex> {
            [1, 0, 3, 2].get(usize::from(cell)).copied().into_iter()
        }

        fn restrict_candidates(
            &self,
            _cell: CellIndex,
            _digit: u8,
            _peer: CellIndex,
            _candidates: ElementSet,
        ) -> ElementSet {
            ElementSet::default()
        }
    }

    #[test]
    fn generation_reports_when_rules_have_no_solution() {
        assert_eq!(
            Puzzle::from_seed("impossible", ImpossibleRules).unwrap_err(),
            PuzzleError::NoSolution,
        );
    }

    #[derive(Debug)]
    struct ConsecutiveRun([CellIndex; 3]);

    impl PuzzleRules<16> for ConsecutiveRun {
        fn affected_cells(&self, cell: CellIndex) -> impl Iterator<Item = CellIndex> {
            self.0.windows(2).filter_map(move |pair| {
                if pair[0] == cell {
                    Some(pair[1])
                } else if pair[1] == cell {
                    Some(pair[0])
                } else {
                    None
                }
            })
        }

        fn restrict_candidates(
            &self,
            _cell: CellIndex,
            digit: u8,
            _peer: CellIndex,
            candidates: ElementSet,
        ) -> ElementSet {
            let consecutive = ElementSet::from((1u8..=16).filter(|d| d.abs_diff(digit) == 1));
            candidates.intersection(&consecutive)
        }
    }

    #[test]
    fn per_puzzle_edges_narrow_candidates_on_a_sixteen_cell_side() {
        let mut givens = [[Some(1); 16]; 16];
        givens[15][13] = Some(16);
        givens[15][14] = None;
        givens[15][15] = None;

        let puzzle = Puzzle::new(givens, ConsecutiveRun([253, 254, 255])).unwrap();
        let mut final_digits = Vec::new();
        puzzle.visit_solutions(|solution| {
            assert_eq!(solution[15][14], Some(15));
            final_digits.push(solution[15][15].unwrap());
            true
        });
        assert_eq!(final_digits, [14, 16]);

        givens[15][15] = Some(17);
        assert_eq!(
            Puzzle::new(givens, ConsecutiveRun([253, 254, 255])).unwrap_err(),
            PuzzleError::InvalidDigit {
                cell: 255,
                digit: 17
            },
        );
    }
}
