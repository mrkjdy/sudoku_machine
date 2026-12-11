use arrayvec::ArrayVec;
use indoc::indoc;
use rand::{
    seq::{IteratorRandom, SliceRandom},
    Rng, RngExt,
};
use rand_seeder::{SipHasher, SipRng};
use std::{
    fmt::{self, Display},
    str::FromStr,
};

use crate::{
    puzzles::{
        classic::grid::{ClassicGrid, ClassicGridParseError, NUM_COLS, NUM_ROWS},
        CellCoords, CellIndex, CellValue, PuzzleMeta,
    },
    utility::{element_set::ElementSet, priority_queue::ArrayPriorityQueue},
};

/// The total number of cells in a classic 9x9 Sudoku board.
const BOARD_SIZE: usize = 9 * 9;
/// The number of cells in a "group" (row, column, and box) without repeats.
const GROUP_SIZE: usize = 9 + 8 + 4;

#[derive(Clone, Debug, Default)]
pub struct ClassicPuzzle {
    grid: ClassicGrid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassicPuzzleError {
    MalformedGrid(ClassicGridParseError),
    InvalidCoordinates(CellCoords),
    InvalidDigit { row: u8, col: u8, digit: u8 },
    ConflictingDigit { row: u8, col: u8, digit: u8 },
}

impl Display for ClassicPuzzleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::MalformedGrid(error) => error.fmt(f),
            Self::InvalidCoordinates(coords) => write!(f, "Invalid cell coordinates {coords:?}"),
            Self::InvalidDigit { row, col, digit } => {
                write!(
                    f,
                    "Invalid digit {digit} at row {}, column {}",
                    usize::from(row) + 1,
                    usize::from(col) + 1
                )
            }
            Self::ConflictingDigit { row, col, digit } => {
                write!(
                    f,
                    "Conflicting digit {digit} at row {}, column {}",
                    usize::from(row) + 1,
                    usize::from(col) + 1
                )
            }
        }
    }
}

impl std::error::Error for ClassicPuzzleError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::MalformedGrid(error) => Some(error),
            _ => None,
        }
    }
}

/// Mutable candidate and backtracking state for one solve or generation.
#[derive(Clone)]
struct ClassicSearch {
    grid: ClassicGrid,
    /// The remaining numbers that need to be placed for each row
    row_sets: [ElementSet; 9],
    /// The remaining numbers that need to be placed for each column
    col_sets: [ElementSet; 9],
    /// The remaining numbers that need to be placed for each 3x3 box
    box_sets: [ElementSet; 9],
    /// A priority queue for getting the next cell with the fewest possibilities
    empty_cell_queue: ArrayPriorityQueue<ElementSet, BOARD_SIZE>,
}

impl PuzzleMeta for ClassicPuzzle {
    fn title() -> &'static str {
        "Classic"
    }

    fn description() -> &'static str {
        indoc! {"
            Fill a 9x9 grid so each row, column, and 3x3 box contains all digits 1-9 without \
            repetition.
        "}
    }
}

impl ClassicPuzzle {
    /// Creates a new, blank Classic Sudoku puzzle.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the current board.
    #[must_use]
    pub fn grid(&self) -> &ClassicGrid {
        &self.grid
    }

    /// Calculates and returns the "cell index" for some row and column indexes (0 to 8)
    fn get_cell_index((row, col): (u8, u8)) -> CellIndex {
        row * 9 + col
    }

    /// Calculates and returns the row and column indexes for some "cell index" (0 to 80)
    fn get_row_col(cell_index: CellIndex) -> (u8, u8) {
        (cell_index / 9, cell_index % 9)
    }

    /// Calculates and returns the box index for some "cell index" (0 to 80)
    fn get_box_index((row, col): (u8, u8)) -> u8 {
        (row / 3) * 3 + (col / 3)
    }

    /// Calculates and returns the row, column, and box indexes for some "cell index" (0 to 80)
    #[must_use]
    pub fn get_cell_coords(cell_index: CellIndex) -> CellCoords {
        let (row, col) = Self::get_row_col(cell_index);
        let box_index = Self::get_box_index((row, col));
        (row, col, box_index)
    }

    /// Sets or replaces a given. Invalid coordinates, digits, and conflicts leave the board unchanged.
    pub fn set(&mut self, coords: CellCoords, digit: u8) -> Result<(), ClassicPuzzleError> {
        Self::check_coords(coords)?;
        let (row, col, _) = coords;
        if !(1..=9).contains(&digit) {
            return Err(ClassicPuzzleError::InvalidDigit { row, col, digit });
        }
        if self
            .grid
            .iter_neighbors(row as usize, col as usize)
            .any(|(_, value)| *value == Some(digit))
        {
            return Err(ClassicPuzzleError::ConflictingDigit { row, col, digit });
        }
        self.grid.set((row, col), Some(digit));
        Ok(())
    }

    /// Clears a given. Invalid coordinates leave the board unchanged.
    pub fn delete(&mut self, coords: CellCoords) -> Result<(), ClassicPuzzleError> {
        Self::check_coords(coords)?;
        self.grid.set((coords.0, coords.1), None);
        Ok(())
    }

    fn check_coords(coords: CellCoords) -> Result<(), ClassicPuzzleError> {
        let (row, col, box_index) = coords;
        if row as usize >= NUM_ROWS
            || col as usize >= NUM_COLS
            || box_index != Self::get_box_index((row, col))
        {
            return Err(ClassicPuzzleError::InvalidCoordinates(coords));
        }
        Ok(())
    }
}

impl ClassicSearch {
    fn blank() -> Self {
        Self {
            grid: ClassicGrid::default(),
            row_sets: std::array::from_fn(|_| ElementSet::CLASSIC),
            col_sets: std::array::from_fn(|_| ElementSet::CLASSIC),
            box_sets: std::array::from_fn(|_| ElementSet::CLASSIC),
            empty_cell_queue: ArrayPriorityQueue::from_iter_unsafe(
                (0..BOARD_SIZE).map(|k| (k, ElementSet::CLASSIC)),
            ),
        }
    }

    fn from_grid(grid: ClassicGrid) -> Self {
        let mut search = Self {
            grid,
            row_sets: [ElementSet::CLASSIC; NUM_ROWS],
            col_sets: [ElementSet::CLASSIC; NUM_COLS],
            box_sets: [ElementSet::CLASSIC; NUM_ROWS],
            empty_cell_queue: ArrayPriorityQueue::new(),
        };

        for (index, &value) in grid.iter_all().enumerate() {
            if let Some(digit) = value {
                let (row, col, box_index) = ClassicPuzzle::get_cell_coords(index as CellIndex);
                search.row_sets[row as usize].remove(digit);
                search.col_sets[col as usize].remove(digit);
                search.box_sets[box_index as usize].remove(digit);
            }
        }

        search.empty_cell_queue.init_map_none(BOARD_SIZE);
        for (index, value) in grid.iter_all().enumerate() {
            if value.is_none() {
                let coords = ClassicPuzzle::get_cell_coords(index as CellIndex);
                let candidates = search.get_element_set(coords);
                search.empty_cell_queue.insert_unsafe((index, candidates));
            }
        }
        search
    }

