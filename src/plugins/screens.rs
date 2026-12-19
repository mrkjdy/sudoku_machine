use bevy::prelude::*;

mod game;
mod history;
mod home;
mod new_puzzle;
mod playthrough_format;

#[cfg(any(
    all(target_family = "wasm", feature = "browser-test-ui"),
    all(not(target_family = "wasm"), feature = "native-test-ui"),
))]
pub(in crate::plugins) use game::PuzzleInfoCopy;
pub(super) use game::{NumberPadKey, PadMode, PuzzleInfoButton, PuzzleInfoDialog};
pub(super) use history::prepare_history_keyboard;

pub fn screen_plugin(app: &mut App) {
    app.init_state::<ScreenState>().add_plugins((
        super::common::bundles::copy_button::copy_button_plugin,
        super::common::bundles::text_input::text_input_plugin,
        super::common::bundles::touch_scroll::touch_scroll_plugin,
        home::home_menu_plugin,
        history::history_menu_plugin,
        new_puzzle::new_puzzle_menu_plugin,
        game::game_plugin,
    ));
}

#[derive(Clone, Debug, Default, Eq, Hash, PartialEq, States)]
#[cfg_attr(
    any(
        all(target_family = "wasm", feature = "browser-test-ui"),
        all(not(target_family = "wasm"), feature = "native-test-ui"),
    ),
    derive(Reflect)
)]
pub enum ScreenState {
    #[default]
    Home,
    NewPuzzle,
    History,
    Game,
}

