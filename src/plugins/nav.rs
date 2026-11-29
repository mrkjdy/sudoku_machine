use crate::plugins::screens::ScreenState;
use bevy::{
    ecs::message::Messages,
    input::{keyboard::Key, keyboard::KeyboardInput, ButtonState, InputSystems},
    input_focus::{FocusCause, InputFocus, InputFocusSystems},
    picking::{
        events::{Pointer, Press},
        Pickable,
    },
    prelude::*,
    ui_widgets::{Activate, ActivateOnPress, Button as WidgetButton},
};

use super::common::{
    bundles::puzzle_cell::puzzle_cell_input_system,
    svg::{icon_label, SvgIcon},
    theme::{
        button::is_non_primary_activation,
        focus::EscapeHandled,
        node::{ThemedBackgroundColor, ThemedBorderColor, ThemedBorderRadius, ThemedBorderRect},
    },
};

pub fn nav_plugin(app: &mut App) {
    app.init_resource::<InputFocus>()
        .add_message::<EscapeHandled>()
        .add_systems(Startup, nav_setup)
        .add_systems(Update, nav_visibility_system)
        .add_systems(
            PreUpdate,
            (focus_history_back, focus_game_buttons)
                .after(InputSystems)
                .before(InputFocusSystems::Dispatch),
        )
        .add_systems(Update, nav_escape_system.after(puzzle_cell_input_system));
}

#[derive(Component)]
#[require(
    Button,
    ThemedBackgroundColor,
    ThemedBorderColor,
    ThemedBorderRadius,
    ThemedBorderRect,
    Visibility
)]
pub struct NavButton;

#[derive(Component)]
#[require(WidgetButton, ActivateOnPress)]
pub(super) struct BackButton;

#[derive(Component)]
#[require(WidgetButton, ActivateOnPress)]
pub(super) struct PauseButton;

#[derive(Component)]
#[require(WidgetButton, ActivateOnPress)]
pub(super) struct SeedButton;

fn nav_setup(mut commands: Commands) {
    commands
        .spawn((
            BackButton,
            GlobalZIndex(1),
            Visibility::Hidden,
            nav_button_bundle(
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(20.0),
                    top: Val::Px(20.0),
                    width: Val::Px(80.0),
                    height: Val::Px(60.0),
                    ..default()
                },
                "icons/back.svg",
                "Back",
            ),
        ))
        .observe(go_back);
}

pub(super) fn nav_button_bundle(
    mut node: Node,
    icon: &'static str,
    label: &'static str,
) -> impl Bundle {
    node.justify_content = JustifyContent::Center;
    node.align_items = AlignItems::Center;
    (
        NavButton,
        node,
        children![
            (
                SvgIcon::new(icon),
                Pickable::IGNORE,
                Node {
                    width: Val::Px(40.0),
                    height: Val::Px(40.0),
                    ..default()
                },
            ),
            icon_label(label),
        ],
    )
}

fn nav_visibility_system(
    mut button: Single<(Entity, &mut Visibility), With<BackButton>>,
    mut input_focus: ResMut<InputFocus>,
    screen_state: Res<State<ScreenState>>,
) {
    let visibility = match screen_state.get() {
        ScreenState::NewPuzzle | ScreenState::History => Visibility::Visible,
        ScreenState::Game | ScreenState::Home => Visibility::Hidden,
    };
    button.1.set_if_neq(visibility);
    if visibility == Visibility::Hidden && input_focus.get() == Some(button.0) {
        input_focus.clear();
    }
}

pub(super) fn go_back(
    activation: On<Activate>,
    presses: Option<Res<Messages<Pointer<Press>>>>,
    screen: Res<State<ScreenState>>,
    pause_button: Query<(), With<PauseButton>>,
    mut next_screen: ResMut<NextState<ScreenState>>,
) {
    let available = match screen.get() {
        ScreenState::Game => pause_button.contains(activation.entity),
        ScreenState::NewPuzzle | ScreenState::History => !pause_button.contains(activation.entity),
        ScreenState::Home => false,
    };
    if available && !is_non_primary_activation(activation.entity, presses.as_deref()) {
        NextState::set_if_neq(&mut next_screen, ScreenState::Home);
    }
}

