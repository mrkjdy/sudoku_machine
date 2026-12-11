mod screenshots;

use std::{collections::VecDeque, env, net::Ipv4Addr, num::NonZeroU16};

use bevy::{
    ecs::message::MessageUpdateSystems,
    input::{
        keyboard::{Key, KeyboardInput, NativeKeyCode},
        mouse::MouseButtonInput,
        ButtonState,
    },
    picking::PickingSystems,
    prelude::*,
    window::{CursorMoved, PrimaryWindow, WindowCloseRequested, WindowEvent, WindowMode},
};
use bevy_remote::{
    error_codes::INVALID_PARAMS,
    http::{RemoteHttpPlugin, DEFAULT_PORT},
    BrpError, BrpResult, RemoteMethodSystemId, RemoteMethods,
};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::Value;

use crate::plugins::common::clipboard::ClipboardResource;

pub fn test_window(mut window: Window) -> Window {
    window.mode = WindowMode::Windowed;
    window.resolution = (1024, 900).into();
    window.visible = env::var_os("SUDOKU_MACHINE_TEST_HEADED").is_some_and(|value| value == "1");
    window
}

pub fn native_test_ui_plugin(app: &mut App) {
    let port = env::var_os("SUDOKU_MACHINE_TEST_PORT").map_or(DEFAULT_PORT, |value| {
        value
            .to_str()
            .and_then(|value| value.parse::<NonZeroU16>().ok())
            .expect("SUDOKU_MACHINE_TEST_PORT must be a port number between 1 and 65535")
            .get()
    });
    app.add_plugins(
        RemoteHttpPlugin::default()
            .with_address(Ipv4Addr::LOCALHOST)
            .with_port(port),
    )
    .init_resource::<TestInputQueue>()
    .add_systems(
        First,
        inject_input
            .after(MessageUpdateSystems)
            .before(PickingSystems::Input),
    );
    screenshots::install(app);

    let world = app.world_mut();
    let test_methods = [
        ("test.status", world.register_system(status)),
        ("test.click", world.register_system(click)),
        ("test.type_text", world.register_system(type_text)),
        (
            "test.set_clipboard_text",
            world.register_system(set_clipboard_text),
        ),
        ("test.press_paste", world.register_system(press_paste)),
        ("test.press_escape", world.register_system(press_escape)),
        ("test.close_window", world.register_system(close_window)),
    ];
    let mut methods = world.resource_mut::<RemoteMethods>();
    for (name, handler) in test_methods {
        methods.insert(name, RemoteMethodSystemId::Instant(handler));
    }
}

#[derive(Resource, Default)]
struct TestInputQueue(VecDeque<TestInput>);

enum TestInput {
    MovePointer(Vec2),
    MouseButton(ButtonState),
    Text(String),
    Paste,
    Escape,
}

#[derive(Deserialize)]
struct ClickParams {
    x: f32,
    y: f32,
}

#[derive(Deserialize)]
struct TextParams {
    text: String,
}

fn status(_: In<Option<Value>>) -> BrpResult {
    Ok(serde_json::json!({ "pid": std::process::id() }))
}

fn params<T: DeserializeOwned>(value: Option<Value>) -> BrpResult<T> {
    serde_json::from_value(value.unwrap_or_default()).map_err(|error| BrpError {
        code: INVALID_PARAMS,
        message: error.to_string(),
        data: None,
    })
}

fn click(In(value): In<Option<Value>>, mut queue: ResMut<TestInputQueue>) -> BrpResult {
    let ClickParams { x, y } = params(value)?;
    queue.0.extend([
        TestInput::MovePointer(Vec2::new(x, y)),
        TestInput::MouseButton(ButtonState::Pressed),
        TestInput::MouseButton(ButtonState::Released),
    ]);
    Ok(Value::Null)
}

fn type_text(In(value): In<Option<Value>>, mut queue: ResMut<TestInputQueue>) -> BrpResult {
    let TextParams { text } = params(value)?;
    queue.0.push_back(TestInput::Text(text));
    Ok(Value::Null)
}

