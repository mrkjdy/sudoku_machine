#[cfg(all(target_family = "wasm", feature = "browser-test-ui"))]
pub mod browser_test_ui;
pub mod common;
pub mod fps;
mod keyboard_navigation;
pub mod nav;
pub mod puzzles;
pub mod screens;
