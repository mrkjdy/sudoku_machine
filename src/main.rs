#[cfg(not(target_family = "wasm"))]
use bevy::window::WindowMode;
#[cfg(target_family = "wasm")]
use bevy::window::WindowResizeConstraints;
use bevy::{
    asset::{AssetMetaCheck, AssetPlugin},
    input_focus::{pointer_focus::PointerFocusPlugin, InputDispatchPlugin},
    prelude::*,
    window::PresentMode,
};
#[cfg(debug_assertions)]
use sudoku_machine::plugins::fps;
use sudoku_machine::{
    plugins::{
        common::{svg, theme},
        nav, puzzles, screens,
    },
    APP_TITLE,
};

fn main() {
    let window = Window {
        title: APP_TITLE.into(),
        present_mode: PresentMode::AutoVsync,
        #[cfg(not(target_family = "wasm"))]
        mode: WindowMode::BorderlessFullscreen(MonitorSelection::Primary),
        // Let the canvas follow the visible area when a software keyboard leaves less than 120px.
        #[cfg(target_family = "wasm")]
        resize_constraints: WindowResizeConstraints {
            min_height: 1.0,
            ..default()
        },
        // Tells bevy to use the system theme
        window_theme: None,
        // Tells Wasm to resize the window according to the available canvas
        fit_canvas_to_parent: true,
        // Tells Wasm not to override default event handling, like F5, Ctrl+R etc.
        prevent_default_event_handling: false,
        ..default()
    };
    #[cfg(all(not(target_family = "wasm"), feature = "native-test-ui"))]
    let window = sudoku_machine::plugins::test_ui::native::test_window(window);

    App::new()
        .add_plugins(
            DefaultPlugins
                .build()
                // TODO(#166): Restore Bevy dispatch when it preserves focus for each key in order.
                .disable::<InputDispatchPlugin>()
                // The game sends AcquireFocus before activation and filters non-primary presses.
                .disable::<PointerFocusPlugin>()
                .set(AssetPlugin {
                    // All assets use loader defaults. Skip metadata requests in the browser.
                    meta_check: AssetMetaCheck::Never,
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(window),
                    ..default()
                }),
        )
        .add_plugins((
            theme::theme_plugin,
            svg::svg_plugin,
            screens::screen_plugin,
            nav::nav_plugin,
            puzzles::persistence_plugin,
            #[cfg(any(
                all(target_family = "wasm", feature = "browser-test-ui"),
                all(not(target_family = "wasm"), feature = "native-test-ui"),
            ))]
            sudoku_machine::plugins::test_ui::test_ui_plugin,
            #[cfg(all(target_family = "wasm", feature = "browser-test-ui"))]
            sudoku_machine::plugins::test_ui::browser::browser_test_ui_plugin,
            #[cfg(all(not(target_family = "wasm"), feature = "native-test-ui"))]
            sudoku_machine::plugins::test_ui::native::native_test_ui_plugin,
            #[cfg(debug_assertions)]
            fps::fps_plugin,
        ))
        .run();
}
