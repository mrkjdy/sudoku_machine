# Sudoku Machine

Sudoku Machine is built with [Rust](https://www.rust-lang.org/) and
[Bevy](https://bevyengine.org/). It will be a game that allows you to generate
and solve different Sudoku variants including the classic 9x9 puzzle, Knight,
and Full Kropki. With more to come!

I'm building this game as a way to learn Rust and Bevy, and to have a fun
project to work on in my free time. I also plan to build a web version of the
game using WebAssembly/WebGPU and make it available at https://mrkjdy.dev.

## Saving your progress

Classic Sudoku automatically saves your progress on your device. Choose
**Continue** to return to your most recently saved puzzle. Each playthrough
is saved separately, even when two puzzles use the same seed.

- Saves are local to your desktop user account or browser profile and site.
  They do not sync across devices or browsers.
- You can play different puzzles in separate windows or tabs. Avoid playing
  the same saved playthrough in more than one at a time: a later save can
  overwrite progress made in the other instance.
- Recent changes may be lost if you close the game before saving finishes,
  particularly in a browser. Clearing the site's browser data removes its saves.

## TODO

See [Issues](https://github.com/mrkjdy/sudoku_machine/issues)

## Development

### Rust toolchain

Install [rustup](https://rustup.rs/) if needed. From the repository root, run

```sh
rustup install
```

Rustup reads [rust-toolchain.toml](rust-toolchain.toml) to install the configured
Rust release series and targets, including `wasm32-unknown-unknown`. Run
`rustup install` again to pick up new patch releases in that series.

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
| `cargo runw`                                           | Build and serve the WebGL2 site in development mode at http://127.0.0.1:8000.                                                                                 |
| `cargo runww`                                          | Build and serve the WebGPU site in development mode at http://127.0.0.1:8000.                                                                                 |

If `cargo rund` cannot resolve `bevy_dylib` after a Bevy upgrade, run
`cargo info bevy_dylib@<locked Bevy version>` to refresh Cargo's registry
entry, then retry. Use the `bevy` version in [Cargo.lock](Cargo.lock).

#### Note about running Wasm

`cargo runww` is shorthand for `cargo xtask wasm site serve` (WebGPU).
`cargo runw` passes `--webgl` to select WebGL2. Both commands build with
Cargo's development profile and serve the site on the loopback interface.
Add `--release` to serve a release build. Open
[http://127.0.0.1:8000](http://127.0.0.1:8000) in a browser that
supports the selected backend after the server starts. Press Ctrl+C to stop it.
The server logs each request's timestamp, client address, method, path,
response status, and handler time in the terminal.

For WebGL2 testing on a phone connected to the same network, run

```sh
cargo runw --host 0.0.0.0
```

Open `http://<computer-LAN-IP>:8000` on the phone. For WebGPU over the LAN,
use HTTPS with a PEM certificate and private key for the IP or hostname
you open. The phone must trust the certificate.

```sh
cargo runww --host 0.0.0.0 --tls cert.pem key.pem
```

Open `https://<computer-LAN-IP>:8000` or use the LAN hostname on the certificate.

In landscape, the browser game uses `100lvh`, the height available with the
browser toolbar collapsed. On iPhone Safari, if the toolbar opens after
rotation, tap the Page Menu button beside the address, then More (…) and Hide
Toolbar. You can also swipe up in either side gutter to scroll the page.
Portrait follows the visible viewport at `100dvh` without gutters.

To prepare a local WebGPU site with the development profile, run

```sh
cargo xtask wasm site build
```

The `site build` and `site serve` commands install the `wasm-bindgen` CLI
version from `Cargo.lock` as needed. `site build` prints the absolute path to
a fresh WebGPU site under `target/wasm-site/`. Serve that directory as the
web root. Use `cargo xtask wasm site build --release` to reproduce the release
ZIP's build for integration tests or startup benchmarks. Both commands
accept `--features <features>` to enable extra Cargo features.

### Choosing a test

Choose the smallest test that covers the behavior you changed.

- Use a plain Rust test for puzzle rules and focused Bevy behavior that can
  run natively. See the [classic grid neighbor tests](src/puzzles/classic/grid.rs)
  and the [keyboard navigation tests](src/plugins/nav.rs). Run them with
  `cargo test`.
- Use `#[wasm_bindgen_test]` for focused behavior that needs Wasm execution or
  browser APIs. See the [clipboard retry tests](src/plugins/common/clipboard.rs)
  and the [Wasm test commands](#browser-tests-for-wasm).
- Use a component Gherkin scenario for a player-visible outcome within one
  screen or widget. The [rejected seed paste scenario](xtask/tests/integration/features/seed_field.feature)
  checks that the seed field stays editable when a clipboard read is rejected.
- Use an end-to-end Gherkin scenario when the check needs the packaged game,
  platform input, and the full player flow. The [seeded gameplay scenario](xtask/tests/integration/features/seeded_gameplay.feature)
  starts a puzzle with a known seed, enters a digit, and returns Home with Escape.

Run Gherkin scenarios with the
[packaged browser integration suite](#packaged-browser-integration-tests) or
the [native desktop integration suite](#native-desktop-integration-tests).
Assert observable UI state such as the current screen, field text, or focus.
Use screenshots or UI snapshots to diagnose failures.

### Benchmarking puzzles

Run `cargo bench --locked --bench puzzles` on each revision you want to compare,
using the same machine and Rust toolchain. The `classic::fixed_duration` groups run
fixed-board and generation benchmarks with a 10-second minimum per case.
The `classic::fixed_samples::corpus` solver cases each measure one solve on each
of the same 10,000 boards from [the Classic solver fixture](benches/fixtures/classic_solver_corpus.txt).
The file stores one board per line in row order, with `0` for empty cells.
The solver cases load the same boards across revisions and copy their inputs
outside the timed solves. If the fixture is missing or malformed, the first
corpus case rebuilds it from the same deterministic seed sequence before
timing begins. The generation benchmarks use fixed seed strings and time
generation itself.

To run each benchmark case once as a smoke check, use the following command.

```sh
cargo test --locked --bench puzzles -- --test
```

The smoke check also loads the fixture. To refresh it with the current
generator, remove the file and run the smoke check.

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

#### Packaged browser integration tests

From the repository root, use the runner's default backend, currently `browser`.

```sh
cargo int
```

Use `cargo intb` to select the browser explicitly. Pass options directly to
the alias.

```sh
cargo intb --headed
cargo intb --tags '@browser'
```

The first command shows the Chrome window. The second runs only scenarios
tagged `@browser`. The runner stages and serves the WebGPU release with
`browser-test-ui` once per run. It uses the same Chrome for Testing setup and
`CHROME_FOR_TESTING_VERSION` override as `cargo testww`, with a fresh browser
session for each scenario.

Use `@browser` for scenarios that require a browser and `@native` for
scenarios that require the desktop game. Omit both platform tags for scenarios
that work on either platform. Each runner respects the platform tags when
selecting scenarios with `--name` or `--tags`.

Screenshots are saved under `target/browser-integration/`. The runner prints
each checkpoint screenshot path and captures `failure.png` before closing
Chrome if a step fails. Cucumber reports the failed step with the expected
and observed UI state for a failed assertion.

GitHub Actions runs both integration suites on every push to `main` and in the
[Pre-submit integration tests workflow](.github/workflows/presubmit-integration-tests.yaml)
for PRs with the `requires:integration-tests` label. Each optional PR workflow
has its own Actions run and reports its jobs as PR checks. Adding a label can
queue a fresh run for an extra whose label is already present, while its current
run continues. When the browser suite fails, it uploads available screenshots
in a `browser-integration-screenshots-*` artifact.

#### Running an ad hoc browser flow

From the repository root, write a temporary `.feature` file using the
[shared Rust steps](xtask/tests/integration/steps.rs) or
[browser-specific steps](xtask/tests/integration/browser/steps.rs). Pass a quoted
glob to `--input` so Cucumber selects the temporary feature file.

```sh
(
  scenario_dir=$(mktemp -d) || exit 1
  trap 'rm -r -- "$scenario_dir"' EXIT

  cat > "$scenario_dir/new_puzzle.feature" <<'EOF'
Feature: Open New Puzzle from Home
  Scenario: Choose New Puzzle
    Given the game is open on Home
    When I choose New Puzzle
    Then the New Puzzle screen is shown
EOF

  cargo intb --input "$scenario_dir/*.feature"
)
```

#### Reading the live UI from WebDriver

Run `cargo xtask wasm site serve --release --features browser-test-ui` and wait
for the game to load. In a WebDriver async script, import `/sudoku_machine.js`
and await `brpRequest(method, params)`. It resolves to the BRP result after the
frame's input, screen, and layout updates. It supports `world.query` and
`world.get_resources` and rejects other methods. The standard release omits
this export. [Bevy Remote Protocol reference](https://docs.rs/bevy_remote/0.20.1/bevy_remote/)

```js
const { brpRequest } = await import("/sudoku_machine.js");
const ui = "sudoku_machine::plugins::test_ui::";
const control = ui + "UiControl";
const bounds = ui + "UiBounds";
const rows = await brpRequest("world.query", {
    data: { components: [control, bounds] },
    strict: true,
});
const newPuzzle = rows.find(({ components }) => components[control] === "NewPuzzle");
```

Pass the full type path as `{ resource: typePath }` to `world.get_resources`
and read the response's `value` field.

| Resource type path | Value |
| --- | --- |
| `bevy_state::state::resources::State<sudoku_machine::plugins::screens::ScreenState>` | `Home`, `NewPuzzle`, `History`, or `Game` |
| `bevy_input_focus::InputFocus` | Compare `current_focus` with the query row's `entity`. A null or unmatched entity means no control or cell has focus. |

- `UiControl` identifies `Continue`, `NewPuzzle`, `History`, `Back`,
  `PuzzleType`, `SeedInput`, `Start`, `Pause`, and `PuzzleInfo`. The Game
  dialog exposes `CopySeed` and `ClosePuzzleInfo`. An open
  dropdown's options use `{ PuzzleTypeOption: index }`, where the index is
  the zero-based puzzle type value.
- Select `SeedInputValue` from the same module to read the editable seed
  string. With Puzzle info open, query `bevy_ui::widget::text::Text` with a
  `filter.with` on `sudoku_machine::plugins::test_ui::GameSeedLabel`.
- Query `sudoku_machine::plugins::common::bundles::puzzle_cell::PuzzleCellPosition`
  to find cells on the active board by zero-based `row` and `col`. For cell
  text, query `Text` and `bevy_ecs::hierarchy::ChildOf` with a `filter.with`
  on `PuzzleCellValue` from the same module as `PuzzleCellPosition`. Match
  the `ChildOf` value to the cell row's `entity`.

`UiBounds` is present on visible controls and cells with nonzero layout size
after Bevy loads the UI fonts. Its `left`, `top`, `right`, and `bottom` edges
are physical pixels measured from the top-left corner of the canvas or window.
Before a browser click, query the current bounds and read the canvas's
`getBoundingClientRect()`. Convert the bounds' center
to WebDriver viewport coordinates by multiplying x by `rect.width / canvas.width`
and y by `rect.height / canvas.height`, then adding `rect.left` and `rect.top`.
Recheck the bounds after moving the pointer and move again if the target shifted.

### Native desktop integration tests

Run the shared seed-field paste and seeded gameplay scenarios from a graphical
desktop session.

```sh
cargo intn
```

`cargo int --backend native` selects the same backend. The runner builds the
game with `native-test-ui` once and launches a fresh executable for each
scenario. The window starts hidden. Run `cargo intn --headed` to show it.
The runner waits for Bevy Remote Protocol on loopback and drives the game
through Bevy's input systems.

The runner saves the game log, `checkpoint.json`, and `checkpoint.png` under
`target/native-integration/`. It renders screenshots offscreen when the
window is hidden. On a failed step, Cucumber reports the step and any
observed state from the assertion. The runner also attempts to save
`failure.json` and `failure.png` before stopping the game. Use the
[shared Rust steps](xtask/tests/integration/steps.rs) and a quoted
`--input` glob to run an ad hoc scenario on desktop.

The GitHub Actions native job uses Xvfb and Mesa's software Vulkan renderer.
On failure it uploads the game logs, JSON snapshots, and screenshots in a
`native-integration-diagnostics-*` artifact.

#### Reading and driving the live UI on desktop

Start the native game with the test hook enabled.

```sh
cargo run --locked --features native-test-ui
```

This build creates a hidden window in the desktop session and serves JSON-RPC
over HTTP at `127.0.0.1:15702`. Set `SUDOKU_MACHINE_TEST_HEADED=1` to show
the window or `SUDOKU_MACHINE_TEST_PORT` to use a different loopback port.
When launching the compiled binary directly from the checkout, set
`BEVY_ASSET_ROOT` to the repository root so Bevy finds `assets/`.

The desktop hook exposes the same `world.query` and `world.get_resources`
snapshot. Send requests to the endpoint with an ID and read the `result` field.

```sh
curl http://127.0.0.1:15702/ --json '{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "world.get_resources",
  "params": {
    "resource": "bevy_state::state::resources::State<sudoku_machine::plugins::screens::ScreenState>"
  }
}'
```

| Native method | Params |
| --- | --- |
| `test.status` | Omit `params` to get the game process ID. |
| `test.click` | `{ "x": 100, "y": 200 }` in window-relative physical pixels. Use the center of the target's `UiBounds`. |
| `test.type_text` | `{ "text": "test" }` to type into the focused control. |
| `test.set_clipboard_text` | `{ "text": "test" }` to supply paste text for this game process. |
| `test.press_paste` | Omit `params` to press Command+V on macOS or Ctrl+V elsewhere. |
| `test.press_escape` | Omit `params` to press and release Escape. |
| `test.screenshot` | `{ "name": "checkpoint" }` or `{ "name": "failure" }` to request a PNG in `SUDOKU_MACHINE_TEST_ARTIFACT_DIR` when that directory is configured. |

Input calls queue Bevy window events. Poll the snapshot for the expected UI
state after submitting input.

### GitHub Actions

See [Dependency review](.github/actions.md#dependency-review) to investigate a failed check.
When changing workflows, follow the [action update and lockfile guide](.github/actions.md#updating-actions).

### Release versioning

Sudoku Machine versions describe changes to the game. Use `feat:` for
player-facing features, which bump the minor version even in `0.x`, and
`fix:` for bug fixes, which bump the patch version. Use `refactor:` for
internal Rust API changes. Release-plz skips Rust API compatibility checks
for the game package.

Reserve Conventional Commits breaking-change markers for player-facing
incompatibilities. If a release makes an existing save unusable or makes a
shared puzzle seed generate a different puzzle, include a `BREAKING CHANGE:`
footer in the squash commit. Explain the impact and any migration or workaround
in the release notes. Check save compatibility with existing saves and seed
compatibility with the fixed-seed tests when changing those formats or their
behavior.

### License Information

All source code in this repository is licensed under the **MIT License**. See
the [LICENSE.txt](LICENSE.txt) file for details.

#### Fonts

The fonts located in `assets/fonts/` are licensed under the **SIL Open Font
License (OFL)**. For more information, see
[`assets/fonts/LICENSE-OpenFont.txt`](assets/fonts/LICENSE-OpenFont.txt)
