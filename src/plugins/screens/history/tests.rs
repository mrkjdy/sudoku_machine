use bevy::{
    asset::AssetPlugin,
    camera::NormalizedRenderTarget,
    input::{
        keyboard::{Key, KeyboardInput},
        mouse::MouseScrollUnit,
        touch::{TouchInput, TouchPhase},
        ButtonState, InputPlugin,
    },
    input_focus::InputFocusPlugin,
    picking::{
        backend::{HitData, PointerHits},
        events::{Pointer, PointerScroll},
        pointer::Location,
        DefaultPickingPlugins,
    },
    scene::ScenePlugin,
    state::app::StatesPlugin,
    text::TextPlugin,
    ui::UiGlobalTransform,
    ui_widgets::ScrollAreaPlugin,
    window::{PrimaryWindow, WindowEvent, WindowRef},
};

use super::*;
use crate::{
    plugins::{
        common::theme::{button::themed_button_plugin, focus::focus_plugin, Theme},
        nav::nav_plugin,
    },
    puzzles::{GameSession, PuzzleType},
};

fn history_app() -> (App, Entity, Entity) {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin::default(),
        ScenePlugin,
        TextPlugin,
        StatesPlugin,
        InputPlugin,
        InputFocusPlugin,
        DefaultPickingPlugins,
        ScrollAreaPlugin,
        focus_plugin,
        themed_button_plugin,
        nav_plugin,
        history_menu_plugin,
    ))
    .init_resource::<Theme>()
    .insert_state(ScreenState::History);
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    app.update();
    let world = app.world_mut();
    let list = world
        .query_filtered::<Entity, With<HistoryList>>()
        .single(world)
        .unwrap();
    world
        .entity_mut(list)
        .insert(layout(Vec2::new(100.0, 50.0), 100.0, 200.0));
    (app, window, list)
}

fn layout(center: Vec2, height: f32, content_height: f32) -> (ComputedNode, UiGlobalTransform) {
    (
        ComputedNode {
            size: Vec2::new(200.0, height),
            content_size: Vec2::new(200.0, content_height),
            inverse_scale_factor: 1.0,
            ..default()
        },
        UiGlobalTransform::from_translation(center),
    )
}

fn entry(id: u8) -> HistoryEntry {
    HistoryEntry {
        id: [id; 16],
        puzzle_type: PuzzleType::Classic,
        seed: "same seed".into(),
    }
}

#[cfg_attr(not(target_family = "wasm"), test)]
#[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
fn current_appears_once_and_the_other_rows_keep_save_order() {
    let saved = [entry(3), entry(2), entry(1)];
    for (active, expected) in [
        (Some(entry(2)), vec![2, 3, 1]),
        (None, vec![3, 2, 1]),
        (Some(entry(4)), vec![4, 3, 2, 1]),
    ] {
        let rows = history_rows(&saved, active);
        assert_eq!(
            rows.iter().map(|row| row.entry.id[0]).collect::<Vec<_>>(),
            expected
        );
        assert!(rows[0].current);
        assert!(rows[1..].iter().all(|row| !row.current));
    }
    assert!(history_rows(&[], None).is_empty());
}

#[cfg_attr(not(target_family = "wasm"), test)]
#[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
fn history_arrows_scroll_the_focused_row_into_view() {
    let (mut app, window, list) = history_app();
    let rows: Vec<_> = (0..3)
        .map(|index| {
            let row = HistoryRowData {
                entry: entry(index),
                current: index == 0,
            };
            app.world_mut()
                .spawn_scene(history_row(index as usize, &row))
                .unwrap()
                .insert((
                    ChildOf(list),
                    layout(Vec2::new(100.0, 25.0 + 50.0 * index as f32), 50.0, 50.0),
                ))
                .id()
        })
        .collect();
    let mut down = |repeat| {
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::ArrowDown,
            logical_key: Key::ArrowDown,
            state: ButtonState::Pressed,
            text: None,
            repeat,
            window,
        });
        app.update();
        app.world().resource::<InputFocus>().get()
    };
    down(false); // Back is first.
    assert_eq!(down(false), Some(rows[0]));
    assert_eq!(down(false), Some(rows[1]));
    assert_eq!(down(true), Some(rows[2]));
    assert_eq!(app.world().get::<ScrollPosition>(list).unwrap().y, 50.0);
}

#[cfg_attr(not(target_family = "wasm"), test)]
#[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
fn history_wheel_and_touch_drag_scroll_without_activating_a_row() {
    let (mut app, window, list) = history_app();
    let world = app.world_mut();
    let mut statuses = world.query_filtered::<&Text, With<HistoryStatus>>();
    assert_eq!(statuses.single(world).unwrap().0, "No saved puzzles yet.");

    app.insert_resource(ActiveGame(GameSession::from_seed(
        PuzzleType::Classic,
        "test".into(),
    )));
    app.update();
    let row = app.world().get::<Children>(list).unwrap()[0];
    let title = app.world().get::<Children>(row).unwrap()[0];
    assert_eq!(
        app.world().get::<Text>(title).unwrap().0,
        "Classic · Current\nSeed test"
    );

    let position = Vec2::new(50.0, 65.0);
    let target = NormalizedRenderTarget::Window(WindowRef::Entity(window).normalize(None).unwrap());
    app.world_mut().trigger(PointerScroll {
        entity: row,
        pointer: Pointer::new(PointerId::Mouse, Location { target, position }),
        unit: MouseScrollUnit::Pixel,
        x: 0.0,
        y: -30.0,
        hit: HitData::new(window, 0.0, None, None),
        phase: TouchPhase::Moved,
    });
    assert_eq!(app.world().get::<ScrollPosition>(list).unwrap().y, 30.0);

    let touch = |app: &mut App, phase, position| {
        let world = app.world_mut();
        let id = 1;
        let touch = TouchInput {
            phase,
            position,
            window,
            force: None,
            id,
        };
        world.write_message(touch);
        world.write_message(WindowEvent::TouchInput(touch));
        world.write_message(PointerHits::new(
            PointerId::Touch(id),
            vec![(row, HitData::new(window, 0.0, None, None))],
            0.0,
        ));
        app.update();
    };
    let moved = position - Vec2::Y * 20.0;
    touch(&mut app, TouchPhase::Started, position);
    assert_eq!(
        app.world().resource::<State<ScreenState>>().get(),
        &ScreenState::History
    );
    touch(&mut app, TouchPhase::Moved, moved);
    assert_eq!(app.world().get::<ScrollPosition>(list).unwrap().y, 50.0);
    touch(&mut app, TouchPhase::Ended, moved);
    assert_eq!(
        app.world().resource::<State<ScreenState>>().get(),
        &ScreenState::History
    );

    touch(&mut app, TouchPhase::Started, position);
    touch(&mut app, TouchPhase::Ended, position);
    assert_eq!(
        app.world().resource::<State<ScreenState>>().get(),
        &ScreenState::Game
    );
}
