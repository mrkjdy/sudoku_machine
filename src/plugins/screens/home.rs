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
            focus_home_buttons
                .after(InputSystems)
                .before(InputFocusSystems::Dispatch),
        );
}

#[derive(Component, EnumIter, Display, PartialEq, Eq)]
#[require(
    Button,
    WidgetButton,
    ActivateOnPress,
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
        let button_text_bundle = (
            ThemedFontWeight::Regular,
            ThemedTextColor,
            Text::new(home_menu_button.to_string()),
            TextFont::from_font_size(40.0),
        );

        (
            home_menu_button,
            Node {
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                padding: UiRect::vertical(Val::Px(5.0)),
                width: Val::Px(32.0 * PIXELS_PER_CH),
                ..default()
            },
            children![(button_text_bundle, Pickable::IGNORE)],
        )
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
            for button in button_bundles {
                parent.spawn(button).observe(activate_home_button);
            }
        });
}

fn focus_home_buttons(
    mut keyboard: MessageReader<KeyboardInput>,
    #[cfg(not(target_family = "wasm"))] keys: Res<ButtonInput<KeyCode>>,
    buttons: Query<(Entity, &HomeMenuButton)>,
    mut focus: ResMut<InputFocus>,
    screen: Res<State<ScreenState>>,
) {
    if *screen.get() != ScreenState::Home {
        keyboard.clear();
        return;
    }
    for event in keyboard.read() {
        if event.state != ButtonState::Pressed || event.repeat {
            continue;
        }

        let current = focus.get().and_then(|entity| buttons.get(entity).ok());
        let (backward, initial) = match event.key_code {
            KeyCode::ArrowUp => (true, HomeMenuButton::Continue),
            KeyCode::ArrowDown => (false, HomeMenuButton::NewPuzzle),
            #[cfg(not(target_family = "wasm"))]
            KeyCode::Tab if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) => {
                (true, HomeMenuButton::History)
            }
            #[cfg(not(target_family = "wasm"))]
            KeyCode::Tab => (false, HomeMenuButton::Continue),
            _ => continue,
        };
        let target =
            match (current.map(|(_, button)| button), backward) {
                (Some(HomeMenuButton::Continue), false) | (Some(HomeMenuButton::History), true) => {
                    HomeMenuButton::NewPuzzle
                }
                (Some(HomeMenuButton::NewPuzzle), false)
                | (Some(HomeMenuButton::Continue), true) => HomeMenuButton::History,
                (Some(HomeMenuButton::History), false)
                | (Some(HomeMenuButton::NewPuzzle), true) => HomeMenuButton::Continue,
                (None, _) => initial,
            };
        if let Some((entity, _)) = buttons.iter().find(|(_, button)| **button == target) {
            focus.set(entity, FocusCause::Navigated);
        }
    }
}

fn activate_home_button(
    activation: On<Activate>,
    presses: Option<Res<Messages<Pointer<Press>>>>,
    buttons: Query<&HomeMenuButton>,
    mut screen_state: ResMut<NextState<ScreenState>>,
) {
    if is_non_primary_activation(activation.entity, presses.as_deref()) {
        return;
    }

    match buttons.get(activation.entity) {
        Ok(HomeMenuButton::Continue) => screen_state.set(ScreenState::Game),
        Ok(HomeMenuButton::NewPuzzle) => screen_state.set(ScreenState::NewPuzzle),
        Ok(HomeMenuButton::History) => screen_state.set(ScreenState::History),
        _ => {}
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
        assert_keyboard_navigation(
            &[(KeyCode::ArrowDown, Key::ArrowDown)],
            ScreenState::NewPuzzle,
        );
    }

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn keyboard_continues_from_home() {
        assert_keyboard_navigation(&[(KeyCode::ArrowUp, Key::ArrowUp)], ScreenState::Game);
    }

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn keyboard_opens_history_from_home() {
        assert_keyboard_navigation(
            &[
                (KeyCode::ArrowDown, Key::ArrowDown),
                (KeyCode::ArrowDown, Key::ArrowDown),
            ],
            ScreenState::History,
        );
    }

    fn assert_keyboard_navigation(directions: &[(KeyCode, Key)], expected: ScreenState) {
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

        for (key_code, logical_key) in directions
            .iter()
            .cloned()
            .chain([(KeyCode::Space, Key::Space)])
        {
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
            &expected
        );
    }
}