fn set_clipboard_text(
    In(value): In<Option<Value>>,
    mut clipboard: ResMut<ClipboardResource>,
) -> BrpResult {
    let TextParams { text } = params(value)?;
    clipboard.set_test_paste_text(text);
    Ok(Value::Null)
}

fn press_paste(_: In<Option<Value>>, mut queue: ResMut<TestInputQueue>) -> BrpResult {
    queue.0.push_back(TestInput::Paste);
    Ok(Value::Null)
}

fn press_escape(_: In<Option<Value>>, mut queue: ResMut<TestInputQueue>) -> BrpResult {
    queue.0.push_back(TestInput::Escape);
    Ok(Value::Null)
}

fn close_window(
    _: In<Option<Value>>,
    window: Single<Entity, With<PrimaryWindow>>,
    mut requests: MessageWriter<WindowCloseRequested>,
) -> BrpResult {
    requests.write(WindowCloseRequested { window: *window });
    Ok(Value::Null)
}

fn inject_input(
    mut queue: ResMut<TestInputQueue>,
    mut windows: Query<(Entity, &mut Window), With<PrimaryWindow>>,
    mut window_events: MessageWriter<WindowEvent>,
    mut cursor_moves: MessageWriter<CursorMoved>,
    mut mouse_buttons: MessageWriter<MouseButtonInput>,
    mut keyboard: MessageWriter<KeyboardInput>,
) {
    if queue.0.is_empty() {
        return;
    }
    let Ok((entity, mut window)) = windows.single_mut() else {
        return;
    };
    // Mirror Winit's typed and aggregate messages. Give picking a frame to
    // update the hover target and process each button edge.
    match queue.0.pop_front().expect("an input is queued") {
        TestInput::MovePointer(physical_position) => {
            let position = physical_position / window.scale_factor();
            let delta = window.cursor_position().map(|previous| position - previous);
            window.set_cursor_position(Some(position));
            let moved = CursorMoved {
                window: entity,
                position,
                delta,
            };
            cursor_moves.write(moved.clone());
            window_events.write(WindowEvent::CursorMoved(moved));
        }
        TestInput::MouseButton(state) => {
            let button = MouseButtonInput {
                button: MouseButton::Left,
                state,
                window: entity,
            };
            mouse_buttons.write(button);
            window_events.write(WindowEvent::MouseButtonInput(button));
        }
        TestInput::Text(text) => {
            for character in text.chars() {
                let character = character.to_string().into();
                write_key(
                    &mut keyboard,
                    &mut window_events,
                    KeyboardInput {
                        window: entity,
                        key_code: KeyCode::Unidentified(NativeKeyCode::Unidentified),
                        logical_key: Key::Character(character),
                        text: None,
                        state: ButtonState::Pressed,
                        repeat: false,
                    },
                );
            }
        }
        TestInput::Paste => {
            let (key_code, logical_key) = if cfg!(target_os = "macos") {
                (KeyCode::SuperLeft, Key::Super)
            } else {
                (KeyCode::ControlLeft, Key::Control)
            };
            let modifier = KeyboardInput {
                window: entity,
                key_code,
                logical_key,
                text: None,
                state: ButtonState::Pressed,
                repeat: false,
            };
            write_key_event(&mut keyboard, &mut window_events, modifier.clone());
            write_key(
                &mut keyboard,
                &mut window_events,
                KeyboardInput {
                    window: entity,
                    key_code: KeyCode::KeyV,
                    logical_key: Key::Character("v".into()),
                    text: None,
                    state: ButtonState::Pressed,
                    repeat: false,
                },
            );
            write_key_event(
                &mut keyboard,
                &mut window_events,
                KeyboardInput {
                    state: ButtonState::Released,
                    ..modifier
                },
            );
        }
        TestInput::Escape => write_key(
            &mut keyboard,
            &mut window_events,
            KeyboardInput {
                window: entity,
                key_code: KeyCode::Escape,
                logical_key: Key::Escape,
                text: None,
                state: ButtonState::Pressed,
                repeat: false,
            },
        ),
    }
}

