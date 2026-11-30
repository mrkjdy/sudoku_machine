# Sudoku Machine

Sudoku Machine is built with [Rust](https://www.rust-lang.org/) and
[Bevy](https://bevyengine.org/). It will be a game that allows you to generate
and solve different Sudoku variants including the classic 9x9 puzzle, Knight,
and Full Kropki. With more to come!

I'm building this game as a way to learn Rust and Bevy, and to have a fun
project to work on in my free time. I also plan to build a web version of the
game using WebAssembly/WebGPU and make it available at https://mrkjdy.dev.

## TODO

See [Issues](https://github.com/mrkjdy/sudoku_machine/issues)

## Development

### Rust toolchain

Install [rustup](https://rustup.rs/) if needed. From the repository root, run

```sh
rustup install
```

Rustup reads [rust-toolchain.toml](rust-toolchain.toml) to install the pinned
Rust version and configured targets, including `wasm32-unknown-unknown`.

See [.cargo/config.toml](.cargo/config.toml) for a list of useful aliases!

### Running Sudoku Machine

On Debian or Ubuntu, install `libasound2-dev`, `libudev-dev`, and
`libwayland-dev` before building the native app.

There are several ways to run the game locally:

| Command                                                | Description                                                                                                                                                 |
| ------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `cargo run`                                            | Run the game in debug mode.                                                                                                                                 |
| `cargo run --release`                                  | Run the game in release mode.                                                                                                                               |
| `cargo rund`                                           | Run the game with Bevy's dynamic linking enabled. See the [docs](https://bevy.org/learn/quick-start/getting-started/setup/#dynamic-linking).                |
| `cargo runw`[<sup>\*</sup>](#note-about-running-wasm)  | Run the game for the wasm32-unknown-unknown target. Uses WebGL2.                                                                                            |
| `cargo runww`[<sup>\*</sup>](#note-about-running-wasm) | Run the game for the wasm32-unknown-unknown target with Bevy's WebGPU feature enabled. See the [docs](https://docs.rs/bevy/latest/bevy/#optional-features). |

If `cargo rund` cannot resolve `bevy_dylib` after a Bevy upgrade, run
`cargo info bevy_dylib@<locked Bevy version>` to refresh Cargo's registry
entry, then retry. Use the `bevy` version in [Cargo.lock](Cargo.lock).

#### Note about running Wasm

These commands use [`wasm-bindgen-cli`](https://github.com/wasm-bindgen/wasm-bindgen) and [`wasm-server-runner`](https://github.com/jakobhellermann/wasm-server-runner). You can install them with:

```bash
cargo install -f wasm-bindgen-cli@<wasm-bindgen version> wasm-server-runner
```

Check the version of `wasm-bindgen` installed in [Cargo.lock](Cargo.lock) to determine which version of `wasm-bindgen-cli` to install. It's important to reinstall `wasm-server-runner` when updating `wasm-bindgen-cli` because `wasm-server-runner` builds using your installed version of `wasm-bindgen`.

### Browser tests for Wasm

Follow the [Rust toolchain setup](#rust-toolchain) to install the Wasm target,
then run

```sh
cargo testww
```

This is shorthand for `cargo xtask wasm test`, which runs the suite with
WebGPU. Use `cargo xtask wasm test --webgl` to test with WebGL2.

The test command installs the `wasm-bindgen-test-runner` that matches
`wasm-bindgen` in `Cargo.lock` and caches it under `target/wasm-bindgen-cli/`.
It uses the current
[Chrome for Testing Stable](https://googlechromelabs.github.io/chrome-for-testing/)
release and its matching ChromeDriver. It logs the exact version and caches
the pair under `target/chrome-for-testing/`. Set `CHROME_FOR_TESTING_VERSION`
to the version from the log to reproduce a run with that pair.

Run `cargo xtask wasm info` to see the selected versions without installing
tools. Add `--json` for machine-readable output.

Run `cargo xtask wasm install` to preload `wasm-bindgen`, the test runner, and
the Chrome pair. It prints their absolute paths as JSON. Use `--no-browser`
to install just the two Wasm binaries.

The clipboard test runs in headless Chrome with a simulated clipboard. It checks
that a rejected write stays queued and is retried on the next pointer release.

### License Information

All source code in this repository is licensed under the **MIT License**. See
the [LICENSE.txt](LICENSE.txt) file for details.

#### Fonts

The fonts located in `assets/fonts/` are licensed under the **SIL Open Font
License (OFL)**. For more information, see
[`assets/fonts/LICENSE-OpenFont.txt`](assets/fonts/LICENSE-OpenFont.txt)
