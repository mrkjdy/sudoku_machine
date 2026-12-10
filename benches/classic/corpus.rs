use std::{
    fs,
    io::{self, Write},
    path::Path,
    sync::LazyLock,
};

use rand_seeder::{SipHasher, SipRng};
use sudoku_machine::puzzles::classic::{
    grid::{ClassicGrid, NUM_COLS, NUM_ROWS},
    puzzle::ClassicPuzzle,
};
use sudoku_machine::utility::{element_set::ElementSet, seed::SeedRng};

pub(super) const BOARD_COUNT: u32 = 10_000;

const CELLS_PER_BOARD: usize = NUM_ROWS * NUM_COLS;
const CORPUS_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/benches/fixtures/classic_solver_corpus.txt"
);

static PUZZLES: LazyLock<Vec<ClassicPuzzle>> = LazyLock::new(|| {
    let corpus = match read_corpus() {
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::InvalidData
            ) =>
        {
            refresh_corpus().and_then(|()| read_corpus())
        }
        result => result,
    };
    corpus.unwrap_or_else(|error| panic!("Could not load benchmark corpus {CORPUS_PATH}: {error}"))
});

fn read_corpus() -> io::Result<Vec<ClassicPuzzle>> {
    let givens = fs::read_to_string(CORPUS_PATH)?;
    let puzzles: Vec<_> = givens
        .lines()
        .enumerate()
        .map(|(index, line)| {
            let board = line.as_bytes();
            if board.len() != CELLS_PER_BOARD || !board.iter().all(u8::is_ascii_digit) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Invalid board encoding on line {}", index + 1),
                ));
            }
            let rows = std::array::from_fn(|row| {
                std::array::from_fn(|col| board[row * NUM_COLS + col] - b'0')
            });
            let grid = ClassicGrid::from(rows);
            if (0..NUM_ROWS as u8).any(|i| {
                has_duplicate_givens(grid.iter_row(i))
                    || has_duplicate_givens(grid.iter_col(i))
                    || has_duplicate_givens(grid.iter_box(i))
            }) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Conflicting givens on line {}", index + 1),
                ));
            }
            Ok(ClassicPuzzle::from(grid))
        })
        .collect::<io::Result<_>>()?;
    if puzzles.len() != BOARD_COUNT as usize {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Expected {BOARD_COUNT} boards, found {}", puzzles.len()),
        ));
    }
    Ok(puzzles)
}

fn has_duplicate_givens<'a>(cells: impl Iterator<Item = &'a Option<u8>>) -> bool {
    let mut seen = ElementSet::default();
    for &digit in cells.flatten() {
        if seen.has(digit) {
            return true;
        }
        seen.insert(digit);
    }
    false
}

fn refresh_corpus() -> io::Result<()> {
    let mut seed_rng: SipRng = SipHasher::from("classic solver benchmark").into_rng();
    let mut givens = Vec::with_capacity(BOARD_COUNT as usize * (CELLS_PER_BOARD + 1));
    for _ in 0..BOARD_COUNT {
        let puzzle = ClassicPuzzle::from_seed(&seed_rng.gen_seed());
        givens.extend(
            puzzle
                .grid
                .iter_all()
                .map(|cell| b'0' + cell.unwrap_or_default()),
        );
        givens.push(b'\n');
    }

    let path = Path::new(CORPUS_PATH);
    fs::create_dir_all(path.parent().unwrap())?;
    let temporary = path.with_extension(format!("{:016x}.tmp", fastrand::u64(..)));
    let mut file = fs::File::create_new(&temporary)?;
    let written = file.write_all(&givens);
    drop(file);

    let result = written.and_then(|()| fs::rename(&temporary, path));
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result?;
    println!("Wrote {BOARD_COUNT} boards to {CORPUS_PATH}");
    Ok(())
}

pub(super) fn puzzles() -> &'static [ClassicPuzzle] {
    &PUZZLES
}
