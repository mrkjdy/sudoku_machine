use bevy::{picking::Pickable, prelude::*, text::LineBreak, ui_widgets::Activate};
use strum::IntoEnumIterator;
use strum_macros::{Display, EnumIter};

use crate::{
    plugins::common::theme::{
        button::ActionButton,
        node::{ThemedBackgroundColor, ThemedBorderColor, ThemedBorderRadius, ThemedBorderRect},
        text::{ThemedFontWeight, ThemedTextColor},
    },
    plugins::keyboard_navigation::{HomeMenu, MenuTarget},
    plugins::puzzles::ActiveGame,
    puzzles::{GameSession, PuzzleType},
    APP_TITLE,
};

use super::{ScreenState, MENU_CONTROL_MIN_HEIGHT};

pub fn home_menu_plugin(app: &mut App) {
    app.add_systems(OnEnter(ScreenState::Home), home_menu_setup);
}

#[derive(Component, Clone, Copy, Display, EnumIter)]
#[strum(serialize_all = "title_case")]
#[require(
    ActionButton,
    MenuTarget::Home,
    ThemedBackgroundColor,
    ThemedBorderColor,
    ThemedBorderRadius,
    ThemedBorderRect
)]
enum HomeMenuButton {
    Continue,
    NewPuzzle,
    History,
}

fn home_menu_setup(mut commands: Commands) {
    let buttons: Vec<_> = HomeMenuButton::iter().map(home_button).collect();

    commands.spawn_scene(bsn! {
        HomeMenu
        ~{DespawnOnExit(ScreenState::Home)}
        Node {
            width: percent(100.0),
            height: percent(100.0),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            flex_direction: FlexDirection::Column,
            padding: UiRect::axes(vw(4.0), vh(2.0)),
            row_gap: vh(2.0),
        }
        Children [
            Text(APP_TITLE)
            TextFont { font_size: FontSize::Rem(3.25) }
            TextLayout::new(Justify::Center, LineBreak::WordOrCharacter)
            Node { max_width: percent(100.0), margin: UiRect::bottom(vh(1.5)) }
            ThemedFontWeight::Bold
            ThemedTextColor
            --
            {buttons}
        ]
    });
}

fn home_button(button: HomeMenuButton) -> impl Scene {
    let label = button.to_string();
    let scene = bsn! {
        button
        Node {
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            padding: UiRect::axes(rem(0.6), rem(0.35)),
            width: percent(100.0),
            max_width: rem(17.0),
            min_height: MENU_CONTROL_MIN_HEIGHT,
        }
        on(activate_home_button)
        Children [
            Text(label)
            TextFont { font_size: FontSize::Rem(1.6) }
            ThemedFontWeight::Regular
            ThemedTextColor
            ~{Pickable::IGNORE}
        ]
    };

    #[cfg(any(
        all(target_family = "wasm", feature = "browser-test-ui"),
        all(not(target_family = "wasm"), feature = "native-test-ui"),
    ))]
    let scene = {
        use super::super::test_ui::UiControl;

        let control = match button {
            HomeMenuButton::Continue => UiControl::Continue,
            HomeMenuButton::NewPuzzle => UiControl::NewPuzzle,
            HomeMenuButton::History => UiControl::History,
        };
        bsn! { @scene control }
    };

    scene
}