    /// Sets a cell in the grid and removes the value from the corresponding sets
    fn set(&mut self, (row, col, box_index): CellCoords, val: u8) {
        debug_assert_eq!(box_index, ClassicPuzzle::get_box_index((row, col)));
        // Update the sets
        self.row_sets[row as usize].remove(val);
        self.col_sets[col as usize].remove(val);
        self.box_sets[box_index as usize].remove(val);
        // Set the value in the grid
        self.grid.set((row, col), Some(val));
    }

    /// Clears a cell in the grid and adds the value to the corresponding sets
    fn delete(&mut self, (row, col, box_index): CellCoords) {
        debug_assert_eq!(box_index, ClassicPuzzle::get_box_index((row, col)));
        // Get the current value
        if let Some(value) = self.grid.get_by_row_col((row, col)) {
            // Update the sets
            self.row_sets[row as usize].insert(value);
            self.col_sets[col as usize].insert(value);
            self.box_sets[box_index as usize].insert(value);
            // Clear the value in the grid
            self.grid.set((row, col), None);
        }
    }

    /// Gets the "element set" for a given cell. An "element set" is a set of all possible values
    /// that can be placed in a cell, based on the empty cells in the "group" (row, column, or box).
    fn get_element_set(&self, (row, col, box_index): CellCoords) -> ElementSet {
        self.row_sets[row as usize]
            .intersection(&self.col_sets[col as usize])
            .intersection(&self.box_sets[box_index as usize])
    }

    // Collect empty neighbors in the same row, column, and box as the given coordinates
    fn collect_empty_neighbors_for(&self, coords: CellCoords) -> ArrayVec<CellIndex, GROUP_SIZE> {
        let (cell_row, cell_col, cell_box) = coords;
        let mut out: ArrayVec<CellIndex, GROUP_SIZE> = ArrayVec::new();

        // Collect empty neighbors in the same row
        for col in 0..9 {
            if self.grid.get_by_row_col((cell_row, col)).is_none() {
                out.push(ClassicPuzzle::get_cell_index((cell_row, col)));
            }
        }

        // Collect empty neighbors in the same column
        for row in 0..9 {
            if row != cell_row && self.grid.get_by_row_col((row, cell_col)).is_none() {
                out.push(ClassicPuzzle::get_cell_index((row, cell_col)));
            }
        }

        // Collect empty neighbors in the same box
        let tl_box_row = (cell_box / 3) * 3;
        let tl_box_col = (cell_box % 3) * 3;
        for off in 0..9u8 {
            let row = tl_box_row + (off / 3);
            let col = tl_box_col + (off % 3);
            if row != cell_row && col != cell_col && self.grid.get_by_row_col((row, col)).is_none()
            {
                out.push(ClassicPuzzle::get_cell_index((row, col)));
            }
        }
        out
    }

    /// Applies `num` to `coords`' neighbors:
    /// - Returns true if an immediate dead-end is detected (some neighbor becomes empty).
    /// - Otherwise, applies updates to neighbors that actually lose `num` and records undo entries.
    fn propagate_choice(
        &mut self,
        coords: CellCoords,
        val: u8,
        undo: &mut ArrayVec<(CellIndex, ElementSet), GROUP_SIZE>,
    ) -> bool {
        // Collect neighbors once
        let neighbors = self.collect_empty_neighbors_for(coords);
        let current_index = ClassicPuzzle::get_cell_index((coords.0, coords.1));

        // First pass (single pass actually): detect immediate contradiction and gather updates
        let mut to_update: ArrayVec<(CellIndex, ElementSet), GROUP_SIZE> = ArrayVec::new();

        // Attempt the value from the neighbor's possibilities
        for &ci in &neighbors {
            // Skip the current cell
            if ci == current_index {
                continue;
            }

            // Get the previous set of possible values for the empty neighbor
            let &old_set = self
                .empty_cell_queue
                .get_priority_unsafe(ci as usize)
                .unwrap();

            // Skip if the value is already excluded from the neighbor's possibilities
            if !old_set.has(val) {
                continue;
            }

            // If this neighbor only had `num`, removing it would make it empty => dead end
            if old_set.len() == 1 {
                return true;
            }

            // Otherwise, we plan to remove `num` and record the value for undo
            to_update.push((ci, old_set));
        }

        // Safe to apply updates now. Record undo entries and update the queue.
        undo.clear();
        for &(ci, old_set) in &to_update {
            let mut new_set = old_set;
            new_set.remove(val);
            undo.push((ci, old_set));
            self.empty_cell_queue.insert_unsafe((ci as usize, new_set));
        }

        // Return false to indicate that the a dead end was not found
        false
    }