fn focus_history_back(
    mut keyboard: MessageReader<KeyboardInput>,
    button: Single<Entity, With<BackButton>>,
    mut focus: ResMut<InputFocus>,
    screen: Res<State<ScreenState>>,
) {
    if *screen.get() != ScreenState::History {
        keyboard.clear();
        return;
    }
    let mut navigate = false;
    for event in keyboard.read() {
        navigate |= event.state == ButtonState::Pressed
            && !event.repeat
            && match event.key_code {
                KeyCode::ArrowUp | KeyCode::ArrowDown => true,
                #[cfg(not(target_family = "wasm"))]
                KeyCode::Tab => true,
                _ => false,
            };
    }
    if navigate && focus.get() != Some(*button) {
        focus.set(*button, FocusCause::Navigated);
    }
}

fn focus_game_buttons(
    mut keyboard: MessageReader<KeyboardInput>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    pause: Option<Single<Entity, With<PauseButton>>>,
    seed: Option<Single<Entity, With<SeedButton>>>,
    mut focus: ResMut<InputFocus>,
) {
    let Some(pause) = pause else {
        keyboard.clear();
        return;
    };
    let modified = keys.as_ref().is_some_and(|keys| {
        keys.any_pressed([
            KeyCode::ControlLeft,
            KeyCode::ControlRight,
            KeyCode::SuperLeft,
            KeyCode::SuperRight,
            KeyCode::AltLeft,
            KeyCode::AltRight,
        ])
    });
    let seed = seed.map(|entity| *entity);
    for event in keyboard.read() {
        if event.state != ButtonState::Pressed || event.repeat || modified {
            continue;
        }
        let target = match event.key_code {
            KeyCode::KeyP => *pause,
            KeyCode::KeyC => match seed {
                Some(seed) => seed,
                None => continue,
            },
            #[cfg(not(target_family = "wasm"))]
            KeyCode::Tab if focus.get() == Some(*pause) => seed.unwrap_or(*pause),
            #[cfg(not(target_family = "wasm"))]
            KeyCode::Tab
                if focus.get() != seed
                    && keys.as_ref().is_some_and(|keys| {
                        keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight])
                    }) =>
            {
                seed.unwrap_or(*pause)
            }
            #[cfg(not(target_family = "wasm"))]
            KeyCode::Tab => *pause,
            _ => continue,
        };
        if focus.get() != Some(target) {
            focus.set(target, FocusCause::Navigated);
        }
    }
}