fn activate_home_button(
    activation: On<Activate>,
    buttons: Query<&HomeMenuButton>,
    active_game: Option<Res<ActiveGame>>,
    mut screen_state: ResMut<NextState<ScreenState>>,
    mut commands: Commands,
) {
    if !matches!(*screen_state, NextState::Unchanged) {
        return;
    }
    match buttons.get(activation.entity) {
        Ok(HomeMenuButton::Continue) => {
            if active_game.is_none() {
                commands.insert_resource(ActiveGame(GameSession::from_seed(
                    PuzzleType::default(),
                    String::new(),
                )));
            }
            screen_state.set(ScreenState::Game);
        }
        Ok(HomeMenuButton::NewPuzzle) => screen_state.set(ScreenState::NewPuzzle),
        Ok(HomeMenuButton::History) => screen_state.set(ScreenState::History),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::{
        common::theme::{theme_plugin, Theme},
        keyboard_navigation::keyboard_navigation_plugin,
    };
    use bevy::{
        asset::AssetPlugin,
        input::{
            keyboard::{Key, KeyboardInput},
            ButtonState, InputPlugin,
        },
        input_focus::{InputFocus, InputFocusPlugin},
        scene::ScenePlugin,
        state::app::StatesPlugin,
        text::TextPlugin,
        window::{PrimaryWindow, WindowTheme, WindowThemeChanged},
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

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn keyboard_focus_follows_home_child_order() {
        let (mut app, window) = home_app();
        app.update();

        let world = app.world_mut();
        let (root, children) = world
            .query_filtered::<(Entity, &Children), With<HomeMenu>>()
            .single(world)
            .unwrap();
        let mut reordered: Vec<_> = children.iter().collect();
        reordered.swap(2, 3);
        world.entity_mut(root).replace_children(&reordered);
        world.write_message(KeyboardInput {
            key_code: KeyCode::ArrowDown,
            logical_key: Key::ArrowDown,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        });
        app.update();

        let world = app.world();
        let focused = world.resource::<InputFocus>().get().unwrap();
        assert!(matches!(
            world.get::<HomeMenuButton>(focused),
            Some(HomeMenuButton::History)
        ));
    }

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn home_applies_theme_when_spawned_again() {
        let (mut app, window) = home_app();
        app.add_plugins((TextPlugin, theme_plugin))
            .init_resource::<ClearColor>()
            .add_message::<WindowThemeChanged>();
        app.update();

        let world = app.world_mut();
        let root = world
            .query_filtered::<Entity, With<DespawnOnExit<ScreenState>>>()
            .single(world)
            .unwrap();
        let descendants: Vec<_> = world
            .query::<&Children>()
            .query(world)
            .iter_descendants::<Children>(root)
            .collect();
        assert_eq!(descendants.len(), 7);
        world
            .resource_mut::<NextState<ScreenState>>()
            .set(ScreenState::History);
        app.update();
        for entity in [root].into_iter().chain(descendants) {
            assert!(app.world().get_entity(entity).is_err());
        }

        app.world_mut().write_message(WindowThemeChanged {
            window,
            theme: WindowTheme::Dark,
        });
        app.update();
        app.world_mut()
            .resource_mut::<NextState<ScreenState>>()
            .set(ScreenState::Home);
        app.update();

        let world = app.world_mut();
        let mut labels = world.query::<(&Text, &TextColor, &TextFont)>();
        assert_eq!(labels.iter(world).len(), 4);
        for (text, color, font) in labels.iter(world) {
            assert_eq!(color.0, Color::srgb(1.0, 1.0, 1.0));
            let weight = if text.0 == APP_TITLE {
                FontWeight::BOLD
            } else {
                FontWeight::NORMAL
            };
            assert_eq!(font.weight, weight);
        }
        let background = world.resource::<Theme>().button_normal_background_color();
        assert_eq!(background, Color::srgb_u8(21, 26, 35));
        let mut buttons = world.query_filtered::<&BackgroundColor, With<HomeMenuButton>>();
        assert_eq!(buttons.iter(world).len(), 3);
        for color in buttons.iter(world) {
            assert_eq!(color.0, background);
        }
    }

    fn assert_keyboard_navigation(directions: &[(KeyCode, Key)], expected: ScreenState) {
        let (mut app, window) = home_app();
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

    fn home_app() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            ScenePlugin,
            StatesPlugin,
            InputPlugin,
            InputFocusPlugin,
        ))
        .init_state::<ScreenState>()
        .add_plugins((keyboard_navigation_plugin, home_menu_plugin));

        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        (app, window)
    }
}