    /// Fills the board with random values, ensuring that each row, column, and box contains all
    /// numbers from 1 to 9.
    fn fill_from_rng<T: Rng>(&mut self, mut rng: &mut T) {
        #[derive(Clone)]
        struct GenFrame {
            cell_index: CellIndex,
            possibilities: ElementSet, // remaining values for this cell (untried)
            undo: ArrayVec<(CellIndex, ElementSet), GROUP_SIZE>, // (neighbor_index, old_set) for changed neighbors
        }

        // List of cells used to initialize unfilled cell heap
        let mut all_cell_indexes: ArrayVec<CellIndex, BOARD_SIZE> = ArrayVec::new();
        for i in 0..BOARD_SIZE {
            all_cell_indexes.push(i as u8);
        }

        // Shuffle the cells so that they are randomly ordered
        all_cell_indexes.shuffle(&mut rng);

        // Initialize a priority queue to get the next cell with the fewest possibilities
        self.empty_cell_queue
            .fill_from_iter_unsafe(all_cell_indexes.iter().map(|&cell_index| {
                (
                    cell_index as usize,
                    ElementSet::from(1..=9), // Represents all possible values for the cell
                )
            }));

        // Stack of cells that have already been filled (with their remaining possibilities and undo)
        let mut stack: ArrayVec<GenFrame, BOARD_SIZE> = ArrayVec::new();

        // Fill the board
        while let Some(cell) = self.empty_cell_queue.pop() {
            let (current_cell_index, mut current_possibilities) = (cell.0 as u8, cell.1);
            let current_cell_coords = ClassicPuzzle::get_cell_coords(current_cell_index);

            // Try choosing a random possibility
            if let Some(num) = current_possibilities.iter().choose(&mut rng) {
                // Remove this number from the set of unattempted possibilities for this index
                current_possibilities.remove(num);

                // Place the number in the cell
                self.set(current_cell_coords, num);

                // Update the possibilities left in the heap for each of the empty cells neighboring
                // the current cell, recording undo info only for neighbors that change.
                let mut undo: ArrayVec<(CellIndex, ElementSet), GROUP_SIZE> = ArrayVec::new();
                let dead_end = self.propagate_choice(current_cell_coords, num, &mut undo);

                if dead_end {
                    // No neighbor updates were applied; just revert the cell and try next number
                    self.delete(current_cell_coords);
                    // IMPORTANT: reinsert the current (now-empty) cell with its remaining possibilities
                    self.empty_cell_queue
                        .insert_unsafe((current_cell_index as usize, current_possibilities));
                    continue;
                }

                // Push this decision frame onto the stack
                stack.push(GenFrame {
                    cell_index: current_cell_index,
                    possibilities: current_possibilities,
                    undo,
                });
            } else {
                // Dead-end for the current cell; backtrack to the last filled cell (if any)
                let GenFrame {
                    cell_index: previous_cell,
                    possibilities: previous_cell_possibilities,
                    undo,
                } = stack.pop().unwrap();

                let previous_cell_coords = ClassicPuzzle::get_cell_coords(previous_cell);

                // Remove the filled number from the board first so restored sets are valid
                self.delete(previous_cell_coords);

                // Restore the possibilities for the neighbors we changed when we set the previous cell
                for &(ci, old_set) in undo.iter().rev() {
                    self.empty_cell_queue.insert_unsafe((ci as usize, old_set));
                }

                // Reset the possibilities for the current cell (it stays empty)
                let current_cell_possibilities = self.get_element_set(current_cell_coords);
                self.empty_cell_queue
                    .insert_unsafe((current_cell_index as usize, current_cell_possibilities));

                // Add the last filled cell back to the queue so that a different possibility can be tried
                self.empty_cell_queue
                    .insert_unsafe((previous_cell as usize, previous_cell_possibilities));
            }
        }
    }

    /// Returns the candidate values for `coords` ordered by LCV (least-constraining first).
    /// The current cell is skipped. Neighbor sets are prefetched once. Short circuits when there
    /// are 2 or fewer candidates.
    fn order_values_lcv(&self, coords: CellCoords, candidates: ElementSet) -> ArrayVec<u8, 9> {
        // Fast path: tiny domains don't benefit from LCV sorting
        if candidates.len() <= 2 {
            let mut out: ArrayVec<u8, 9> = ArrayVec::new();
            for v in &candidates {
                out.push(v);
            }
            // Deterministic order
            out.sort_unstable();
            return out;
        }

        // Collect the empty neighbors once and prefetch their ElementSets
        let neighbors = self.collect_empty_neighbors_for(coords);
        let current_index = ClassicPuzzle::get_cell_index((coords.0, coords.1));

        let mut neigh_sets: ArrayVec<ElementSet, GROUP_SIZE> = ArrayVec::new();
        let mut neigh_idx: ArrayVec<CellIndex, GROUP_SIZE> = ArrayVec::new();

        for &ci in &neighbors {
            if ci == current_index {
                continue; // popped MRV cell isn't in the queue
            }
            if let Some(es) = self.empty_cell_queue.get_priority_unsafe(ci as usize) {
                neigh_idx.push(ci);
                neigh_sets.push(*es);
            }
        }

        // Score each candidate by how many neighbors would lose this value
        let mut scored: ArrayVec<(u8, u8), 9> = ArrayVec::new();
        for val in &candidates {
            let mut score: u8 = 0;
            for es in &neigh_sets {
                if es.has(val) {
                    score += 1;
                }
            }
            scored.push((val, score));
        }

        // Least-constraining first; tie-breaker by value for determinism
        scored.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));

        let mut out: ArrayVec<u8, 9> = ArrayVec::new();
        for (v, _) in scored {
            out.push(v);
        }
        out
    }

    /// Visit all solutions recursively. Stops when the passed function returns false or all
    /// solutions have been visited.
    fn visit_solutions_recursive<F>(mut self, mut visit: F)
    where
        F: FnMut(&ClassicGrid) -> bool,
    {
        fn dfs<F>(puzzle: &mut ClassicSearch, visit: &mut F) -> bool
        where
            F: FnMut(&ClassicGrid) -> bool,
        {
            // If solved, yield the solution and decide whether to continue
            if puzzle.empty_cell_queue.is_empty() {
                return visit(&puzzle.grid);
            }

            // Choose MRV cell
            let (cell_index, cell_possibilities) = puzzle.empty_cell_queue.pop().unwrap();
            let cell_coords = ClassicPuzzle::get_cell_coords(cell_index as u8);

            // Undo log for changed neighbors
            let mut undo: ArrayVec<(CellIndex, ElementSet), GROUP_SIZE> = ArrayVec::new();

            // LCV ordering for this MRV cell
            let ordered_vals = puzzle.order_values_lcv(cell_coords, cell_possibilities);

            // Try each value in LCV order
            for &num in &ordered_vals {
                // Set current cell
                puzzle.set(cell_coords, num);

                // Apply choice to neighbors (or detect contradiction early)
                let dead_end = puzzle.propagate_choice(cell_coords, num, &mut undo);

                let mut keep_going = true;
                if !dead_end {
                    // Recurse or yield
                    if puzzle.empty_cell_queue.is_empty() {
                        keep_going = visit(&puzzle.grid);
                    } else {
                        keep_going = dfs(puzzle, visit);
                    }

                    // Backtrack if necessary
                    for &(ci, old_set) in undo.iter().rev() {
                        puzzle
                            .empty_cell_queue
                            .insert_unsafe((ci as usize, old_set));
                    }
                }

                // Restore state and continue/stop
                puzzle.delete(cell_coords);

                if !keep_going {
                    // Reinset current cell before unwinding
                    let es = puzzle.get_element_set(cell_coords);
                    puzzle.empty_cell_queue.insert_unsafe((cell_index, es));
                    return false;
                }
            }

            // Reinsert the MRV cell (recomputed) on the way back up
            let es = puzzle.get_element_set(cell_coords);
            puzzle.empty_cell_queue.insert_unsafe((cell_index, es));
            true
        }

        dfs(&mut self, &mut visit);
    }

    /// Visit solutions iteratively. Stops when the passed function returns false or when all
    /// solutions have been visited.
    fn visit_solutions_iterative<F>(mut self, mut visit: F)
    where
        F: FnMut(&ClassicGrid) -> bool,
    {
        #[derive(Clone)]
        struct Frame {
            cell_index: CellIndex,
            order: ArrayVec<u8, 9>, // LCV-order values to try
            next_ix: u8,            // next index into `order` to try
            chosen: CellValue,      // currently chosen value (if any)
            undo: ArrayVec<(CellIndex, ElementSet), GROUP_SIZE>,
        }

        // Already solved
        if self.empty_cell_queue.is_empty() {
            let _ = visit(&self.grid);
            return;
        }

        // Initialize the stack with MRV cell
        let (first_index, first_poss) = self.empty_cell_queue.pop().unwrap();
        let first_cell_coords = ClassicPuzzle::get_cell_coords(first_index as u8);
        let mut stack: ArrayVec<Frame, BOARD_SIZE> = ArrayVec::new();
        stack.push(Frame {
            cell_index: first_index as u8,
            order: self.order_values_lcv(first_cell_coords, first_poss),
            next_ix: 0,
            chosen: None,
            undo: ArrayVec::new(),
        });

        // Main loop
        'outer: while let Some(frame) = stack.last_mut() {
            let coords = ClassicPuzzle::get_cell_coords(frame.cell_index);

            // If we had chosen a value previously at this depth, revert now
            if frame.chosen.is_some() {
                for &(ci, old_set) in frame.undo.iter().rev() {
                    self.empty_cell_queue.insert_unsafe((ci as usize, old_set));
                }
                frame.undo.clear();
                self.delete(coords);
                frame.chosen = None;
            }

            // Try next possibility at this depth
            if (frame.next_ix as usize) < frame.order.len() {
                let num = frame.order[frame.next_ix as usize];
                frame.next_ix += 1;

                self.set(coords, num);
                frame.undo.clear();

                // Apply choice to neighbors (or detect contradiction early)
                let dead_end = self.propagate_choice(coords, num, &mut frame.undo);

                // Propagate choice and check for dead end, undoing if necessary
                if dead_end {
                    // No updates were applied, so nothing to restore
                    self.delete(coords);
                    continue;
                }

                // Record chosen value
                frame.chosen = Some(num);

                // Found a solution: yield and optionally stop
                if self.empty_cell_queue.is_empty() {
                    if !visit(&self.grid) {
                        break 'outer;
                    }
                    // leave state; loop will revert on next iteration
                    continue;
                }

                // Go deeper with next MRV
                let (next_index, next_poss) = self.empty_cell_queue.pop().unwrap();
                let next_coords = ClassicPuzzle::get_cell_coords(next_index as u8);
                stack.push(Frame {
                    cell_index: next_index as u8,
                    order: self.order_values_lcv(next_coords, next_poss),
                    next_ix: 0,
                    chosen: None,
                    undo: ArrayVec::new(),
                });
            } else {
                // Exhausted this cell: reinsert it and backtrack
                let es = self.get_element_set(coords);
                self.empty_cell_queue
                    .insert_unsafe((frame.cell_index as usize, es));
                stack.pop();
            }
        }
    }

    /// Checks if the puzzle has exactly one solution.
    fn is_well_posed(&self) -> bool {
        let mut count = 0;
        self.clone().visit_solutions_recursive(|_| {
            count += 1;
            count < 2
        });
        count == 1
    }

    /// Clears cells from the puzzle until it has exactly one solution.
    fn minimize_from_rng<T: Rng>(&mut self, mut rng: &mut T) {
        // Create a list of pairs (cell index, value) for all filled cells in the grid
        let mut unattempted_filled_cell_pairs = filled_cell_pairs(&self.grid);

        // Shuffle the cells
        unattempted_filled_cell_pairs.shuffle(&mut rng);

        // Loop until there are no cells left to attempt
        while let Some((current_cell_index, cell_value)) = unattempted_filled_cell_pairs.pop() {
            let cell_coords = ClassicPuzzle::get_cell_coords(current_cell_index);

            // Try to remove the value from this cell
            self.delete(cell_coords);

            // Make a clone of the cell queue to reset it later. It's efficient to just clone the
            // queue if it needs to be reset because it also keeps track of the neighbors in the
            // same group.
            let original_empty_cell_queue = self.empty_cell_queue.clone();

            // Add this cell to the empty cell queue and update the possibilities for all of the
            // empty cells in its group.
            let buf = self.collect_empty_neighbors_for(cell_coords);
            for ci in &buf {
                let coords = ClassicPuzzle::get_cell_coords(*ci);
                let es = self.get_element_set(coords);
                self.empty_cell_queue.insert_unsafe((*ci as usize, es));
            }

            // If the board is not well-posed, then put the value back and reset the queue.
            if !self.is_well_posed() {
                // Put the value back if the puzzle is no longer well-posed
                self.set(cell_coords, cell_value);

                // Need to remove this cell from the queue and reset the possibilities for cells in
                // its group.
                self.empty_cell_queue = original_empty_cell_queue;
            }
        }
    }
}

