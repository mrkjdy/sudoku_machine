use bevy::{
    input_focus::{FocusCause, FocusGained, InputFocus, InputFocusSystems},
    picking::Pickable,
    prelude::*,
    text::EditableText,
    ui::UiSystems,
    ui_widgets::{Activate, ScrollIntoView},
};
use strum::IntoEnumIterator;

use crate::{
    plugins::common::{
        bundles::{
            dropdown::{self, dropdown_bundle, DropdownBundleOptions, DropdownContainer},
            text_input::{text_input_bundle, TextInputEdits},
            touch_scroll::TouchScrollArea,
        },
        scene::BundleScene,
        theme::{
            button::ActionButton,
            node::{
                ThemedBackgroundColor, ThemedBorderColor, ThemedBorderRadius, ThemedBorderRect,
            },
            text::{ThemedFontWeight, ThemedTextColor},
        },
    },
    plugins::keyboard_navigation::MenuTarget,
    plugins::nav::menu_header,
    plugins::puzzles::{request_start, PlaythroughPersistence},
    puzzles::{GameSession, PuzzleType},
    utility::seed::SeedRng,
};

use super::{ScreenState, MENU_CONTROL_MIN_HEIGHT};

#[cfg(target_family = "wasm")]
mod browser_seed;

const FORM_MAX_WIDTH: Val = Val::Rem(34.0);
const BODY_FONT_SIZE: FontSize = FontSize::Rem(1.0);

pub fn new_puzzle_menu_plugin(app: &mut App) {
    #[cfg(target_family = "wasm")]
    app.add_plugins(browser_seed::browser_seed_plugin);

    app.add_systems(OnEnter(ScreenState::NewPuzzle), new_puzzle_menu_setup)
        .add_plugins(dropdown::dropdown_plugin)
        .add_systems(
            Update,
            (description_system, show_save_error).run_if(in_state(ScreenState::NewPuzzle)),
        )
        .add_systems(
            PostUpdate,
            (size_form_tail, reveal_form_control)
                .chain()
                .after(InputFocusSystems::FocusChangeEvents)
                .after(UiSystems::PostLayout)
                .run_if(in_state(ScreenState::NewPuzzle)),
        );
}

#[derive(Component, Clone, Default)]
#[cfg_attr(
    all(target_family = "wasm", feature = "browser-test-ui"),
    require(super::super::test_ui::UiControl::NewPuzzleForm)
)]
struct NewPuzzleForm {
    reveal: Option<Entity>,
    size: Vec2,
    content_height: f32,
}

#[derive(Component, Clone, Default)]
struct NewPuzzleContent;

#[derive(Component, Clone, Default)]
struct NewPuzzleScrollTail;

#[derive(Component)]
struct PuzzleTypeDropdown;

#[derive(Component, Clone, Default)]
struct SwitchSaveError;

type ChangedSaveError = (With<SwitchSaveError>, Changed<Text>);

#[derive(Component, Clone, Default)]
#[require(Text, ThemedFontWeight::Regular, ThemedTextColor)]
struct PuzzleTypeDescriptionText;

#[derive(Component)]
#[require(MenuTarget::Seed)]
#[cfg_attr(
    any(
        all(target_family = "wasm", feature = "browser-test-ui"),
        all(not(target_family = "wasm"), feature = "native-test-ui"),
    ),
    require(
        super::super::test_ui::UiControl::SeedInput,
        super::super::test_ui::SeedInputValue
    )
)]
struct SeedTextInput;

#[derive(Component, Clone, Default)]
#[require(
    ActionButton,
    MenuTarget::Start,
    ThemedBackgroundColor,
    ThemedBorderColor,
    ThemedBorderRadius,
    ThemedBorderRect
)]
#[cfg_attr(
    any(
        all(target_family = "wasm", feature = "browser-test-ui"),
        all(not(target_family = "wasm"), feature = "native-test-ui"),
    ),
    require(super::super::test_ui::UiControl::Start)
)]
struct StartButton;

fn new_puzzle_menu_setup(mut commands: Commands) {
    let puzzle_type = PuzzleType::default();
    let description = puzzle_type.description().trim_end();

    commands.spawn_scene(bsn! {
        ~{DespawnOnExit(ScreenState::NewPuzzle)}
        NewPuzzleForm
        TouchScrollArea
        Node {
            width: percent(100.0),
            height: percent(100.0),
            align_items: AlignItems::Center,
            flex_direction: FlexDirection::Column,
            overflow: Overflow::scroll_y(),
        }
        on(reveal_on_focus)
        Children [
            NewPuzzleContent
            Node {
                width: percent(100.0),
                flex_shrink: 0.0,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: vh(1.5),
            }
            Children [
                @menu_header("New Puzzle")
                --
                Node {
                    width: percent(92.0),
                    max_width: FORM_MAX_WIDTH,
                    flex_direction: FlexDirection::Column,
                    flex_shrink: 0.0,
                    row_gap: vh(1.0),
                    padding: UiRect::axes(px(3.0), px(4.0)),
                }
                Children [
                    @section_heading("Type")
                    --
                    @puzzle_type_dropdown(puzzle_type)
                    --
                    @section_heading("Description")
                    --
                    PuzzleTypeDescriptionText
                    Text(description)
                    TextFont { font_size: BODY_FONT_SIZE }
                    --
                    @section_heading("Seed")
                    --
                    @seed_input()
                    --
                    @start_button()
                    --
                    SwitchSaveError
                    Text::default()
                    TextFont { font_size: BODY_FONT_SIZE }
                    ThemedTextColor
                ]
            ]
            --
            NewPuzzleScrollTail
            Pickable::IGNORE
            Node { width: percent(100.0), flex_shrink: 0.0 }
        ]
    });
}