fn nav_escape_system(
    mut keyboard_input_events: MessageReader<KeyboardInput>,
    mut input_focus: ResMut<InputFocus>,
    windows: Query<(), With<Window>>,
    mut handled_events: MessageReader<EscapeHandled>,
    current_screen: Option<Res<State<ScreenState>>>,
    mut next_screen: Option<ResMut<NextState<ScreenState>>>,
    #[cfg(not(target_family = "wasm"))] mut commands: Commands,
) {
    let handled = !handled_events.is_empty();
    handled_events.clear();

    let mut escape_pressed = false;
    for event in keyboard_input_events.read() {
        escape_pressed |= event.state == ButtonState::Pressed
            && !event.repeat
            && matches!(event.logical_key, Key::Escape);
    }

    if !escape_pressed || handled {
        return;
    }

    // Bevy may point focus at the window itself when no control is selected.
    if input_focus
        .get()
        .is_some_and(|entity| !windows.contains(entity))
    {
        input_focus.clear();
        return;
    }

    if let Some(screen_state) = current_screen.as_ref() {
        match screen_state.get() {
            ScreenState::Home => {
                // Exiting the browser event loop leaves an unresponsive canvas.
                #[cfg(not(target_family = "wasm"))]
                commands.write_message(bevy::app::AppExit::Success);
            }
            _ => {
                if let Some(ref mut next) = next_screen {
                    next.set(ScreenState::Home);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{
        input::InputPlugin,
        input_focus::{InputDispatchPlugin, InputFocusPlugin},
        state::app::StatesPlugin,
        ui_widgets::ButtonPlugin,
        window::PrimaryWindow,
    };

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn keyboard_focuses_copy_seed_and_pause_returns_home() {
        let mut app = App::new();
        app.add_plugins((
            StatesPlugin,
            InputPlugin,
            InputFocusPlugin,
            InputDispatchPlugin,
            ButtonPlugin,
            nav_plugin,
        ))
        .insert_state(ScreenState::Game);

        let world = app.world_mut();
        let window = world.spawn((Window::default(), PrimaryWindow)).id();
        world.spawn((PauseButton, NavButton)).observe(go_back);
        let seed = world.spawn(SeedButton).id();
        app.update();

        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::KeyC,
            logical_key: Key::Character("c".into()),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        });
        app.update();
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(seed));

        for (key_code, logical_key) in [
            (KeyCode::KeyP, Key::Character("p".into())),
            (KeyCode::Enter, Key::Enter),
        ] {
            app.world_mut().write_message(KeyboardInput {
                key_code,
                logical_key,
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window,
            });
        }
        app.update();

        assert_eq!(
            app.world().resource::<State<ScreenState>>().get(),
            &ScreenState::Home
        );
    }

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn escape_clears_copy_seed_focus_before_returning_home() {
        let mut app = App::new();
        app.add_plugins(StatesPlugin)
            .insert_state(ScreenState::Game)
            .add_message::<KeyboardInput>()
            .add_plugins(nav_plugin);

        let seed = app.world_mut().spawn(SeedButton).id();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(seed, FocusCause::Navigated);
        app.update();

        for repeat in [false, true, false] {
            app.world_mut().write_message(KeyboardInput {
                key_code: KeyCode::Escape,
                logical_key: Key::Escape,
                state: ButtonState::Pressed,
                text: None,
                repeat,
                window: Entity::PLACEHOLDER,
            });
            app.update();
            assert_eq!(app.world().resource::<InputFocus>().get(), None);
            assert_eq!(
                app.world().resource::<State<ScreenState>>().get(),
                &ScreenState::Game
            );
        }

        app.update();
        assert_eq!(
            app.world().resource::<State<ScreenState>>().get(),
            &ScreenState::Home
        );
    }

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn escape_on_home_only_exits_the_native_app() {
        let mut app = App::new();
        app.add_plugins(StatesPlugin)
            .init_state::<ScreenState>()
            .add_message::<KeyboardInput>()
            .add_plugins(nav_plugin);
        app.update();

        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::Escape,
            logical_key: Key::Escape,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.update();

        #[cfg(target_family = "wasm")]
        assert_eq!(app.should_exit(), None);
        #[cfg(not(target_family = "wasm"))]
        assert_eq!(app.should_exit(), Some(bevy::app::AppExit::Success));
    }

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn navigation_buttons_follow_the_current_screen() {
        let mut app = App::new();
        app.add_plugins(StatesPlugin)
            .init_state::<ScreenState>()
            .add_message::<KeyboardInput>()
            .add_plugins(nav_plugin);
        app.update();

        let world = app.world_mut();
        let menu_button = world
            .query_filtered::<Entity, With<BackButton>>()
            .single(world)
            .unwrap();
        for (screen, expected_visibility) in [
            (ScreenState::Home, Visibility::Hidden),
            (ScreenState::Game, Visibility::Hidden),
            (ScreenState::NewPuzzle, Visibility::Visible),
            (ScreenState::History, Visibility::Visible),
        ] {
            app.world_mut()
                .resource_mut::<NextState<ScreenState>>()
                .set(screen);
            app.update();
            let world = app.world_mut();
            assert_eq!(
                world.get::<Visibility>(menu_button),
                Some(&expected_visibility)
            );
            world.trigger(Activate {
                entity: menu_button,
            });
            let returns_home = matches!(
                world.resource::<NextState<ScreenState>>(),
                NextState::PendingIfNeq(ScreenState::Home)
            );
            assert_eq!(returns_home, expected_visibility == Visibility::Visible);
        }

        // Back is reused across screens, so leaving the menu must clear its focus.
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(menu_button, FocusCause::Navigated);
        app.update();
        assert_eq!(
            app.world().resource::<State<ScreenState>>().get(),
            &ScreenState::Home
        );
        assert_eq!(app.world().resource::<InputFocus>().get(), None);
    }
}
