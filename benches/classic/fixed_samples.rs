#[divan::bench_group(sample_count = crate::classic::corpus::BOARD_COUNT, sample_size = 1)]
mod corpus {
    use divan::Bencher;
    use sudoku_machine::puzzles::classic::puzzle::ClassicPuzzle;

    use crate::classic::Solver;

    fn bench_solver<T>(bencher: Bencher, solve: impl Fn(ClassicPuzzle) -> T) {
        let mut inputs = crate::classic::corpus::puzzles().iter().cycle().cloned();
        bencher
            .with_inputs(|| inputs.next().unwrap())
            .bench_local_values(solve);
    }

    #[divan::bench(args = Solver::ALL)]
    fn count_solutions(bencher: Bencher, solver: Solver) {
        match solver {
            Solver::Iterative => bench_solver(bencher, ClassicPuzzle::count_solutions_iterative),
            Solver::Recursive => bench_solver(bencher, ClassicPuzzle::count_solutions_recursive),
        }
    }

    #[divan::bench(args = Solver::ALL)]
    fn find_solutions(bencher: Bencher, solver: Solver) {
        match solver {
            Solver::Iterative => bench_solver(bencher, ClassicPuzzle::find_solutions_iterative),
            Solver::Recursive => bench_solver(bencher, ClassicPuzzle::find_solutions_recursive),
        }
    }
}