impl ClassicPuzzle {
    /// Visits solutions recursively until the visitor returns false or search is exhausted.
    pub fn visit_solutions_recursive<F>(puzzle: ClassicPuzzle, visit: F)
    where
        F: FnMut(&ClassicGrid) -> bool,
    {
        ClassicSearch::from_grid(puzzle.grid).visit_solutions_recursive(visit);
    }

    /// Find all solutions recursively.
    #[must_use]
    pub fn find_solutions_recursive(puzzle: ClassicPuzzle) -> Vec<ClassicGrid> {
        let mut sols = Vec::new();
        Self::visit_solutions_recursive(puzzle, |grid| {
            sols.push(*grid);
            true
        });
        sols
    }

    /// Count all solutions recursively.
    #[must_use]
    pub fn count_solutions_recursive(puzzle: ClassicPuzzle) -> usize {
        let mut count = 0;
        Self::visit_solutions_recursive(puzzle, |_| {
            count += 1;
            true
        });
        count
    }

    /// Find solutions up to a maximum count recursively.
    #[must_use]
    pub fn find_solutions_bounded_recursive(
        puzzle: ClassicPuzzle,
        max_count: usize,
    ) -> Vec<ClassicGrid> {
        let mut sols = Vec::new();
        if max_count == 0 {
            return sols;
        }
        let mut count = 0;
        Self::visit_solutions_recursive(puzzle, |grid| {
            sols.push(*grid);
            count += 1;
            count < max_count
        });
        sols
    }

    /// Count solutions up to a maximum count recursively.
    #[must_use]
    pub fn count_solutions_bounded_recursive(puzzle: ClassicPuzzle, max_count: usize) -> usize {
        let mut count = 0;
        if max_count == 0 {
            return count;
        }
        Self::visit_solutions_recursive(puzzle, |_| {
            count += 1;
            count < max_count
        });
        count
    }

    /// Visits solutions iteratively until the visitor returns false or search is exhausted.
    pub fn visit_solutions_iterative<F>(puzzle: ClassicPuzzle, visit: F)
    where
        F: FnMut(&ClassicGrid) -> bool,
    {
        ClassicSearch::from_grid(puzzle.grid).visit_solutions_iterative(visit);
    }

