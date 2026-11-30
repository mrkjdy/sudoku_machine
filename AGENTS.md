# Sudoku Machine

Sudoku Machine is a Rust and Bevy game that targets native desktops and the browser through WebAssembly.

## Where to work

- Keep puzzle rules, generation, and solving in [`src/puzzles/`](src/puzzles/). The Bevy app is wired up in [`src/main.rs`](src/main.rs). Screens, input, and shared UI live in [`src/plugins/`](src/plugins/).
- Seed strings let players recreate puzzles. When changing the generator or its randomness, check the fixed-seed tests. If a change makes an existing seed produce a different puzzle, call that out. Generated classic puzzles should still have exactly one solution.
- Follow the existing platform guards for browser and native code. Check both targets when changing shared code that uses platform APIs.

## Verification

- Use the toolchain pinned in [`rust-toolchain.toml`](rust-toolchain.toml). For Rust changes, run `cargo fmt --all --check`, `cargo clippy -- -D warnings`, and `cargo test` as applicable.
- Use the [README](README.md#development) for local setup and browser testing. See [`.cargo/config.toml`](.cargo/config.toml) for Cargo aliases and the [reusable CI workflow](.github/workflows/reusable-ci.yaml) for current CI commands, including Wasm checks.
- For changes that may affect puzzle generation or solver performance, use the existing benchmarks in [`benches/`](benches/) with `cargo bench`.

## Git and pull requests

Use read-only Git commands as needed. Mark handles staging, commits, branch creation and switching, pushes, merges, and opening or updating pull requests unless he explicitly asks you to do one of those actions for the current task.
