#[divan::bench_group(min_time = 10)]
mod fixed_boards {
    use divan::Bencher;
    use indoc::indoc;
    use sudoku_machine::puzzles::classic::puzzle::ClassicPuzzle;

    use crate::classic::Solver;

    const UNIQUE_PUZZLE: &str = indoc! {"
        5.......7
        3..2....4
        9.1.86...
        4......3.
        .2.....41
        ....378..
        2....5.9.
        ...6.1.5.
        ..5......
    "};

    // The same board with the first clue in row three removed has two solutions.
    const MULTIPLE_SOLUTION_PUZZLE: &str = indoc! {"
        5.......7
        3..2....4
        ..1.86...
        4......3.
        .2.....41
        ....378..
        2....5.9.
        ...6.1.5.
        ..5......
    "};

    fn bench_board<T>(bencher: Bencher, board: &str, solve: impl Fn(ClassicPuzzle) -> T + Sync) {
        let puzzle = board
            .parse::<ClassicPuzzle>()
            .expect("valid benchmark board");
        bencher.with_inputs(|| puzzle.clone()).bench_values(solve);
    }

    fn count(bencher: Bencher, board: &str, solver: Solver) {
        match solver {
            Solver::Iterative => {
                bench_board(bencher, board, ClassicPuzzle::count_solutions_iterative)
            }
            Solver::Recursive => {
                bench_board(bencher, board, ClassicPuzzle::count_solutions_recursive)
            }
        }
    }

    fn find(bencher: Bencher, board: &str, solver: Solver) {
        match solver {
            Solver::Iterative => {
                bench_board(bencher, board, ClassicPuzzle::find_solutions_iterative)
            }
            Solver::Recursive => {
                bench_board(bencher, board, ClassicPuzzle::find_solutions_recursive)
            }
        }
    }

    #[divan::bench(args = Solver::ALL)]
    fn count_solutions_unique(bencher: Bencher, solver: Solver) {
        count(bencher, UNIQUE_PUZZLE, solver);
    }

    #[divan::bench(args = Solver::ALL)]
    fn count_solutions_multiple(bencher: Bencher, solver: Solver) {
        count(bencher, MULTIPLE_SOLUTION_PUZZLE, solver);
    }

    #[divan::bench(args = Solver::ALL)]
    fn find_solutions_unique(bencher: Bencher, solver: Solver) {
        find(bencher, UNIQUE_PUZZLE, solver);
    }

    #[divan::bench(args = Solver::ALL)]
    fn find_solutions_multiple(bencher: Bencher, solver: Solver) {
        find(bencher, MULTIPLE_SOLUTION_PUZZLE, solver);
    }
}

#[divan::bench_group(min_time = 10)]
mod generation {
    use divan::Bencher;
    use rand::{Rng, TryRng};
    use rand_seeder::{SipHasher, SipRng};
    use sudoku_machine::puzzles::classic::puzzle::ClassicPuzzle;

    const SEEDS: [&str; 2] = ["test", "0123456789ABCDEF"];

    struct FastRng(fastrand::Rng);

    impl TryRng for FastRng {
        type Error = !;

        fn try_next_u32(&mut self) -> Result<u32, Self::Error> {
            Ok(self.0.u32(..))
        }

        fn try_next_u64(&mut self) -> Result<u64, Self::Error> {
            Ok(self.0.u64(..))
        }

        fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), Self::Error> {
            self.0.fill(dest);
            Ok(())
        }
    }

    #[divan::bench(args = SEEDS)]
    fn fill_from_siprng(bencher: Bencher, seed: &str) {
        bencher
            .with_inputs(|| {
                let rng: SipRng = SipHasher::from(seed).into_rng();
                (ClassicPuzzle::new(), rng)
            })
            .bench_values(|(mut puzzle, mut rng)| {
                puzzle.fill_from_rng(&mut rng);
                puzzle
            });
    }

    #[divan::bench(args = SEEDS)]
    fn fill_from_fastrand(bencher: Bencher, seed: &str) {
        let mut seed_rng: SipRng = SipHasher::from(seed).into_rng();
        let rng_seed = seed_rng.next_u64();
        bencher
            .with_inputs(|| {
                (
                    ClassicPuzzle::new(),
                    FastRng(fastrand::Rng::with_seed(rng_seed)),
                )
            })
            .bench_values(|(mut puzzle, mut rng)| {
                puzzle.fill_from_rng(&mut rng);
                puzzle
            });
    }

    #[divan::bench(args = SEEDS)]
    fn from_seed(bencher: Bencher, seed: &str) {
        bencher.bench(|| ClassicPuzzle::from_seed(seed));
    }
}