fn reveal_on_focus(focus: On<FocusGained>, mut forms: Query<&mut NewPuzzleForm>) {
    if focus.cause == FocusCause::Navigated {
        if let Ok(mut form) = forms.get_mut(focus.entity) {
            form.reveal = Some(focus.original_event_target());
        }
    }
}

fn size_form_tail(
    form: Single<&ComputedNode, With<NewPuzzleForm>>,
    content: Single<(&ComputedNode, &UiGlobalTransform), With<NewPuzzleContent>>,
    start: Single<(&ComputedNode, &UiGlobalTransform), With<StartButton>>,
    mut tail: Single<&mut Node, With<NewPuzzleScrollTail>>,
) {
    let (content, content_transform) = content.into_inner();
    let (start, start_transform) = start.into_inner();
    let available = form.size().y;
    let height = if content.size().y > available {
        // Leave enough room for Start to reach the top of the scrollable form.
        let content_bottom = content_transform.affine().translation.y + content.size().y / 2.0;
        let start_top = start_transform.affine().translation.y - start.size().y / 2.0;
        (available - (content_bottom - start_top)).max(0.0) * form.inverse_scale_factor()
    } else {
        0.0
    };
    if tail.height != px(height) {
        tail.height = px(height);
    }
}

fn reveal_form_control(
    form: Single<(&ComputedNode, &mut NewPuzzleForm)>,
    focus: Res<InputFocus>,
    errors: Query<(Entity, &Text), ChangedSaveError>,
    mut commands: Commands,
) {
    let (layout, mut form) = form.into_inner();
    let resized = form.size != layout.size() || form.content_height != layout.content_size().y;
    form.size = layout.size();
    form.content_height = layout.content_size().y;
    let requested = form.reveal.take();
    if let Ok((entity, error)) = errors.single() {
        if !error.is_empty() {
            commands.trigger(ScrollIntoView { entity });
            return;
        }
    }
    if let Some(entity) = focus
        .get()
        .filter(|&entity| resized || requested == Some(entity))
    {
        commands.trigger(ScrollIntoView { entity });
    }
}

fn show_save_error(
    text: Single<&mut Text, With<SwitchSaveError>>,
    persistence: Option<Res<PlaythroughPersistence>>,
) {
    let mut text = text.into_inner();
    let message = if persistence.is_some_and(|persistence| persistence.switch_failed) {
        "Could not save the current puzzle. Try Start again or return Home to continue it."
    } else {
        ""
    };
    if text.0 != message {
        text.0 = message.into();
    }
}

fn section_heading(label: &'static str) -> impl Scene {
    bsn! {
        Text(label)
        TextFont { font_size: BODY_FONT_SIZE }
        ThemedFontWeight::Bold
        ThemedTextColor
    }
}

fn puzzle_type_dropdown(puzzle_type: PuzzleType) -> impl Scene {
    BundleScene(move || {
        (
            PuzzleTypeDropdown,
            dropdown_bundle(DropdownBundleOptions {
                selected: puzzle_type as usize,
                options: PuzzleType::iter().map(|pt| pt.title().into()).collect(),
                text_font: TextFont {
                    font_size: BODY_FONT_SIZE,
                    ..default()
                },
                button_node: Node {
                    padding: UiRect::axes(rem(0.5), rem(0.25)),
                    min_height: MENU_CONTROL_MIN_HEIGHT,
                    ..default()
                },
                ..default()
            }),
        )
    })
}

fn seed_input() -> impl Scene {
    BundleScene(|| {
        (
            SeedTextInput,
            text_input_bundle(
                "Random...",
                BODY_FONT_SIZE,
                Node {
                    padding: UiRect::axes(rem(0.5), rem(0.5)),
                    min_height: MENU_CONTROL_MIN_HEIGHT,
                    ..default()
                },
            ),
        )
    })
}

