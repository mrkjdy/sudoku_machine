use bevy::prelude::Resource;

use crate::puzzles::{
    classic::{
        grid::{NUM_COLS, NUM_ROWS},
        ClassicRules,
    },
    CellValue, Grid, Puzzle,
};

pub mod classic;

type ClassicDefinition = Puzzle<ClassicRules, NUM_ROWS>;

#[derive(Resource)]
pub(in crate::plugins) struct GamePuzzle {
    definition: ClassicDefinition,
    entries: Grid<NUM_COLS, NUM_ROWS>,
}

impl GamePuzzle {
    pub fn new(definition: ClassicDefinition) -> Self {
        Self {
            definition,
            entries: Grid::default(),
        }
    }

    pub fn definition(&self) -> &ClassicDefinition {
        &self.definition
    }

    pub fn value(&self, row: usize, col: usize) -> CellValue {
        self.definition().givens()[row][col].or(self.entries[row][col])
    }

    pub fn set_entry(&mut self, row: usize, col: usize, value: CellValue) -> bool {
        let Some(given) = self
            .definition
            .givens()
            .get(row)
            .and_then(|row| row.get(col))
        else {
            return false;
        };
        if given.is_some() || value.is_some_and(|digit| !self.definition.digits().contains(&digit))
        {
            return false;
        }
        self.entries[row][col] = value;
        true
    }

    pub fn peer_mask(&self, row: usize, col: usize) -> [[bool; NUM_COLS]; NUM_ROWS] {
        let mut peers = [[false; NUM_COLS]; NUM_ROWS];
        for (row, col) in self.definition.peers(row, col) {
            peers[row][col] = true;
        }
        peers
    }
}
