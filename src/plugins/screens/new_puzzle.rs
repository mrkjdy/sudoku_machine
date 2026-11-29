use bevy::{
    ecs::message::Messages,
    input::{keyboard::KeyboardInput, ButtonState},
    input_focus::{FocusCause, InputFocus},
    picking::{
        events::{Pointer, Press},
        Pickable,
    },
    prelude::*,
    ui_widgets::{Activate, ActivateOnPress, Button as WidgetButton},
};
use strum::IntoEnumIterator;

use crate::{
    plugins::common::{
        bundles::{
            dropdown::{
                self, dropdown_bundle, DropdownBundleOptions, DropdownButton, DropdownContainer,
                DropdownList,
            },
            text_input::{
                text_input_bundle, text_input_plugin, typing_system, TextInputBundleOptions,
                TextInputContainer,
            },
        },
        theme::{
            button::is_non_primary_activation,
            node::{
                ThemedBackgroundColor, ThemedBorderColor, ThemedBorderRadius, ThemedBorderRect,
            },
            text::{ThemedFontWeight, ThemedTextColor},
        },
    },
    plugins::nav::BackButton,
    puzzles::PuzzleType,
    utility::seed::SeedRng,
};

use super::{PuzzleSettings, ScreenState, PIXELS_PER_CH};

pub fn new_puzzle_menu_plugin(app: &mut App) {
    app.add_systems(OnEnter(ScreenState::NewPuzzle), new_puzzle_menu_setup)
        .add_plugins((dropdown::dropdown_plugin, text_input_plugin))
        .add_systems(
            Update,
            (
                description_system.run_if(in_state(ScreenState::NewPuzzle)),
                navigate_new_puzzle.after(typing_system),
            ),
        );
}

#[derive(Component)]
struct PuzzleTypeDropdown;

#[derive(Component)]
#[require(Text, ThemedFontWeight::Regular, ThemedTextColor)]
struct PuzzleTypeDescriptionText;

#[derive(Component)]
struct SeedTextInput;

#[derive(Component)]
#[require(
    Button,
    WidgetButton,
    ActivateOnPress,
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
        text_input_bundle(TextInputBundleOptions {
            placeholder_text: "Random...".into(),
            font_size: body_font_size,
            container_node: Node {
                margin: UiRect::bottom(Val::Px(40.0)),
                padding: UiRect::horizontal(Val::Px(5.0)),
                width,
                max_width,
                ..default()
            },
            ..Default::default()
        }),
    );

    let start_button_bundle = (
        StartButton,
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

#[allow(clippy::too_many_arguments)]
fn navigate_new_puzzle(
    mut keyboard: MessageReader<KeyboardInput>,
    #[cfg(not(target_family = "wasm"))] keys: Res<ButtonInput<KeyCode>>,
    seed: Option<Single<Entity, With<SeedTextInput>>>,
    back: Option<Single<Entity, With<BackButton>>>,
    start: Option<Single<Entity, With<StartButton>>>,
    dropdown: Option<Single<Entity, With<DropdownButton>>>,
    lists: Query<&Visibility, With<DropdownList>>,
    mut focus: ResMut<InputFocus>,
) {
    let (Some(seed), Some(start)) = (seed, start) else {
        keyboard.clear();
        return;
    };
    if lists
        .iter()
        .any(|visibility| *visibility == Visibility::Visible)
    {
        keyboard.clear();
        return;
    }
    let dropdown = dropdown.map(|button| *button);
    for event in keyboard.read() {
        if event.state != ButtonState::Pressed || event.repeat {
            continue;
        }
        let current = focus.get();
        let back = back.as_ref().map(|button| **button);
        let next = match event.key_code {
            KeyCode::ArrowUp if current == Some(*seed) => dropdown.or(back).unwrap_or(*seed),
            KeyCode::ArrowUp if current.is_some() && current == dropdown => back.unwrap_or(*seed),
            KeyCode::ArrowUp if current.is_some() && current == back => continue,
            KeyCode::ArrowUp => *seed,
            KeyCode::ArrowDown if current.is_some() && current == back => dropdown.unwrap_or(*seed),
            KeyCode::ArrowDown if current.is_some() && current == dropdown => *seed,
            KeyCode::ArrowDown => *start,
            // On Wasm, Tab remains available for leaving the browser canvas.
            #[cfg(not(target_family = "wasm"))]
            KeyCode::Tab => {
                let backward = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
                match current {
                    Some(entity) if Some(entity) == back => {
                        if backward {
                            *start
                        } else {
                            dropdown.unwrap_or(*seed)
                        }
                    }
                    Some(entity) if Some(entity) == dropdown => {
                        if backward {
                            back.unwrap_or(*start)
                        } else {
                            *seed
                        }
                    }
                    Some(entity) if entity == *seed => {
                        if backward {
                            dropdown.or(back).unwrap_or(*start)
                        } else {
                            *start
                        }
                    }
                    Some(entity) if entity == *start => {
                        if backward {
                            *seed
                        } else {
                            back.or(dropdown).unwrap_or(*seed)
                        }
                    }
                    _ if backward => *start,
                    _ => *seed,
                }
            }
            _ => continue,
        };
        if focus.get() != Some(next) {
            focus.set(next, FocusCause::Navigated);
        }
    }
}

fn start_puzzle(
    activation: On<Activate>,
    presses: Option<Res<Messages<Pointer<Press>>>>,
    dropdown: Single<&DropdownContainer, With<PuzzleTypeDropdown>>,
    seed_input: Single<&TextInputContainer, With<SeedTextInput>>,
    mut puzzle_settings: ResMut<PuzzleSettings>,
    mut next_screen_state: ResMut<NextState<ScreenState>>,
) {
    if is_non_primary_activation(activation.entity, presses.as_deref()) {
        return;
    }

    puzzle_settings.puzzle_type = PuzzleType::try_from(dropdown.selected).unwrap();
    puzzle_settings.seed = if seed_input.value.is_empty() {
        rand::rng().gen_seed()
    } else {
        seed_input.value.clone()
    };
    next_screen_state.set(ScreenState::Game);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::puzzles::classic::puzzle::ClassicPuzzle;
    use bevy::{
        input::{keyboard::Key, InputPlugin},
        input_focus::{InputDispatchPlugin, InputFocusPlugin},
        ui_widgets::ButtonPlugin,
        window::PrimaryWindow,
    };

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn start_uses_seed_value_or_generates_a_playable_puzzle() {
        let mut app = App::new();
        app.add_plugins((
            InputPlugin,
            InputFocusPlugin,
            InputDispatchPlugin,
            ButtonPlugin,
        ))
        .init_resource::<PuzzleSettings>()
        .init_resource::<NextState<ScreenState>>()
        .add_systems(Update, navigate_new_puzzle);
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
        let seed_input = world
            .spawn((
                SeedTextInput,
                TextInputContainer {
                    placeholder_text: "Random".into(),
                    value: String::new(),
                },
            ))
            .id();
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
        world
            .get_mut::<TextInputContainer>(seed_input)
            .unwrap()
            .value = "Random".into();
        world.resource_mut::<NextState<ScreenState>>().reset();

        for (key_code, logical_key) in [
            (KeyCode::ArrowUp, Key::ArrowUp),
            (KeyCode::Enter, Key::Enter),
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
        assert_eq!(app.world().resource::<PuzzleSettings>().seed, "Random");
    }
}
