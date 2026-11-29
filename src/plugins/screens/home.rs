use bevy::{
    ecs::message::Messages,
    input::{keyboard::KeyboardInput, ButtonState, InputSystems},
    input_focus::{FocusCause, InputFocus, InputFocusSystems},
    picking::{
        events::{Pointer, Press},
        Pickable,
    },
    prelude::*,
    ui_widgets::{Activate, ActivateOnPress, Button as WidgetButton},
};
use strum::IntoEnumIterator;
use strum_macros::{Display, EnumIter};

use crate::{
    plugins::common::theme::{
        button::is_non_primary_activation,
        node::{ThemedBackgroundColor, ThemedBorderColor, ThemedBorderRadius, ThemedBorderRect},
        text::{ThemedFontWeight, ThemedTextColor},
    },
    APP_TITLE,
};

use super::{ScreenState, PIXELS_PER_CH};

pub fn home_menu_plugin(app: &mut App) {
    app.add_systems(OnEnter(ScreenState::Home), home_menu_setup)
        .add_systems(
            PreUpdate,
            focus_new_puzzle
                .after(InputSystems)
                .before(InputFocusSystems::Dispatch)
                .run_if(in_state(ScreenState::Home)),
        )
        .add_systems(
            Update,
            home_menu_action_system.run_if(in_state(ScreenState::Home)),
        );
}

#[derive(Component, EnumIter, Display)]
#[require(
    Button,
    ThemedBackgroundColor,
    ThemedBorderColor,
    ThemedBorderRadius,
    ThemedBorderRect
)]
enum HomeMenuButton {
    Continue,
    #[strum(to_string = "New Puzzle")]
    NewPuzzle,
    History,
}

#[derive(Component)]
#[require(WidgetButton, ActivateOnPress)]
struct NewPuzzleButton;

fn home_menu_setup(mut commands: Commands) {
    let title_bundle = (
        Text::new(APP_TITLE),
        TextFont::from_font_size(80.0),
        Node {
            margin: UiRect::all(Val::Px(50.0)),
            ..default()
        },
        ThemedFontWeight::Bold,
        ThemedTextColor,
    );

    let button_bundles = HomeMenuButton::iter().map(|home_menu_button| {
        let is_new_puzzle = matches!(home_menu_button, HomeMenuButton::NewPuzzle);
        let button_text_bundle = (
            ThemedFontWeight::Regular,
            ThemedTextColor,
            Text::new(home_menu_button.to_string()),
            TextFont::from_font_size(40.0),
        );

        let button = (
            home_menu_button,
            Node {
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                padding: UiRect::vertical(Val::Px(5.0)),
                width: Val::Px(32.0 * PIXELS_PER_CH),
                ..default()
            },
            children![(
                button_text_bundle,
                if is_new_puzzle {
                    Pickable::IGNORE
                } else {
                    Pickable::default()
                }
            )],
        );
        (button, is_new_puzzle)
    });

    commands
        .spawn((
            DespawnOnExit(ScreenState::Home),
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(20.0),
                ..default()
            },
            children![title_bundle],
        ))
        .with_children(|parent| {
            for (button, is_new_puzzle) in button_bundles {
                let mut entity = parent.spawn(button);
                if is_new_puzzle {
                    entity.insert(NewPuzzleButton).observe(open_new_puzzle);
                }
            }
        });
}

#[allow(clippy::type_complexity)]
fn home_menu_action_system(
    interaction_query: Query<
        (&Interaction, &HomeMenuButton),
        (Changed<Interaction>, Without<NewPuzzleButton>),
    >,
    mut screen_state: ResMut<NextState<ScreenState>>,
) {
    for (_, menu_button) in interaction_query
        .iter()
        .filter(|(interaction, _)| **interaction == Interaction::Pressed)
    {
        match menu_button {
            HomeMenuButton::Continue => {
                screen_state.set(ScreenState::Game);
            }
            HomeMenuButton::History => {
                screen_state.set(ScreenState::History);
            }
            HomeMenuButton::NewPuzzle => {}
        }
    }
}

fn focus_new_puzzle(
    mut keyboard: MessageReader<KeyboardInput>,
    button: Single<Entity, With<NewPuzzleButton>>,
    mut focus: ResMut<InputFocus>,
) {
    let navigate = keyboard.read().any(|event| {
        event.state == ButtonState::Pressed
            && !event.repeat
            && match event.key_code {
                KeyCode::ArrowUp | KeyCode::ArrowDown => true,
                #[cfg(not(target_family = "wasm"))]
                KeyCode::Tab => true,
                _ => false,
            }
    });
    if navigate && focus.get() != Some(*button) {
        focus.set(*button, FocusCause::Navigated);
    }
}

fn open_new_puzzle(
    activation: On<Activate>,
    presses: Option<Res<Messages<Pointer<Press>>>>,
    mut screen_state: ResMut<NextState<ScreenState>>,
) {
    if !is_non_primary_activation(activation.entity, presses.as_deref()) {
        screen_state.set(ScreenState::NewPuzzle);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{
        input::{keyboard::Key, InputPlugin},
        input_focus::{InputDispatchPlugin, InputFocusPlugin},
        state::app::StatesPlugin,
        ui_widgets::ButtonPlugin,
        window::PrimaryWindow,
    };

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn keyboard_opens_new_puzzle_from_home() {
        let mut app = App::new();
        app.add_plugins((
            StatesPlugin,
            InputPlugin,
            InputFocusPlugin,
            InputDispatchPlugin,
            ButtonPlugin,
        ))
        .init_state::<ScreenState>()
        .add_plugins(home_menu_plugin);

        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        app.update();

        for (key_code, logical_key) in [
            (KeyCode::ArrowDown, Key::ArrowDown),
            (KeyCode::Space, Key::Space),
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
            &ScreenState::NewPuzzle
        );
    }
}
