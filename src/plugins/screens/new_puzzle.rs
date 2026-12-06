use bevy::{
    ecs::message::Messages,
    picking::{events::PointerPress, Pickable},
    prelude::*,
    text::EditableText,
    ui_widgets::{Activate, ActivateOnPress, Button as WidgetButton},
};
use strum::IntoEnumIterator;

use crate::{
    plugins::common::{
        bundles::{
            dropdown::{self, dropdown_bundle, DropdownBundleOptions, DropdownContainer},
            text_input::{text_input_bundle, text_input_plugin, TextInputEdits},
        },
        theme::{
            button::{is_non_primary_activation, ThemedButton},
            node::{
                ThemedBackgroundColor, ThemedBorderColor, ThemedBorderRadius, ThemedBorderRect,
            },
            text::{ThemedFontWeight, ThemedTextColor},
        },
    },
    plugins::keyboard_navigation::MenuTarget,
    puzzles::PuzzleType,
    utility::seed::SeedRng,
};

use super::{PuzzleSettings, ScreenState, PIXELS_PER_CH};

pub fn new_puzzle_menu_plugin(app: &mut App) {
    app.add_systems(OnEnter(ScreenState::NewPuzzle), new_puzzle_menu_setup)
        .add_plugins((dropdown::dropdown_plugin, text_input_plugin))
        .add_systems(
            Update,
            description_system.run_if(in_state(ScreenState::NewPuzzle)),
        );
}

#[derive(Component)]
struct PuzzleTypeDropdown;

#[derive(Component)]
#[require(Text, ThemedFontWeight::Regular, ThemedTextColor)]
struct PuzzleTypeDescriptionText;

#[derive(Component)]
#[require(MenuTarget::Seed)]
struct SeedTextInput;

#[derive(Component)]
#[require(
    ThemedButton,
    WidgetButton,
    ActivateOnPress,
    MenuTarget::Start,
    ThemedBackgroundColor,
    ThemedBorderColor,
    ThemedBorderRadius,
    ThemedBorderRect
)]
struct StartButton;

fn new_puzzle_menu_setup(mut commands: Commands) {
    // Common node values
    let width = Val::Percent(96.0);
    let max_width = Val::Px(65.0 * PIXELS_PER_CH);
    let margin = UiRect::bottom(Val::Px(20.0));
    let body_font_size = 20.0;

    let title_bundle = (
        Text::new("New Puzzle"),
        TextFont::from_font_size(36.0),
        Node {
            max_width,
            margin: UiRect::all(Val::Px(40.0)),
            ..default()
        },
        ThemedFontWeight::Bold,
    );

    let base_heading_bundle = (
        TextFont::from_font_size(body_font_size),
        Node {
            width,
            max_width,
            margin: UiRect::bottom(Val::Px(10.0)),
            ..default()
        },
        ThemedFontWeight::Bold,
        ThemedTextColor,
    );

    let initial_selected_type = PuzzleType::default();

    let type_input_heading_bundle = (Text::new("Type"), base_heading_bundle.clone());

    let type_dropdown_bundle = (
        PuzzleTypeDropdown,
        dropdown_bundle(DropdownBundleOptions {
            selected: initial_selected_type as usize,
            options: PuzzleType::iter().map(|pt| pt.title().into()).collect(),
            text_font: TextFont::from_font_size(body_font_size),
            container_node: Node {
                width,
                max_width,
                margin,
                ..default()
            },
            button_node: Node {
                padding: UiRect::all(Val::Px(5.0)),
                ..default()
            },
            ..Default::default()
        }),
    );

    let description_heading_bundle = (Text::new("Description"), base_heading_bundle.clone());

    let description_bundle = (
        PuzzleTypeDescriptionText,
        Text::new(initial_selected_type.description()),
        TextFont::from_font_size(body_font_size),
        Node {
            width,
            max_width,
            flex_basis: Val::Vh(20.0),
            ..default()
        },
    );

    let seed_input_heading_bundle = (Text::new("Seed"), base_heading_bundle);

    let seed_text_input_bundle = (
        SeedTextInput,
        #[cfg(any(
            all(target_family = "wasm", feature = "browser-test-ui"),
            all(not(target_family = "wasm"), feature = "native-test-ui"),
        ))]
        (
            super::super::test_ui::UiControl::SeedInput,
            super::super::test_ui::SeedInputValue::default(),
        ),
        text_input_bundle(
            "Random...",
            body_font_size,
            Node {
                margin: UiRect::bottom(Val::Px(40.0)),
                padding: UiRect::axes(Val::Px(5.0), Val::Px(8.0)),
                width,
                max_width,
                // The placeholder is overlaid and does not contribute to layout.
                height: Val::Px(40.0),
                ..default()
            },
        ),
    );

    let start_button_bundle = (
        StartButton,
        #[cfg(any(
            all(target_family = "wasm", feature = "browser-test-ui"),
            all(not(target_family = "wasm"), feature = "native-test-ui"),
        ))]
        super::super::test_ui::UiControl::Start,
        Node {
            width,
            max_width,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            padding: UiRect::all(Val::Px(5.0)),
            ..default()
        },
        children![(
            Text::new("Start"),
            Pickable::IGNORE,
            TextFont::from_font_size(30.0),
            ThemedFontWeight::Bold,
            ThemedTextColor
        )],
    );

    commands
        .spawn((
            DespawnOnExit(ScreenState::NewPuzzle),
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Start,
                flex_direction: FlexDirection::Column,
                padding: UiRect::top(Val::Px(80.0)),
                ..default()
            },
            children![
                title_bundle,
                type_input_heading_bundle,
                type_dropdown_bundle,
                description_heading_bundle,
                description_bundle,
                seed_input_heading_bundle,
                seed_text_input_bundle
            ],
        ))
        .with_children(|parent| {
            parent.spawn(start_button_bundle).observe(start_puzzle);
        });
}