    /// Find all solutions iteratively.
    #[must_use]
    pub fn find_solutions_iterative(puzzle: ClassicPuzzle) -> Vec<ClassicGrid> {
        let mut sols = Vec::new();
        Self::visit_solutions_iterative(puzzle, |grid| {
            sols.push(*grid);
            true
        });
        sols
    }

    /// Count all solutions iteratively.
    #[must_use]
    pub fn count_solutions_iterative(puzzle: ClassicPuzzle) -> usize {
        let mut count = 0;
        Self::visit_solutions_iterative(puzzle, |_| {
            count += 1;
            true
        });
        count
    }

    /// Find solutions up to a maximum count iteratively.
    #[must_use]
    pub fn find_solutions_bounded_iterative(
        puzzle: ClassicPuzzle,
        max_count: usize,
    ) -> Vec<ClassicGrid> {
        let mut sols = Vec::new();
        if max_count == 0 {
            return sols;
        }
        let mut count = 0;
        Self::visit_solutions_iterative(puzzle, |grid| {
            sols.push(*grid);
            count += 1;
            count < max_count
        });
        sols
    }

    /// Count solutions up to a maximum count iteratively.
    #[must_use]
    pub fn count_solutions_bounded_iterative(puzzle: ClassicPuzzle, max_count: usize) -> usize {
        let mut count = 0;
        if max_count == 0 {
            return count;
        }
        Self::visit_solutions_iterative(puzzle, |_| {
            count += 1;
            count < max_count
        });
        count
    }

    /// Replaces the current board with a complete solution generated from the RNG.
    pub fn fill_from_rng<T: Rng>(&mut self, rng: &mut T) {
        let mut search = ClassicSearch::blank();
        search.fill_from_rng(rng);
        self.grid = search.grid;
    }

    /// Removes givens while retaining a unique solution.
    pub fn minimize_from_rng<T: Rng>(&mut self, rng: &mut T) {
        let mut search = ClassicSearch::from_grid(self.grid);
        search.minimize_from_rng(rng);
        self.grid = search.grid;
    }

    /// Clears up to `n` distinct givens.
    pub fn remove_n_random_filled_cells<T: Rng>(&mut self, rng: &mut T, n: usize) {
        let mut filled_cell_pairs = filled_cell_pairs(&self.grid);
        let num_to_remove = n.min(filled_cell_pairs.len());
        if num_to_remove == 0 {
            return;
        }

        for _ in 0..num_to_remove {
            let pair_index = rng.random_range(0..filled_cell_pairs.len());
            let (cell_index, _) = filled_cell_pairs.swap_remove(pair_index);
            self.grid.set(Self::get_row_col(cell_index), None);
        }
    }

    /// Creates and sets up a puzzle given some string seed
    #[must_use]
    pub fn from_seed(seed: &str) -> Self {
        let mut rng: SipRng = SipHasher::from(seed).into_rng();
        let mut search = ClassicSearch::blank();
        search.fill_from_rng(&mut rng);
        search.minimize_from_rng(&mut rng);
        Self { grid: search.grid }
    }

    #[must_use]
    pub fn num_clues(&self) -> u8 {
        self.grid.iter_all().flatten().count() as u8
    }
}

fn filled_cell_pairs(grid: &ClassicGrid) -> Vec<(CellIndex, u8)> {
    grid.iter_all()
        .enumerate()
        .filter_map(|(index, &value)| value.map(|digit| (index as CellIndex, digit)))
        .collect()
}

impl Display for ClassicPuzzle {
    /// Displays the puzzle as a string
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.grid.fmt(f)
    }
}

impl TryFrom<ClassicGrid> for ClassicPuzzle {
    type Error = ClassicPuzzleError;

    fn try_from(grid: ClassicGrid) -> Result<Self, Self::Error> {
        let mut puzzle = Self::new();
        for (index, &value) in grid.iter_all().enumerate() {
            if let Some(digit) = value {
                puzzle.set(Self::get_cell_coords(index as CellIndex), digit)?;
            }
        }
        Ok(puzzle)
    }
}

impl FromStr for ClassicPuzzle {
    type Err = ClassicPuzzleError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let grid = s
            .parse::<ClassicGrid>()
            .map_err(ClassicPuzzleError::MalformedGrid)?;
        Self::try_from(grid)
    }
}

#[cfg(test)]
mod tests {

    use indoc::indoc;

    use super::*;
    use crate::utility::seed::SeedRng;