fn write_key(
    keyboard: &mut MessageWriter<KeyboardInput>,
    window_events: &mut MessageWriter<WindowEvent>,
    mut event: KeyboardInput,
) {
    if let Key::Character(text) = &event.logical_key {
        event.text = Some(text.clone());
    }
    write_key_event(keyboard, window_events, event.clone());
    event.state = ButtonState::Released;
    event.text = None;
    write_key_event(keyboard, window_events, event);
}

fn write_key_event(
    keyboard: &mut MessageWriter<KeyboardInput>,
    window_events: &mut MessageWriter<WindowEvent>,
    event: KeyboardInput,
) {
    keyboard.write(event.clone());
    window_events.write(WindowEvent::KeyboardInput(event));
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{reflect::TypePath, window::WindowResolution};
    use bevy_remote::builtin_methods::process_remote_query_request;
    use serde_json::json;

    use crate::plugins::test_ui::{test_ui_plugin, GameSeedLabel};

    #[test]
    fn snapshot_can_query_a_component_before_its_screen_spawns() {
        let mut app = App::new();
        app.add_plugins(test_ui_plugin);

        let params = json!({
            "data": { "components": [Text::type_path()] },
            "filter": { "with": [GameSeedLabel::type_path()] },
            "strict": true,
        });
        let rows = process_remote_query_request(In(Some(params)), app.world_mut()).unwrap();
        assert_eq!(rows, json!([]));
    }

    fn frame_messages<M: Message>(app: &App) -> Vec<&M> {
        app.world()
            .resource::<Messages<M>>()
            .iter_current_update_messages()
            .collect()
    }

    #[test]
    fn click_converts_coordinates_and_separates_pointer_events_by_frame() {
        let mut app = App::new();
        app.init_resource::<TestInputQueue>()
            .add_message::<WindowEvent>()
            .add_message::<CursorMoved>()
            .add_message::<MouseButtonInput>()
            .add_message::<KeyboardInput>()
            .add_systems(First, inject_input.after(MessageUpdateSystems));

        let mut window = Window {
            resolution: WindowResolution::new(1024, 900).with_scale_factor_override(2.0),
            ..default()
        };
        window.set_cursor_position(Some(Vec2::new(20.0, 10.0)));
        let window = app.world_mut().spawn((window, PrimaryWindow)).id();
        let click = app.world_mut().register_system(click);
        app.world_mut()
            .run_system_with(click, Some(json!({ "x": 200, "y": 100 })))
            .unwrap()
            .unwrap();

        app.update();
        let moved = CursorMoved {
            window,
            position: Vec2::new(100.0, 50.0),
            delta: Some(Vec2::new(80.0, 40.0)),
        };
        assert_eq!(frame_messages::<CursorMoved>(&app), [&moved]);
        assert!(frame_messages::<MouseButtonInput>(&app).is_empty());
        assert_eq!(
            frame_messages::<WindowEvent>(&app),
            [&WindowEvent::CursorMoved(moved)],
        );
        let window_state = app.world().get::<Window>(window).unwrap();
        assert_eq!(window_state.cursor_position(), Some(Vec2::new(100.0, 50.0)));
        assert_eq!(
            window_state.physical_cursor_position(),
            Some(Vec2::new(200.0, 100.0)),
        );

        for state in [ButtonState::Pressed, ButtonState::Released] {
            app.update();
            let button = MouseButtonInput {
                window,
                button: MouseButton::Left,
                state,
            };
            assert!(frame_messages::<CursorMoved>(&app).is_empty());
            assert_eq!(frame_messages::<MouseButtonInput>(&app), [&button]);
            assert_eq!(
                frame_messages::<WindowEvent>(&app),
                [&WindowEvent::MouseButtonInput(button)],
            );
        }

        app.update();
        assert!(frame_messages::<WindowEvent>(&app).is_empty());
    }
}