fn start_button() -> impl Scene {
    bsn! {
        StartButton
        Node {
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            padding: UiRect::axes(rem(0.5), rem(0.25)),
            min_height: MENU_CONTROL_MIN_HEIGHT,
        }
        on(start_puzzle)
        Children [
            Text("Start")
            TextFont { font_size: FontSize::Rem(1.2) }
            ThemedFontWeight::Bold
            ThemedTextColor
            ~{Pickable::IGNORE}
        ]
    }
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
            .trim_end()
            .into();
    }
}

fn start_puzzle(
    _: On<Activate>,
    dropdown: Single<&DropdownContainer, With<PuzzleTypeDropdown>>,
    mut seed_input: Single<&mut EditableText, With<SeedTextInput>>,
    mut edits: TextInputEdits,
    next_screen_state: Res<NextState<ScreenState>>,
    mut commands: Commands,
) {
    if !matches!(*next_screen_state, NextState::Unchanged) || !edits.apply(&mut seed_input) {
        return;
    }

    let puzzle_type = PuzzleType::try_from(dropdown.selected).unwrap();
    let seed = seed_input.value().to_string();
    let seed = if seed.is_empty() {
        rand::rng().gen_seed()
    } else {
        seed
    };
    let session = GameSession::from_seed(puzzle_type, seed);
    commands.queue(move |world: &mut World| request_start(world, session));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::common::bundles::text_input::{text_input_plugin, TextInput};
    use crate::plugins::common::bundles::touch_scroll::touch_scroll_plugin;
    use crate::plugins::common::theme::{button::themed_button_plugin, focus::focus_plugin, Theme};
    use crate::plugins::keyboard_navigation::keyboard_navigation_plugin;
    use crate::plugins::puzzles::ActiveGame;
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
        scene::ScenePlugin,
        state::app::StatesPlugin,
        text::{EditableTextSystems, TextPlugin},
        ui::{widget::update_editable_text_styles, UiScale},
        ui_widgets::TextInputPlugin,
        window::{Ime, PrimaryWindow, WindowEvent},
    };

    fn focused_seed_app() -> (App, Entity, Entity) {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            ScenePlugin,
            TextPlugin,
            InputPlugin,
            InputFocusPlugin,
            TextInputPlugin,
            DefaultPickingPlugins,
            themed_button_plugin,
            focus_plugin,
            StatesPlugin,
            text_input_plugin,
            touch_scroll_plugin,
            new_puzzle_menu_plugin,
        ))
        .insert_state(ScreenState::NewPuzzle)
        .init_resource::<Theme>()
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

    #[cfg(debug_assertions)]
    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn selecting_a_puzzle_type_updates_the_description() {
        let (mut app, window, _) = focused_seed_app();
        for (key_code, logical_key) in [
            (KeyCode::ArrowUp, Key::ArrowUp),
            (KeyCode::Enter, Key::Enter),
            (KeyCode::ArrowDown, Key::ArrowDown),
            (KeyCode::Enter, Key::Enter),
        ] {
            app.world_mut().write_message(KeyboardInput {
                key_code,
                logical_key,
                window,
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
            });
            app.update();
        }

        let world = app.world_mut();
        let dropdown = world
            .query_filtered::<&DropdownContainer, With<PuzzleTypeDropdown>>()
            .single(world)
            .unwrap();
        assert_eq!(dropdown.selected, PuzzleType::FullKropki as usize);
        let description = world
            .query_filtered::<&Text, With<PuzzleTypeDescriptionText>>()
            .single(world)
            .unwrap();
        assert_eq!(
            description.0,
            PuzzleType::FullKropki.description().trim_end()
        );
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
            // Supply the picking hit without rendering a window.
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

            if let PointerId::Touch(id) = pointer {
                assert_eq!(
                    app.world().resource::<State<ScreenState>>().get(),
                    &ScreenState::NewPuzzle
                );
                let release = TouchInput {
                    phase: TouchPhase::Ended,
                    position: Vec2::ZERO,
                    window,
                    force: None,
                    id,
                };
                let world = app.world_mut();
                world.write_message(release);
                world.write_message(WindowEvent::TouchInput(release));
                app.update();
            }

            assert_eq!(
                app.world().resource::<State<ScreenState>>().get(),
                &ScreenState::Game
            );
            assert_eq!(app.world().resource::<ActiveGame>().seed(), expected_seed);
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
            keyboard_navigation_plugin,
        ))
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
        world.flush();

        let session = app.world().resource::<ActiveGame>();
        let seed = session.seed();
        assert_eq!(seed.len(), 16);
        assert!(seed.bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert!(matches!(
            app.world().resource::<NextState<ScreenState>>(),
            NextState::Pending(ScreenState::Game)
        ));
        assert_eq!(session.definition().unwrap().count_solutions_bounded(2), 1);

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
        assert_eq!(app.world().resource::<ActiveGame>().seed(), "Random...");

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
            world.remove_resource::<ActiveGame>();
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
            assert_eq!(world.resource::<ActiveGame>().seed(), "Random...");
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