    const SEED: &str = "test";

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn existing_seed_preserves_puzzle() {
        let expected = indoc! {"
            5 . . | . . . | . . 7
            3 . . | 2 . . | . . 4
            9 . 1 | . 8 6 | . . .
            ------|-------|------
            4 . . | . . . | . 3 .
            . 2 . | . . . | . 4 1
            . . . | . 3 7 | 8 . .
            ------|-------|------
            2 . . | . . 5 | . 9 .
            . . . | 6 . 1 | . 5 .
            . . 5 | . . . | . . .
        "};
        let puzzle = ClassicPuzzle::from_seed(SEED);
        assert_eq!(puzzle.to_string(), expected);
        assert_eq!(
            ClassicPuzzle::count_solutions_bounded_recursive(puzzle, 2),
            1
        );
    }

    const SEED_PUZZLE_SOLUTION_STR: &str = indoc! {"
        5 6 2 | 1 4 3 | 9 8 7
        3 7 8 | 2 5 9 | 6 1 4
        9 4 1 | 7 8 6 | 3 2 5
        ------|-------|------
        4 8 6 | 5 1 2 | 7 3 9
        7 2 3 | 9 6 8 | 5 4 1
        1 5 9 | 4 3 7 | 8 6 2
        ------|-------|------
        2 3 4 | 8 7 5 | 1 9 6
        8 9 7 | 6 2 1 | 4 5 3
        6 1 5 | 3 9 4 | 2 7 8
    "};

    const SEED_PUZZLE_MINIMUM_STR: &str = indoc! {"
        . 6 . | 1 . . | . 8 7
        . . . | . . 9 | . . 4
        9 . . | 7 8 . | 3 . .
        ------|-------|------
        . . 6 | 5 . 2 | . . .
        . . . | 9 . 8 | . . .
        . . . | . 3 . | . . .
        ------|-------|------
        2 . . | . 7 . | . . 6
        8 9 7 | . 2 . | 4 . .
        . . 5 | . . . | . . 8
    "};

    /// A test puzzle with the absolute minimum number of clues (17). Taken from wikipedia.
    const HARD_PUZZLE_MINIMUM_STR: &str = indoc! {"
        . . . | . . . | . 1 .
        . . . | . . 2 | . . 3
        . . . | 4 . . | . . .
        ------|-------|------
        . . . | . . . | 5 . .
        4 . 1 | 6 . . | . . .
        . . 7 | 1 . . | . . .
        ------|-------|------
        . 5 . | . . . | 2 . .
        . . . | . 8 . | . 4 .
        . 3 . | 9 1 . | . . .
    "};

    /// The solution to the minimum puzzle above.
    const HARD_PUZZLE_SOLUTION_STR: &str = indoc! {"
        7 4 5 | 3 6 8 | 9 1 2
        8 1 9 | 5 7 2 | 4 6 3
        3 6 2 | 4 9 1 | 8 5 7
        ------|-------|------
        6 9 3 | 8 2 4 | 5 7 1
        4 2 1 | 6 5 7 | 3 9 8
        5 8 7 | 1 3 9 | 6 2 4
        ------|-------|------
        1 5 8 | 7 4 6 | 2 3 9
        9 7 6 | 2 8 3 | 1 4 5
        2 3 4 | 9 1 5 | 7 8 6
    "};

    /// Test that setting and deleting a value works correctly.
    #[test]
    fn set_and_delete() {
        let mut puzzle = ClassicPuzzle::new();
        puzzle.set((0, 0, 0), 1).unwrap();
        assert_eq!(puzzle.grid.get_by_row_col((0, 0)), Some(1));
        puzzle.set((0, 0, 0), 1).unwrap();
        puzzle.set((0, 0, 0), 2).unwrap();
        assert_eq!(puzzle.grid.get_by_row_col((0, 0)), Some(2));
        puzzle.delete((0, 0, 0)).unwrap();
        assert_eq!(puzzle.grid.get_by_row_col((0, 0)), None);
    }

    #[test]
    fn rejects_invalid_edits_without_changing_the_board() {
        let mut puzzle = ClassicPuzzle::new();
        puzzle.set((0, 0, 0), 1).unwrap();
        let original = *puzzle.grid();

        for coords in [(9, 0, 0), (0, 9, 0), (0, 0, 1)] {
            let error = Err(ClassicPuzzleError::InvalidCoordinates(coords));
            assert_eq!(puzzle.set(coords, 2), error);
            assert_eq!(puzzle.delete(coords), error);
        }
        assert_eq!(
            puzzle.set((0, 0, 0), 0),
            Err(ClassicPuzzleError::InvalidDigit {
                row: 0,
                col: 0,
                digit: 0
            })
        );
        assert_eq!(
            puzzle.set((1, 1, 0), 1),
            Err(ClassicPuzzleError::ConflictingDigit {
                row: 1,
                col: 1,
                digit: 1
            })
        );
        assert_eq!(puzzle.grid(), &original);
    }

    #[test]
    fn rejects_invalid_givens_on_construction() {
        for (row, col) in [(0, 3), (3, 0), (1, 1)] {
            let mut grid = ClassicGrid::default();
            grid.set((0, 0), Some(1));
            grid.set((row, col), Some(1));
            assert_eq!(
                ClassicPuzzle::try_from(grid).unwrap_err(),
                ClassicPuzzleError::ConflictingDigit { row, col, digit: 1 }
            );
        }

        let mut grid = ClassicGrid::default();
        grid.set((0, 0), Some(255));
        assert_eq!(
            ClassicPuzzle::try_from(grid).unwrap_err(),
            ClassicPuzzleError::InvalidDigit {
                row: 0,
                col: 0,
                digit: 255
            }
        );
        let invalid_filled = HARD_PUZZLE_SOLUTION_STR.replacen("7 4", "4 4", 1);
        assert!(matches!(
            invalid_filled.parse::<ClassicPuzzle>(),
            Err(ClassicPuzzleError::ConflictingDigit { .. })
        ));
        assert!(matches!(
            "..........".parse::<ClassicPuzzle>(),
            Err(ClassicPuzzleError::MalformedGrid(
                ClassicGridParseError::ColumnCount { row: 1 }
            ))
        ));
    }

    /// Test that getting the cell index given a row and column works correctly.
    #[test]
    fn get_cell_index() {
        assert_eq!(ClassicPuzzle::get_cell_index((0, 0)), 0);
        assert_eq!(ClassicPuzzle::get_cell_index((8, 8)), 80);
    }

    /// Test that getting the row and column given a cell index works correctly.
    #[test]
    fn get_row_col() {
        assert_eq!(ClassicPuzzle::get_row_col(0), (0, 0));
        assert_eq!(ClassicPuzzle::get_row_col(80), (8, 8));
    }

    /// Test that getting the box index given a row and column works correctly.
    #[test]
    fn get_box_index() {
        assert_eq!(ClassicPuzzle::get_box_index((0, 0)), 0);
        assert_eq!(ClassicPuzzle::get_box_index((8, 8)), 8);
    }

    /// Test that getting the coordinate tuple of a cell index works correctly.
    #[test]
    fn get_cell_coords() {
        assert_eq!(ClassicPuzzle::get_cell_coords(0), (0, 0, 0));
        assert_eq!(ClassicPuzzle::get_cell_coords(80), (8, 8, 8));
    }

    /// Test that loading an empty puzzle from a grid sets the fields in the puzzle correctly.
    #[test]
    fn from_grid_empty() {
        let grid = ClassicGrid::default();
        let puzzle = ClassicSearch::from_grid(grid);
        assert_eq!(puzzle.grid, grid);
        assert!(puzzle
            .row_sets
            .iter()
            .all(|row_set| row_set == &ElementSet::CLASSIC));
        assert!(puzzle
            .col_sets
            .iter()
            .all(|col_set| col_set == &ElementSet::CLASSIC));
        assert!(puzzle
            .box_sets
            .iter()
            .all(|box_set| box_set == &ElementSet::CLASSIC));
        assert_eq!(puzzle.empty_cell_queue.len(), BOARD_SIZE);
    }

    /// Test that loading a filled puzzle from a string sets the fields in the puzzle correctly.
    #[test]
    fn from_grid_filled() {
        let grid = SEED_PUZZLE_SOLUTION_STR.parse::<ClassicGrid>().unwrap();
        let puzzle = ClassicSearch::from_grid(grid);
        assert_eq!(puzzle.grid, grid);
        assert!(puzzle.row_sets.iter().all(|row_set| row_set.is_empty()));
        assert!(puzzle.col_sets.iter().all(|col_set| col_set.is_empty()));
        assert!(puzzle.box_sets.iter().all(|box_set| box_set.is_empty()));
        assert!(puzzle.empty_cell_queue.is_empty());
    }

    /// Test that loading a puzzle from a string sets the fields in the puzzle correctly.
    #[test]
    fn from_grid_minimum() {
        let grid = SEED_PUZZLE_MINIMUM_STR.parse::<ClassicGrid>().unwrap();
        let puzzle = ClassicSearch::from_grid(grid);
        let expected_row_set_lens = [5, 7, 5, 6, 7, 8, 6, 4, 7];
        let expected_col_set_lens = [6, 7, 6, 5, 5, 6, 7, 8, 5];
        let expected_box_set_lens = [7, 5, 5, 8, 4, 9, 4, 7, 6];
        let check_sizes = |sets: &[ElementSet], expected_lens: &[u8], set_type: &str| {
            let set_lens: Vec<u8> = sets.iter().map(|set| set.len()).collect();
            assert_eq!(
                set_lens, expected_lens,
                "expected {} set lengths to be {:?} but they were {:?}",
                set_type, expected_lens, set_lens
            );
        };
        assert_eq!(puzzle.grid, grid);
        check_sizes(&puzzle.row_sets, &expected_row_set_lens, "row");
        check_sizes(&puzzle.col_sets, &expected_col_set_lens, "col");
        check_sizes(&puzzle.box_sets, &expected_box_set_lens, "box");
        assert_eq!(puzzle.empty_cell_queue.len(), 55);
    }

    /// Test that loading a puzzle from a string and back produces the original string.
    #[test]
    fn display() {
        let puzzle = SEED_PUZZLE_SOLUTION_STR.parse::<ClassicPuzzle>().unwrap();
        assert_eq!(puzzle.to_string(), SEED_PUZZLE_SOLUTION_STR);
    }

    /// Test that filling from RNG produces the expected puzzle for a given seed.
    #[test]
    fn fill_from_rng_determinism() {
        let mut rng: SipRng = SipHasher::from(SEED).into_rng();
        let mut puzzle = ClassicPuzzle::new();
        puzzle.fill_from_rng(&mut rng);
        let puzzle_str = puzzle.to_string();
        assert_eq!(
            puzzle_str,
            SEED_PUZZLE_SOLUTION_STR,
            "Generated puzzle\n{}should equal\n{}",
            puzzle_str.replace("\n", "    \n"),
            SEED_PUZZLE_SOLUTION_STR.replace("\n", "    \n")
        );
    }

    /// Test that filling from RNG produces a valid puzzle for many different seeds.
    #[test]
    fn fill_from_rng_total() {
        let mut seed_rng: SipRng = SipHasher::from(SEED).into_rng();
        for _ in 0..10_000 {
            let seed = seed_rng.gen_seed();
            let mut rng = SipHasher::from(seed).into_rng();
            let mut puzzle = ClassicPuzzle::new();
            puzzle.fill_from_rng(&mut rng);
        }
    }

    /// Test that filling from RNG produces exactly one solution even when the puzzle is filled.
    #[test]
    fn find_solutions_filled_recursive() {
        let puzzle = HARD_PUZZLE_SOLUTION_STR.parse::<ClassicPuzzle>().unwrap();
        let solutions = ClassicPuzzle::find_solutions_recursive(puzzle);
        assert_eq!(solutions.len(), 1);
        assert_eq!(solutions[0].to_string(), HARD_PUZZLE_SOLUTION_STR);
    }

    /// Test that filling from RNG produces exactly one solution when one cell is empty.
    #[test]
    fn find_solutions_one_missing_recursive() {
        let mut puzzle = HARD_PUZZLE_SOLUTION_STR.parse::<ClassicPuzzle>().unwrap();
        let cell_index = 7;
        let cell_coords = ClassicPuzzle::get_cell_coords(cell_index);
        puzzle.delete(cell_coords).unwrap();
        let solutions = ClassicPuzzle::find_solutions_recursive(puzzle);
        assert_eq!(solutions.len(), 1);
        assert_eq!(solutions[0].to_string(), HARD_PUZZLE_SOLUTION_STR);
    }

    /// Test that filling from RNG produces exactly one solution when one row is empty.
    #[test]
    fn find_solutions_row_missing_recursive() {
        let mut puzzle = HARD_PUZZLE_SOLUTION_STR.parse::<ClassicPuzzle>().unwrap();

        for col in 0..9 {
            puzzle.delete((0, col, col / 3)).unwrap();
        }

        let solutions = ClassicPuzzle::find_solutions_recursive(puzzle);
        assert_eq!(solutions.len(), 1);
        assert_eq!(solutions[0].to_string(), HARD_PUZZLE_SOLUTION_STR);
    }

    /// Test that filling from RNG produces exactly one solution when initialized with a minimum
    /// puzzle.
    #[test]
    fn find_solutions_minimum_recursive() {
        let puzzle = HARD_PUZZLE_MINIMUM_STR.parse::<ClassicPuzzle>().unwrap();
        let solutions = ClassicPuzzle::find_solutions_recursive(puzzle);
        assert_eq!(solutions.len(), 1);
        assert_eq!(solutions[0].to_string(), HARD_PUZZLE_SOLUTION_STR);
    }

    /// Test that filling from RNG produces more than one solution when initialized with a minimum
    /// puzzle that has had one cell cleared.
    #[test]
    fn find_solutions_multiple_recursive() {
        let mut puzzle = HARD_PUZZLE_MINIMUM_STR.parse::<ClassicPuzzle>().unwrap();
        let cell_index = 7;
        let cell_coords = ClassicPuzzle::get_cell_coords(cell_index);
        puzzle.delete(cell_coords).unwrap();
        let solutions = ClassicPuzzle::find_solutions_recursive(puzzle);
        assert!(solutions.len() > 1);
    }

    /// Test that filling from RNG produces exactly one solution even when the puzzle is filled.
    #[test]
    fn find_solutions_filled_iterative() {
        let puzzle = HARD_PUZZLE_SOLUTION_STR.parse::<ClassicPuzzle>().unwrap();
        let solutions = ClassicPuzzle::find_solutions_iterative(puzzle);
        assert_eq!(solutions.len(), 1);
        assert_eq!(solutions[0].to_string(), HARD_PUZZLE_SOLUTION_STR);
    }

    /// Test that filling from RNG produces exactly one solution when one cell is empty.
    #[test]
    fn find_solutions_one_missing_iterative() {
        let mut puzzle = HARD_PUZZLE_SOLUTION_STR.parse::<ClassicPuzzle>().unwrap();
        let cell_index = 7;
        let cell_coords = ClassicPuzzle::get_cell_coords(cell_index);
        puzzle.delete(cell_coords).unwrap();
        let solutions = ClassicPuzzle::find_solutions_iterative(puzzle);
        assert_eq!(solutions.len(), 1);
        assert_eq!(solutions[0].to_string(), HARD_PUZZLE_SOLUTION_STR);
    }

    /// Test that filling from RNG produces exactly one solution when one row is empty.
    #[test]
    fn find_solutions_row_missing_iterative() {
        let mut puzzle = HARD_PUZZLE_SOLUTION_STR.parse::<ClassicPuzzle>().unwrap();

        for col in 0..9 {
            puzzle.delete((0, col, col / 3)).unwrap();
        }

        let solutions = ClassicPuzzle::find_solutions_iterative(puzzle);
        assert_eq!(solutions.len(), 1);
        assert_eq!(solutions[0].to_string(), HARD_PUZZLE_SOLUTION_STR);
    }

    /// Test that filling from RNG produces exactly one solution when initialized with a minimum
    /// puzzle.
    #[test]
    fn find_solutions_minimum_iterative() {
        let puzzle = HARD_PUZZLE_MINIMUM_STR.parse::<ClassicPuzzle>().unwrap();
        let solutions = ClassicPuzzle::find_solutions_iterative(puzzle);
        assert_eq!(solutions.len(), 1);
        assert_eq!(solutions[0].to_string(), HARD_PUZZLE_SOLUTION_STR);
    }

    /// Test that filling from RNG produces more than one solution when initialized with a minimum
    /// puzzle that has had one cell cleared.
    #[test]
    fn find_solutions_multiple_iterative() {
        let mut puzzle = HARD_PUZZLE_MINIMUM_STR.parse::<ClassicPuzzle>().unwrap();
        let cell_index = 7;
        let cell_coords = ClassicPuzzle::get_cell_coords(cell_index);
        puzzle.delete(cell_coords).unwrap();
        let solutions = ClassicPuzzle::find_solutions_iterative(puzzle);
        assert!(solutions.len() > 1);
    }

    /// Test that a puzzle with the minimum number of clues is well-posed.
    #[test]
    fn is_well_posed() {
        let puzzle = HARD_PUZZLE_MINIMUM_STR.parse::<ClassicPuzzle>().unwrap();
        assert_eq!(
            ClassicPuzzle::count_solutions_bounded_recursive(puzzle, 2),
            1
        );
    }

    /// Test that a puzzle that has too few clues is not well-posed.
    #[test]
    fn is_not_well_posed() {
        let mut puzzle = HARD_PUZZLE_MINIMUM_STR.parse::<ClassicPuzzle>().unwrap();
        let cell_index = 7;
        let cell_coords = ClassicPuzzle::get_cell_coords(cell_index);
        puzzle.delete(cell_coords).unwrap();
        assert_eq!(
            ClassicPuzzle::count_solutions_bounded_recursive(puzzle, 2),
            2
        );
    }

    #[test]
    fn bounded_search_after_an_edit() {
        let mut puzzle = HARD_PUZZLE_MINIMUM_STR.parse::<ClassicPuzzle>().unwrap();
        puzzle.delete((0, 7, 2)).unwrap();

        for limit in [0, 1, 2] {
            assert_eq!(
                ClassicPuzzle::count_solutions_bounded_recursive(puzzle.clone(), limit),
                limit
            );
            assert_eq!(
                ClassicPuzzle::count_solutions_bounded_iterative(puzzle.clone(), limit),
                limit
            );
            assert_eq!(
                ClassicPuzzle::find_solutions_bounded_recursive(puzzle.clone(), limit).len(),
                limit
            );
            assert_eq!(
                ClassicPuzzle::find_solutions_bounded_iterative(puzzle.clone(), limit).len(),
                limit
            );
        }

        puzzle.set((0, 7, 2), 1).unwrap();
        assert_eq!(
            ClassicPuzzle::count_solutions_bounded_recursive(puzzle.clone(), 2),
            1
        );
        assert_eq!(
            ClassicPuzzle::count_solutions_bounded_iterative(puzzle, 2),
            1
        );
    }

    #[test]
    fn consistent_givens_can_have_no_solution() {
        let mut puzzle = ClassicPuzzle::new();
        for col in 0..8 {
            puzzle.set((0, col, col / 3), col + 1).unwrap();
        }
        puzzle.set((1, 8, 2), 9).unwrap();

        assert_eq!(
            ClassicPuzzle::count_solutions_bounded_recursive(puzzle.clone(), 2),
            0
        );
        assert_eq!(
            ClassicPuzzle::count_solutions_bounded_iterative(puzzle, 2),
            0
        );
    }

    /// Test that minimizing a puzzle from a random number generator produces the expected minimum
    /// puzzle.
    #[test]
    fn minimize_from_rng_determinism() {
        let mut puzzle = SEED_PUZZLE_SOLUTION_STR.parse::<ClassicPuzzle>().unwrap();
        let mut rng: SipRng = SipHasher::from(SEED).into_rng();
        puzzle.minimize_from_rng(&mut rng);
        let puzzle_str = puzzle.to_string();
        assert_eq!(
            puzzle_str,
            SEED_PUZZLE_MINIMUM_STR,
            "Generated puzzle\n{}should equal\n{}",
            puzzle_str.replace("\n", "    \n"),
            SEED_PUZZLE_MINIMUM_STR.replace("\n", "    \n")
        );
    }

    #[test]
    fn removes_four_distinct_clues_and_keeps_the_puzzle_solvable() {
        use rand::{rngs::StdRng, SeedableRng};

        let mut puzzle = ClassicPuzzle::from_seed(SEED);
        let original_clue_count = puzzle.num_clues();
        let mut rng = StdRng::seed_from_u64(1);
        puzzle.remove_n_random_filled_cells(&mut rng, 4);
        assert_eq!(puzzle.num_clues(), original_clue_count - 4);

        let solutions = ClassicPuzzle::find_solutions_recursive(puzzle);
        assert!(solutions.contains(&SEED_PUZZLE_SOLUTION_STR.parse::<ClassicGrid>().unwrap()));
    }

    #[test]
    fn removes_at_most_the_available_clues() {
        let mut puzzle = ClassicPuzzle::new();
        puzzle.set((0, 0, 0), 5).unwrap();
        let mut rng: SipRng = SipHasher::from(SEED).into_rng();
        puzzle.remove_n_random_filled_cells(&mut rng, 0);
        assert_eq!(puzzle.num_clues(), 1);

        puzzle.remove_n_random_filled_cells(&mut rng, 2);
        assert_eq!(puzzle.num_clues(), 0);
        puzzle.remove_n_random_filled_cells(&mut rng, 1);
        assert_eq!(puzzle.num_clues(), 0);
    }

    #[test]
    fn ill_posed_puzzle_has_more_than_one_solution_recursive() {
        let mut puzzle = HARD_PUZZLE_MINIMUM_STR.parse::<ClassicPuzzle>().unwrap();
        let mut rng: SipRng = SipHasher::from(SEED).into_rng();
        puzzle.remove_n_random_filled_cells(&mut rng, 1);
        let num_solutions = ClassicPuzzle::count_solutions_recursive(puzzle);
        assert!(num_solutions > 1);
    }

    #[test]
    fn ill_posed_puzzle_has_more_than_one_solution_iterative() {
        let mut puzzle = HARD_PUZZLE_MINIMUM_STR.parse::<ClassicPuzzle>().unwrap();
        let mut rng: SipRng = SipHasher::from(SEED).into_rng();
        puzzle.remove_n_random_filled_cells(&mut rng, 1);
        let num_solutions = ClassicPuzzle::count_solutions_iterative(puzzle);
        assert!(num_solutions > 1);
    }
}
