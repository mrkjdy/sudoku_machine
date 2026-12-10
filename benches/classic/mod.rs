mod corpus;
mod fixed_duration;
mod fixed_samples;

#[derive(Clone, Copy, Debug)]
enum Solver {
    Iterative,
    Recursive,
}

impl Solver {
    const ALL: [Self; 2] = [Self::Iterative, Self::Recursive];
}