const MENU_CONTROL_MIN_HEIGHT: Val = Val::Px(44.0);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::{
        common::{
            bundles::{puzzle_cell::PuzzleCellPosition, text_input::TextInput},
            theme::{focus::focus_plugin, Theme},
        },
        nav::nav_plugin,
        puzzles::ActiveGame,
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
        window::PrimaryWindow,
    };

    #[cfg(target_family = "wasm")]
    use crate::plugins::{
        common::bundles::{
            puzzle_cell::{PuzzleCell, PuzzleCellBoard},
            touch_scroll::TouchScrollArea,
        },
        nav::NavButton,
    };
    #[cfg(target_family = "wasm")]
    use bevy::input_focus::FocusCause;

    #[cfg(target_family = "wasm")]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn screen_transitions_clean_up_ui_and_keep_navigation() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            ScenePlugin,
            StatesPlugin,
            focus_plugin,
            screen_plugin,
            nav_plugin,
        ));
        let world = app.world_mut();
        world.run_schedule(StateTransition);

        let mut nav = world.query_filtered::<Entity, With<NavButton>>();
        let mut screen_roots = world.query_filtered::<Entity, (With<Node>, Without<ChildOf>)>();

        for screen in [
            ScreenState::History,
            ScreenState::NewPuzzle,
            ScreenState::Game,
            ScreenState::Home,
        ] {
            let old_root = screen_roots.single(world).unwrap();
            let old_child = world.get::<Children>(old_root).unwrap()[0];
            let old_nav = nav.single(world).ok();
            if screen == ScreenState::Game {
                use crate::puzzles::{GameSession, PuzzleType};

                world.insert_resource(ActiveGame(GameSession::from_seed(
                    PuzzleType::Classic,
                    "test".into(),
                )));
            }
            world
                .resource_mut::<NextState<ScreenState>>()
                .set(screen.clone());
            world.run_schedule(StateTransition);

            assert_eq!(world.resource::<State<ScreenState>>().get(), &screen);
            assert_eq!(world.resource::<InputFocus>().get(), None);
            assert!(world.get_entity(old_root).is_err());
            assert!(world.get_entity(old_child).is_err());
            assert!(old_nav.is_none_or(|entity| world.get_entity(entity).is_err()));
            if screen == ScreenState::Game {
                let button = nav.single(world).unwrap();
                let header = world.get::<ChildOf>(button).unwrap().parent();
                assert_eq!(
                    world.get::<ChildOf>(header).unwrap().parent(),
                    screen_roots.single(world).unwrap()
                );
                assert!(world.contains_resource::<PuzzleCellBoard>());
                let cell = world
                    .query_filtered::<Entity, With<PuzzleCell>>()
                    .iter(world)
                    .next()
                    .unwrap();
                world
                    .resource_mut::<InputFocus>()
                    .set(cell, FocusCause::Navigated);
            } else {
                assert!(!world.contains_resource::<PuzzleCellBoard>());
                if matches!(screen, ScreenState::NewPuzzle | ScreenState::History) {
                    let button = nav.single(world).unwrap();
                    let header = world.get::<ChildOf>(button).unwrap().parent();
                    let scroll = world.get::<ChildOf>(header).unwrap().parent();
                    let scroll = world.get::<ChildOf>(scroll).map_or(scroll, ChildOf::parent);
                    assert!(world.get::<TouchScrollArea>(scroll).is_some());
                } else {
                    assert!(nav.iter(world).next().is_none());
                }
            }
            assert_eq!(
                world.contains_resource::<ActiveGame>(),
                matches!(screen, ScreenState::Game | ScreenState::Home)
            );
            if screen == ScreenState::NewPuzzle {
                let seed = world
                    .query_filtered::<Entity, With<TextInput>>()
                    .single(world)
                    .unwrap();
                world
                    .resource_mut::<InputFocus>()
                    .set(seed, FocusCause::Navigated);
            }
        }
        assert!(screen_roots.single(world).is_ok());
    }

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn keyboard_navigation_connects_all_screens() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            ScenePlugin,
            TextPlugin,
            StatesPlugin,
            InputPlugin,
            InputFocusPlugin,
            focus_plugin,
            screen_plugin,
            nav_plugin,
        ))
        .init_resource::<Theme>();
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        app.update();

        let up = (KeyCode::ArrowUp, Key::ArrowUp);
        let down = (KeyCode::ArrowDown, Key::ArrowDown);
        let left = (KeyCode::ArrowLeft, Key::ArrowLeft);
        let right = (KeyCode::ArrowRight, Key::ArrowRight);
        let enter = (KeyCode::Enter, Key::Enter);
        let escape = (KeyCode::Escape, Key::Escape);

        assert_focused_label(press(&mut app, window, &up), "New Puzzle");
        assert_focused_label(press(&mut app, window, &down), "History");
        assert_screen(press(&mut app, window, &enter), ScreenState::History);
        assert_focused_label(press(&mut app, window, &down), "Back");
        let world = press(&mut app, window, &enter);
        assert_screen(world, ScreenState::Home);
        assert_eq!(world.resource::<InputFocus>().get(), None);

        assert_focused_label(press(&mut app, window, &down), "New Puzzle");
        assert_screen(press(&mut app, window, &enter), ScreenState::NewPuzzle);
        let world = press(&mut app, window, &up);
        assert!(world.get::<TextInput>(focused_entity(world)).is_some());
        assert_focused_label(press(&mut app, window, &up), "Classic");
        assert_focused_label(press(&mut app, window, &up), "Back");
        assert_focused_label(press(&mut app, window, &down), "Classic");
        let seed = focused_entity(press(&mut app, window, &down));
        let world = press(&mut app, window, &up);
        let trigger = focused_entity(world);
        assert_ne!(trigger, seed);
        assert_ne!(focused_entity(press(&mut app, window, &enter)), trigger);
        assert_eq!(focused_entity(press(&mut app, window, &escape)), trigger);
        let world = press(&mut app, window, &down);
        assert_eq!(focused_entity(world), seed);
        press(
            &mut app,
            window,
            &(KeyCode::KeyQ, Key::Character("q".into())),
        );
        assert_focused_label(press(&mut app, window, &down), "Start");
        let world = press(&mut app, window, &enter);
        assert_screen(world, ScreenState::Game);
        assert_eq!(world.resource::<InputFocus>().get(), None);
        assert_eq!(world.resource::<ActiveGame>().seed(), "q");

        assert_focused_label(press(&mut app, window, &left), "Pause");
        assert_focused_label(press(&mut app, window, &right), "Puzzle info");
        assert_cell(press(&mut app, window, &down), 0, 0);
        assert_cell(press(&mut app, window, &right), 0, 1);
        assert_focused_label(press(&mut app, window, &up), "Puzzle info");
        assert_cell(press(&mut app, window, &down), 0, 1);

        let world = press(&mut app, window, &escape);
        assert_screen(world, ScreenState::Game);
        assert_eq!(world.resource::<InputFocus>().get(), None);
        press(&mut app, window, &escape);
        app.update();
        assert_screen(app.world(), ScreenState::Home);
        assert_focused_label(press(&mut app, window, &up), "Continue");
        assert_screen(press(&mut app, window, &enter), ScreenState::Game);
    }

    fn press<'a>(app: &'a mut App, window: Entity, key: &(KeyCode, Key)) -> &'a World {
        app.world_mut().write_message(KeyboardInput {
            key_code: key.0,
            logical_key: key.1.clone(),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        });
        app.update();
        app.world()
    }

    fn focused_entity(world: &World) -> Entity {
        world
            .resource::<InputFocus>()
            .get()
            .expect("a focused control")
    }

    fn assert_focused_label(world: &World, label: &str) {
        let focused = focused_entity(world);
        let labels: Vec<_> = world
            .get::<Children>(focused)
            .into_iter()
            .flatten()
            .filter_map(|child| world.get::<Text>(*child))
            .map(|text| text.0.as_str())
            .collect();
        assert!(
            labels.contains(&label),
            "expected {label:?}, focused labels: {labels:?}"
        );
    }

    fn assert_screen(world: &World, screen: ScreenState) {
        assert_eq!(world.resource::<State<ScreenState>>().get(), &screen);
    }

    fn assert_cell(world: &World, row: usize, col: usize) {
        let position = world
            .get::<PuzzleCellPosition>(focused_entity(world))
            .expect("a focused cell");
        assert_eq!((position.row, position.col), (row, col));
    }
}
