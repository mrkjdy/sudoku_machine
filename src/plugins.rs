pub mod common;
pub mod fps;
mod keyboard_navigation;
pub mod nav;
pub mod puzzles;
pub mod screens;
#[cfg(any(
    all(target_family = "wasm", feature = "browser-test-ui"),
    all(not(target_family = "wasm"), feature = "native-test-ui"),
))]
pub mod test_ui;