fn description_system(
    dropdown_query: Query<
        &DropdownContainer,
        (Changed<DropdownContainer>, With<PuzzleTypeDropdown>),
    >,
    mut description_text_query: Query<&mut Text, With<PuzzleTypeDescriptionText>>,
) {
    for dropdown in dropdown_query.iter() {
        let mut description_text = description_text_query.single_mut().unwrap();
        description_text.0 = PuzzleType::try_from(dropdown.selected)
            .unwrap()
            .description()
            .into();
    }
}

fn start_puzzle(
    activation: On<Activate>,
    presses: Option<Res<Messages<PointerPress>>>,
    dropdown: Single<&DropdownContainer, With<PuzzleTypeDropdown>>,
    mut seed_input: Single<&mut EditableText, With<SeedTextInput>>,
    mut edits: TextInputEdits,
    mut puzzle_settings: ResMut<PuzzleSettings>,
    mut next_screen_state: ResMut<NextState<ScreenState>>,
) {
    if !matches!(*next_screen_state, NextState::Unchanged)
        || is_non_primary_activation(activation.entity, presses.as_deref())
        || !edits.apply(&mut seed_input)
    {
        return;
    }

    puzzle_settings.puzzle_type = PuzzleType::try_from(dropdown.selected).unwrap();
    let seed = seed_input.value().to_string();
    puzzle_settings.seed = if seed.is_empty() {
        rand::rng().gen_seed()
    } else {
        seed
    };
    next_screen_state.set(ScreenState::Game);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::common::bundles::text_input::TextInput;
    use crate::plugins::common::theme::focus::focus_plugin;
    use crate::plugins::common::Interaction;
    use crate::plugins::keyboard_navigation::keyboard_navigation_plugin;
    use crate::puzzles::classic::puzzle::ClassicPuzzle;
    use bevy::{
        asset::AssetPlugin,
        input::{
            keyboard::{Key, KeyboardInput},
            mouse::MouseButtonInput,
            touch::{TouchInput, TouchPhase},
            ButtonState, InputPlugin,
        },
        input_focus::{FocusCause, InputFocus, InputFocusPlugin},
        picking::{
            backend::{HitData, PointerHits},
            pointer::PointerId,
            DefaultPickingPlugins,
        },
        state::app::StatesPlugin,
        text::{EditableTextSystems, TextPlugin},
        ui::{widget::update_editable_text_styles, UiScale},
        ui_widgets::{ButtonPlugin, TextInputPlugin},
        window::{Ime, PrimaryWindow, WindowEvent},
    };

    fn focused_seed_app() -> (App, Entity, Entity) {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            TextPlugin,
            InputPlugin,
            InputFocusPlugin,
            TextInputPlugin,
            DefaultPickingPlugins,
            ButtonPlugin,
            focus_plugin,
            StatesPlugin,
            new_puzzle_menu_plugin,
        ))
        .insert_state(ScreenState::NewPuzzle)
        .init_resource::<PuzzleSettings>()
        .init_resource::<UiScale>()
        .add_systems(
            PostUpdate,
            update_editable_text_styles.before(EditableTextSystems),
        );

        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        app.update();
        let world = app.world_mut();
        let seed = world
            .query_filtered::<Entity, With<SeedTextInput>>()
            .single(world)
            .unwrap();
        world
            .resource_mut::<InputFocus>()
            .set(seed, FocusCause::Navigated);
        (app, window, seed)
    }

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn start_pointer_press_submits_only_preceding_seed_input() {
        for (pointer, input_is_ime, press_first, expected_seed) in [
            (PointerId::Mouse, false, false, "oldx"),
            (PointerId::Mouse, true, false, "oldé"),
            (PointerId::Mouse, false, true, "old"),
            (PointerId::Touch(1), false, false, "oldx"),
        ] {
            let (mut app, window, seed) = focused_seed_app();
            let typed = KeyboardInput {
                key_code: KeyCode::KeyO,
                logical_key: Key::Character("old".into()),
                text: Some("old".into()),
                state: ButtonState::Pressed,
                repeat: false,
                window,
            };
            app.world_mut().write_message(typed.clone());
            app.update();
            if input_is_ime {
                app.world_mut().write_message(Ime::Preedit {
                    window,
                    value: "e".into(),
                    cursor: Some((1, 1)),
                });
                app.update();
                assert!(app
                    .world()
                    .get::<EditableText>(seed)
                    .unwrap()
                    .is_composing());
            }

            let world = app.world_mut();
            let start = world
                .query_filtered::<Entity, With<StartButton>>()
                .single(world)
                .unwrap();
            // Supply the picking hit and legacy interaction without rendering a window.
            *world.get_mut::<Interaction>(start).unwrap() = Interaction::Pressed;
            world.write_message(PointerHits::new(
                pointer,
                vec![(start, HitData::new(window, 0.0, None, None))],
                0.0,
            ));

            let input = if input_is_ime {
                let commit = Ime::Commit {
                    window,
                    value: "é".into(),
                };
                world.write_message(commit.clone());
                WindowEvent::Ime(commit)
            } else {
                let typed = KeyboardInput {
                    key_code: KeyCode::KeyX,
                    logical_key: Key::Character("x".into()),
                    text: Some("x".into()),
                    ..typed
                };
                world.write_message(typed.clone());
                WindowEvent::KeyboardInput(typed)
            };
            let press = if let PointerId::Touch(id) = pointer {
                let press = TouchInput {
                    phase: TouchPhase::Started,
                    position: Vec2::ZERO,
                    window,
                    force: None,
                    id,
                };
                world.write_message(press);
                WindowEvent::TouchInput(press)
            } else {
                let press = MouseButtonInput {
                    button: MouseButton::Left,
                    state: ButtonState::Pressed,
                    window,
                };
                world.write_message(press);
                WindowEvent::MouseButtonInput(press)
            };
            let mut events = [input, press];
            if press_first {
                events.reverse();
            }
            world.write_message_batch(events);
            app.update();

            assert_eq!(
                app.world().resource::<State<ScreenState>>().get(),
                &ScreenState::Game
            );
            assert_eq!(app.world().resource::<PuzzleSettings>().seed, expected_seed);
        }
    }

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn focus_round_trip_preserves_new_selection() {
        let (mut app, window, seed) = focused_seed_app();
        let typed = KeyboardInput {
            key_code: KeyCode::KeyA,
            logical_key: Key::Character("ab".into()),
            state: ButtonState::Pressed,
            text: Some("ab".into()),
            repeat: false,
            window,
        };
        app.world_mut().write_message(typed.clone());
        app.world_mut()
            .write_message(WindowEvent::KeyboardInput(typed.clone()));
        app.update();

        let world = app.world_mut();
        for (key_code, logical_key) in [
            (KeyCode::ArrowDown, Key::ArrowDown),
            (KeyCode::ArrowUp, Key::ArrowUp),
            (KeyCode::ShiftLeft, Key::Shift),
            (KeyCode::ArrowLeft, Key::ArrowLeft),
        ] {
            let key = KeyboardInput {
                key_code,
                logical_key,
                text: None,
                ..typed.clone()
            };
            world.write_message(key.clone());
            world.write_message(WindowEvent::KeyboardInput(key));
        }
        app.update();
        // Any focus cleanup deferred to PostUpdate has now reached the editor.
        app.update();

        let world = app.world();
        let input = world.get::<EditableText>(seed).unwrap();
        assert_eq!(world.resource::<InputFocus>().get(), Some(seed));
        assert_eq!(input.value(), "ab");
        assert_eq!(input.editor().selected_text(), Some("b"));
    }

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn ime_commit_and_typing_share_input_order() {
        let (mut app, window, seed) = focused_seed_app();
        let preedit = Ime::Preedit {
            window,
            value: "e".into(),
            cursor: Some((1, 1)),
        };
        app.world_mut().write_message(preedit.clone());
        app.world_mut().write_message(WindowEvent::Ime(preedit));
        app.update();
        assert!(app
            .world()
            .get::<EditableText>(seed)
            .unwrap()
            .is_composing());

        let arrow_down = KeyboardInput {
            key_code: KeyCode::ArrowDown,
            logical_key: Key::ArrowDown,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        };
        let commit = Ime::Commit {
            window,
            value: "é".into(),
        };
        let next_key = KeyboardInput {
            key_code: KeyCode::KeyX,
            logical_key: Key::Character("x".into()),
            text: Some("x".into()),
            ..arrow_down.clone()
        };
        let world = app.world_mut();
        // Mirror Winit, which publishes each event in both message streams.
        world.write_message(arrow_down.clone());
        world.write_message(WindowEvent::KeyboardInput(arrow_down));
        world.write_message(commit.clone());
        world.write_message(WindowEvent::Ime(commit));
        world.write_message(next_key.clone());
        world.write_message(WindowEvent::KeyboardInput(next_key));
        app.update();

        let world = app.world();
        let input = world.get::<EditableText>(seed).unwrap();
        assert_eq!(world.resource::<InputFocus>().get(), Some(seed));
        assert!(!input.is_composing());
        assert_eq!(input.value(), "éx");
    }

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn start_uses_seed_value_or_generates_a_playable_puzzle() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            TextPlugin,
            InputPlugin,
            InputFocusPlugin,
            ButtonPlugin,
            keyboard_navigation_plugin,
        ))
        .init_resource::<PuzzleSettings>()
        .init_resource::<crate::plugins::common::clipboard::ClipboardResource>()
        .init_resource::<NextState<ScreenState>>()
        .insert_resource(State::new(ScreenState::NewPuzzle));
        let world = app.world_mut();
        let window = world.spawn((Window::default(), PrimaryWindow)).id();
        let start = world.spawn(StartButton).observe(start_puzzle).id();
        world.spawn((
            PuzzleTypeDropdown,
            DropdownContainer {
                selected: PuzzleType::Classic as usize,
                options: vec![PuzzleType::Classic.title().into()],
            },
        ));
        let seed_input = world.spawn((SeedTextInput, TextInput)).id();
        world.trigger(Activate { entity: start });

        let seed = &app.world().resource::<PuzzleSettings>().seed;
        assert_eq!(seed.len(), 16);
        assert!(seed.bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert!(matches!(
            app.world().resource::<NextState<ScreenState>>(),
            NextState::Pending(ScreenState::Game)
        ));
        let puzzle = ClassicPuzzle::from_seed(seed);
        assert_eq!(
            ClassicPuzzle::count_solutions_bounded_iterative(puzzle, 2),
            1
        );

        let world = app.world_mut();
        world.resource_mut::<NextState<ScreenState>>().reset();

        for (key_code, logical_key) in [
            (KeyCode::ArrowUp, Key::ArrowUp),
            (KeyCode::Enter, Key::Enter),
            (KeyCode::KeyR, Key::Character("Random...".into())),
            (KeyCode::ArrowDown, Key::ArrowDown),
        ] {
            app.world_mut().write_message(KeyboardInput {
                key_code,
                logical_key,
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window,
            });
            app.update();
        }

        assert_eq!(app.world().resource::<InputFocus>().get(), Some(start));
        assert!(matches!(
            app.world().resource::<NextState<ScreenState>>(),
            NextState::Unchanged
        ));

        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::Enter,
            logical_key: Key::Enter,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        });
        app.update();
        assert_eq!(app.world().resource::<PuzzleSettings>().seed, "Random...");

        for (focus, keys) in [
            (
                start,
                [
                    (KeyCode::Enter, Key::Enter),
                    (KeyCode::ArrowUp, Key::ArrowUp),
                ],
            ),
            (
                seed_input,
                [
                    (KeyCode::ArrowDown, Key::ArrowDown),
                    (KeyCode::Space, Key::Space),
                ],
            ),
        ] {
            let world = app.world_mut();
            world.resource_mut::<NextState<ScreenState>>().reset();
            world
                .resource_mut::<InputFocus>()
                .set(focus, bevy::input_focus::FocusCause::Navigated);
            world.resource_mut::<PuzzleSettings>().seed.clear();
            if focus == seed_input {
                *world.get_mut::<EditableText>(seed_input).unwrap() = EditableText::default();
                world.write_message(KeyboardInput {
                    key_code: KeyCode::KeyR,
                    logical_key: Key::Character("r".into()),
                    state: ButtonState::Pressed,
                    text: Some("Random...".into()),
                    repeat: false,
                    window,
                });
            }

            for (key_code, logical_key) in keys {
                world.write_message(KeyboardInput {
                    key_code,
                    logical_key,
                    state: ButtonState::Pressed,
                    text: None,
                    repeat: false,
                    window,
                });
            }
            app.update();
            let world = app.world();
            assert_eq!(world.resource::<PuzzleSettings>().seed, "Random...");
            assert_eq!(
                world.get::<EditableText>(seed_input).unwrap().value(),
                "Random..."
            );
            assert!(matches!(
                world.resource::<NextState<ScreenState>>(),
                NextState::Pending(ScreenState::Game)
            ));
        }
    }
}
