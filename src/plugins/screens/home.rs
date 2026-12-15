use bevy::{
    picking::Pickable, prelude::*, text::LineBreak, ui::InteractionDisabled, ui_widgets::Activate,
};
use strum::IntoEnumIterator;
use strum_macros::{Display, EnumIter};

use crate::{
    plugins::common::theme::{
        button::ActionButton,
        node::{ThemedBackgroundColor, ThemedBorderColor, ThemedBorderRadius, ThemedBorderRect},
        text::{ThemedFontWeight, ThemedTextColor},
    },
    plugins::keyboard_navigation::{HomeMenu, MenuTarget},
    plugins::puzzles::{ActiveGame, PlaythroughPersistence},
    APP_TITLE,
};

use super::{ScreenState, MENU_CONTROL_MIN_HEIGHT};

pub fn home_menu_plugin(app: &mut App) {
    app.add_systems(OnEnter(ScreenState::Home), home_menu_setup)
        .add_systems(
            Update,
            refresh_continue_button.run_if(in_state(ScreenState::Home)),
        );
}

#[derive(Component, Clone, Copy, Display, EnumIter)]
#[strum(serialize_all = "title_case")]
#[require(
    ActionButton,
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

fn home_menu_setup(
    mut commands: Commands,
    active_game: Option<Res<ActiveGame>>,
    persistence: Option<Res<PlaythroughPersistence>>,
) {
    let can_continue = can_continue(active_game.as_deref(), persistence.as_deref());
    let buttons: Vec<_> = HomeMenuButton::iter()
        .map(|button| home_button(button, can_continue))
        .collect();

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

fn refresh_continue_button(
    mut commands: Commands,
    buttons: Query<(Entity, &HomeMenuButton, Has<InteractionDisabled>)>,
    active_game: Option<Res<ActiveGame>>,
    persistence: Option<Res<PlaythroughPersistence>>,
) {
    // The startup refresh can finish after Home has already been drawn.
    let enabled = can_continue(active_game.as_deref(), persistence.as_deref());
    for (entity, button, disabled) in &buttons {
        if !matches!(button, HomeMenuButton::Continue) || disabled != enabled {
            continue;
        }
        if enabled {
            commands.entity(entity).remove::<InteractionDisabled>();
        } else {
            commands.entity(entity).insert(InteractionDisabled);
        }
    }
}

fn home_button(button: HomeMenuButton, can_continue: bool) -> impl Scene {
    let label = button.to_string();
    let target = match button {
        HomeMenuButton::Continue => MenuTarget::Continue,
        _ => MenuTarget::Home,
    };
    let disabled = (matches!(button, HomeMenuButton::Continue) && !can_continue)
        .then_some(bsn! { InteractionDisabled });
    let scene = bsn! {
        button
        target
        @disabled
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
    persistence: Option<ResMut<PlaythroughPersistence>>,
    mut screen_state: ResMut<NextState<ScreenState>>,
) {
    if !matches!(*screen_state, NextState::Unchanged) {
        return;
    }
    match buttons.get(activation.entity) {
        Ok(HomeMenuButton::Continue)
            if can_continue(active_game.as_deref(), persistence.as_deref()) =>
        {
            if let Some(mut persistence) = persistence {
                persistence.request_continue();
            } else {
                screen_state.set(ScreenState::Game);
            }
        }
        Ok(HomeMenuButton::NewPuzzle) => screen_state.set(ScreenState::NewPuzzle),
        Ok(HomeMenuButton::History) => screen_state.set(ScreenState::History),
        _ => {}
    }
}

fn can_continue(
    active_game: Option<&ActiveGame>,
    persistence: Option<&PlaythroughPersistence>,
) -> bool {
    match persistence {
        Some(persistence) => persistence.can_continue(active_game),
        None => active_game.is_some_and(|session| session.definition().is_some()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        plugins::{
            common::theme::{
                button::themed_button_plugin,
                focus::{focus_plugin, test_support::queue_mouse_press},
                theme_plugin, Theme,
            },
            keyboard_navigation::keyboard_navigation_plugin,
        },
        puzzles::GameSession,
    };
    use bevy::{
        a11y::AccessibilityNode,
        asset::AssetPlugin,
        input::{
            keyboard::{Key, KeyboardInput},
            ButtonState, InputPlugin,
        },
        input_focus::{InputFocus, InputFocusPlugin},
        picking::DefaultPickingPlugins,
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
    fn continue_is_disabled_without_a_playable_session() {
        for puzzle_type in [
            None,
            #[cfg(debug_assertions)]
            Some(crate::puzzles::PuzzleType::Knight),
        ] {
            let (mut app, window) = home_app();
            app.init_resource::<Theme>().add_plugins((
                DefaultPickingPlugins,
                focus_plugin,
                themed_button_plugin,
            ));
            if let Some(puzzle_type) = puzzle_type {
                app.insert_resource(ActiveGame(GameSession::from_seed(
                    puzzle_type,
                    "test".into(),
                )));
            }
            app.update();

            let world = app.world_mut();
            let button = world
                .query::<(Entity, &HomeMenuButton)>()
                .iter(world)
                .find_map(|(entity, button)| {
                    matches!(button, HomeMenuButton::Continue).then_some(entity)
                })
                .unwrap();
            assert!(world.get::<InteractionDisabled>(button).is_some());
            assert!(world
                .get::<AccessibilityNode>(button)
                .unwrap()
                .is_disabled());
            world.trigger(Activate { entity: button });
            queue_mouse_press(world, window, Some(button), MouseButton::Left);
            app.update();

            let world = app.world();
            assert_eq!(
                world.resource::<State<ScreenState>>().get(),
                &ScreenState::Home
            );
            assert_ne!(world.resource::<InputFocus>().get(), Some(button));
            assert_eq!(
                world.contains_resource::<ActiveGame>(),
                puzzle_type.is_some()
            );
        }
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

        assert_home_theme(
            app.world_mut(),
            Color::srgb(1.0, 1.0, 1.0),
            Color::srgb_u8(21, 26, 35),
            Color::srgb_u8(139, 148, 158),
            Color::srgb_u8(40, 46, 54),
        );

        app.world_mut().write_message(WindowThemeChanged {
            window,
            theme: WindowTheme::Light,
        });
        app.update();
        app.update();
        assert_home_theme(
            app.world_mut(),
            Color::srgb(0.0, 0.0, 0.0),
            Color::srgb(1.0, 1.0, 1.0),
            Color::srgb_u8(104, 111, 120),
            Color::srgb_u8(203, 208, 214),
        );
    }

    fn assert_home_theme(
        world: &mut World,
        text_color: Color,
        button_background: Color,
        disabled_text: Color,
        disabled_border: Color,
    ) {
        let mut labels = world.query::<(&Text, &TextColor, &TextFont)>();
        assert_eq!(labels.iter(world).len(), 4);
        for (text, color, font) in labels.iter(world) {
            let expected = if text.0 == "Continue" {
                disabled_text
            } else {
                text_color
            };
            assert_eq!(color.0, expected, "{}", text.0);
            let weight = if text.0 == APP_TITLE {
                FontWeight::BOLD
            } else {
                FontWeight::NORMAL
            };
            assert_eq!(font.weight, weight);
        }

        let mut buttons = world.query::<(&HomeMenuButton, &BackgroundColor, &BorderColor)>();
        assert_eq!(buttons.iter(world).len(), 3);
        for (button, background, border) in buttons.iter(world) {
            if matches!(button, HomeMenuButton::Continue) {
                assert_eq!(background.0, Color::NONE);
                assert_eq!(*border, BorderColor::all(disabled_border));
            } else {
                assert_eq!(background.0, button_background);
            }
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
