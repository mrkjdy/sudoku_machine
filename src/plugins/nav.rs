use crate::plugins::screens::ScreenState;
use bevy::{
    input_focus::InputFocus, picking::Pickable, prelude::*, ui_widgets::Activate,
    window::PrimaryWindow,
};

use super::keyboard_navigation::{keyboard_navigation_plugin, MenuTarget};

use super::common::{
    svg::{icon_label, SvgIcon},
    theme::{
        button::ActionButton,
        focus::EscapeNavigation,
        node::{ThemedBackgroundColor, ThemedBorderColor, ThemedBorderRadius, ThemedBorderRect},
    },
};

pub(super) const NAV_BUTTON_INSET: f32 = 20.0;
pub(super) const NAV_BUTTON_WIDTH: f32 = 80.0;
pub(super) const NAV_BUTTON_HEIGHT: f32 = 60.0;

pub(super) fn new_puzzle_header_size(window: Option<&Window>) -> (f32, f32) {
    if window.is_some_and(|window| window.height() < 260.0) {
        (8.0, 44.0)
    } else {
        (NAV_BUTTON_INSET, NAV_BUTTON_HEIGHT)
    }
}

pub fn nav_plugin(app: &mut App) {
    keyboard_navigation_plugin(app);
    app.init_resource::<InputFocus>()
        .add_systems(Startup, nav_setup)
        .add_systems(Update, nav_visibility_system)
        .add_systems(Update, nav_escape_system);
}

#[derive(Component)]
#[require(
    ActionButton,
    ThemedBackgroundColor,
    ThemedBorderColor,
    ThemedBorderRadius,
    ThemedBorderRect,
    Visibility
)]
pub struct NavButton;

#[derive(Component)]
#[require(MenuTarget::Back)]
pub(super) struct BackButton;

#[derive(Component)]
#[cfg_attr(
    any(
        all(target_family = "wasm", feature = "browser-test-ui"),
        all(not(target_family = "wasm"), feature = "native-test-ui"),
    ),
    require(super::test_ui::UiControl::Pause)
)]
pub(super) struct PauseButton;

fn nav_setup(mut commands: Commands) {
    commands
        .spawn((
            BackButton,
            #[cfg(any(
                all(target_family = "wasm", feature = "browser-test-ui"),
                all(not(target_family = "wasm"), feature = "native-test-ui"),
            ))]
            super::test_ui::UiControl::Back,
            GlobalZIndex(1),
            Visibility::Hidden,
            nav_button_bundle(
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(NAV_BUTTON_INSET),
                    top: Val::Px(NAV_BUTTON_INSET),
                    width: Val::Px(NAV_BUTTON_WIDTH),
                    height: Val::Px(NAV_BUTTON_HEIGHT),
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
    mut button: Single<(Entity, &mut Visibility, &mut Node), With<BackButton>>,
    mut input_focus: ResMut<InputFocus>,
    screen_state: Res<State<ScreenState>>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
) {
    let visibility = match screen_state.get() {
        ScreenState::NewPuzzle | ScreenState::History => Visibility::Visible,
        ScreenState::Game | ScreenState::Home => Visibility::Hidden,
    };
    button.1.set_if_neq(visibility);
    let (top, height) = if *screen_state.get() == ScreenState::NewPuzzle {
        new_puzzle_header_size(window.map(Single::into_inner))
    } else {
        (NAV_BUTTON_INSET, NAV_BUTTON_HEIGHT)
    };
    if button.2.top != px(top) || button.2.height != px(height) {
        button.2.top = px(top);
        button.2.height = px(height);
    }
    if visibility == Visibility::Hidden && input_focus.get() == Some(button.0) {
        input_focus.clear();
    }
}

pub(super) fn go_back(
    activation: On<Activate>,
    screen: Res<State<ScreenState>>,
    pause_button: Query<(), With<PauseButton>>,
    mut next_screen: ResMut<NextState<ScreenState>>,
) {
    let available = match screen.get() {
        ScreenState::Game => pause_button.contains(activation.entity),
        ScreenState::NewPuzzle | ScreenState::History => !pause_button.contains(activation.entity),
        ScreenState::Home => false,
    };
    if available {
        next_screen.set_if_different(ScreenState::Home);
    }
}

fn nav_escape_system(
    mut escape: MessageReader<EscapeNavigation>,
    current_screen: Option<Res<State<ScreenState>>>,
    mut next_screen: Option<ResMut<NextState<ScreenState>>>,
    #[cfg(not(target_family = "wasm"))] mut commands: Commands,
) {
    let navigate = !escape.is_empty();
    escape.clear();
    if !navigate {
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
    use crate::plugins::screens::PuzzleInfoButton;
    use bevy::{
        input::{
            keyboard::{Key, KeyboardInput},
            ButtonState, InputPlugin,
        },
        input_focus::{FocusCause, InputFocusPlugin},
        state::app::StatesPlugin,
        window::PrimaryWindow,
    };

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn keyboard_focuses_puzzle_info_and_pause_returns_home() {
        let mut app = App::new();
        app.add_plugins((StatesPlugin, InputPlugin, InputFocusPlugin, nav_plugin))
            .insert_state(ScreenState::Game);

        let world = app.world_mut();
        let window = world.spawn((Window::default(), PrimaryWindow)).id();
        let pause = world.spawn((PauseButton, NavButton)).observe(go_back).id();
        app.update();

        // The unfinished puzzle types have Pause but no grid or Puzzle info button.
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::ArrowLeft,
            logical_key: Key::ArrowLeft,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        });
        app.update();
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(pause));

        let info = app.world_mut().spawn(PuzzleInfoButton).id();

        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::KeyC,
            logical_key: Key::Character("c".into()),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        });
        app.update();
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(info));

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
    fn escape_clears_puzzle_info_focus_before_returning_home() {
        let mut app = App::new();
        app.add_plugins(StatesPlugin)
            .insert_state(ScreenState::Game)
            .add_message::<KeyboardInput>()
            .add_plugins(nav_plugin);

        let info = app.world_mut().spawn(PuzzleInfoButton).id();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(info, FocusCause::Navigated);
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
                NextState::PendingIfDifferent(ScreenState::Home)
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
