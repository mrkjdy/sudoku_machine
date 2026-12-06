use std::time::Duration;

use bevy::{
    ecs::{message::Messages, schedule::common_conditions::resource_exists},
    input_focus::InputFocus,
    picking::Pickable,
    prelude::*,
    ui_widgets::Activate,
};

use crate::{
    plugins::{
        common::{
            bundles::puzzle_cell::{
                remember_focused_cell, PuzzleCell, PuzzleCellBoard, PuzzleCellEdited,
                PuzzleCellKind, PuzzleCellNeighborHighlight, PuzzleCellPosition,
                PUZZLE_CELL_NEIGHBOR_HIGHLIGHT_COLOR,
            },
            clipboard::ClipboardResource,
            svg::{icon_label, SvgIcon},
            theme::{
                node::{
                    ThemedBackgroundColor, ThemedBorderColor, ThemedBorderRadius, ThemedBorderRect,
                },
                text::{ThemedFontWeight, ThemedTextColor},
                Theme,
            },
            Interaction,
        },
        nav::{go_back, nav_button_bundle, PauseButton, SeedButton},
        puzzles::classic::{classic_puzzle_bundle, ClassicGridState},
    },
    puzzles::{
        classic::{
            grid::{ClassicGrid, NUM_COLS, NUM_ROWS},
            puzzle::ClassicPuzzle,
        },
        PuzzleMeta, PuzzleType,
    },
};

use super::{PuzzleSettings, ScreenState};

#[derive(Component)]
struct GamePuzzlePanel;

#[derive(Component)]
struct GameTimerText;

#[derive(Component)]
struct SeedCopyIcon;

#[derive(Component)]
struct SeedCopyFeedbackTimer(Timer);

#[derive(Component)]
struct GameHeader;

#[derive(Component)]
struct GameTitleSeedGroup;

#[derive(Component)]
struct GameTimerContainer;

#[derive(Resource, Default)]
struct GameTimer {
    elapsed: Duration,
    last_displayed_seconds: u64,
}

type PuzzleCellHighlightQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static PuzzleCellPosition,
        &'static mut BackgroundColor,
        Option<&'static mut PuzzleCellNeighborHighlight>,
        Option<&'static PuzzleCellKind>,
        &'static Interaction,
    ),
    With<PuzzleCell>,
>;

const COPY_ICON: &str = "icons/copy.svg";
const CHECK_ICON: &str = "icons/check.svg";

pub fn game_plugin(app: &mut App) {
    app.add_message::<PuzzleCellEdited>()
        .add_systems(OnEnter(ScreenState::Game), game_setup)
        .add_systems(
            OnExit(ScreenState::Game),
            (clear_classic_grid_state, clear_game_timer),
        )
        .add_systems(
            Update,
            (
                remember_focused_cell,
                classic_puzzle_cell_apply_edit_system
                    .run_if(in_state(ScreenState::Game))
                    .run_if(resource_exists::<ClassicGridState>),
                classic_puzzle_neighbor_highlight_system
                    .run_if(in_state(ScreenState::Game))
                    .run_if(resource_exists::<ClassicGridState>),
                game_header_layout_system.run_if(in_state(ScreenState::Game)),
                game_timer_system
                    .run_if(in_state(ScreenState::Game))
                    .run_if(resource_exists::<GameTimer>),
                seed_copy_feedback_system.run_if(in_state(ScreenState::Game)),
            ),
        );
}

fn game_setup(mut commands: Commands, puzzle_settings: Res<PuzzleSettings>) {
    commands.insert_resource(GameTimer::default());

    let classic_grid = match puzzle_settings.puzzle_type {
        PuzzleType::Classic => {
            let puzzle = ClassicPuzzle::from_seed(&puzzle_settings.seed);
            let grid = puzzle.grid;
            commands.insert_resource(ClassicGridState::new(grid));
            commands.insert_resource(PuzzleCellBoard::new(NUM_ROWS, NUM_COLS));
            Some(grid)
        }
        #[cfg(debug_assertions)]
        _ => None,
    };

    let container_entity = commands
        .spawn((
            DespawnOnExit(ScreenState::Game),
            Node {
                width: Val::Percent(96.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::FlexStart,
                padding: UiRect::vertical(Val::Px(24.0)),
                row_gap: Val::Px(24.0),
                ..default()
            },
        ))
        .id();

    let header_entity = commands
        .spawn((
            GameHeader,
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::FlexStart,
                flex_wrap: FlexWrap::Wrap,
                row_gap: Val::Px(12.0),
                column_gap: Val::Px(16.0),
                ..default()
            },
            ChildOf(container_entity),
        ))
        .id();

    commands.entity(header_entity).with_children(|header| {
        header
            .spawn((
                PauseButton,
                #[cfg(any(
                    all(target_family = "wasm", feature = "browser-test-ui"),
                    all(not(target_family = "wasm"), feature = "native-test-ui"),
                ))]
                super::super::test_ui::UiControl::Pause,
                nav_button_bundle(
                    Node {
                        width: Val::Px(80.0),
                        height: Val::Px(60.0),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    "icons/pause.svg",
                    "Pause",
                ),
            ))
            .observe(go_back);
        if classic_grid.is_some() {
            header
                .spawn((
                    GameTitleSeedGroup,
                    Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(8.0),
                        margin: UiRect::horizontal(Val::Auto),
                        ..default()
                    },
                ))
                .with_children(|info| {
                    info.spawn((
                        Text::new(ClassicPuzzle::title()),
                        TextFont::from_font_size(30.0),
                        ThemedFontWeight::Bold,
                        ThemedTextColor,
                        TextLayout::justify(Justify::Center),
                    ));
                    info.spawn((
                        SeedButton,
                        #[cfg(any(
                            all(target_family = "wasm", feature = "browser-test-ui"),
                            all(not(target_family = "wasm"), feature = "native-test-ui"),
                        ))]
                        super::super::test_ui::UiControl::CopySeed,
                        ThemedBackgroundColor,
                        ThemedBorderColor,
                        ThemedBorderRadius,
                        ThemedBorderRect,
                        Node {
                            padding: UiRect::horizontal(Val::Px(16.0)),
                            height: Val::Px(44.0),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::SpaceBetween,
                            column_gap: Val::Px(12.0),
                            min_width: Val::Px(220.0),
                            ..default()
                        },
                        children![
                            (
                                #[cfg(any(
                                    all(target_family = "wasm", feature = "browser-test-ui"),
                                    all(not(target_family = "wasm"), feature = "native-test-ui"),
                                ))]
                                super::super::test_ui::GameSeedLabel,
                                ThemedTextColor,
                                ThemedFontWeight::Regular,
                                Text::from(puzzle_settings.seed.clone()),
                                Pickable::IGNORE,
                                TextFont::from_font_size(20.0),
                                TextLayout::justify(Justify::Left),
                            ),
                            (
                                SeedCopyIcon,
                                Pickable::IGNORE,
                                SvgIcon::new(COPY_ICON).with_preload(CHECK_ICON),
                                Node {
                                    width: Val::Px(24.0),
                                    height: Val::Px(24.0),
                                    flex_shrink: 0.0,
                                    ..default()
                                },
                            ),
                            icon_label("Copy seed"),
                        ],
                    ))
                    .observe(copy_seed);
                });
        }

        header.spawn((
            GameTimerContainer,
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexEnd,
                justify_content: JustifyContent::Center,
                margin: UiRect::left(if classic_grid.is_some() {
                    Val::ZERO
                } else {
                    Val::Auto
                }),
                padding: UiRect::all(Val::Px(12.0)),
                row_gap: Val::Px(4.0),
                flex_shrink: 0.0,
                ..default()
            },
            ThemedBackgroundColor,
            ThemedBorderColor,
            ThemedBorderRadius,
            ThemedBorderRect,
            children![(
                GameTimerText,
                ThemedTextColor,
                ThemedFontWeight::Bold,
                Text::from("0:00"),
                TextFont::from_font_size(28.0),
                TextLayout::justify(Justify::Right),
            )],
        ));
    });

    if let Some(grid) = classic_grid {
        let puzzle_panel = commands
            .spawn((
                GamePuzzlePanel,
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    // Keep the board below the header when the panel is taller than the board.
                    justify_content: JustifyContent::FlexStart,
                    ..default()
                },
                ChildOf(container_entity),
            ))
            .id();

        commands
            .entity(puzzle_panel)
            .with_children(|puzzle_parent| {
                puzzle_parent.spawn(classic_puzzle_bundle(grid));
            });
    }
}

fn clear_classic_grid_state(mut commands: Commands, mut edits: ResMut<Messages<PuzzleCellEdited>>) {
    edits.clear();
    commands.remove_resource::<ClassicGridState>();
    commands.remove_resource::<PuzzleCellBoard>();
}

fn clear_game_timer(mut commands: Commands) {
    commands.remove_resource::<GameTimer>();
}

fn game_header_layout_system(
    mut commands: Commands,
    header_query: Query<(Entity, &ComputedNode, &Children), With<GameHeader>>,
    nav_query: Query<(Entity, &ComputedNode), With<PauseButton>>,
    title_query: Query<(Entity, &ComputedNode), With<GameTitleSeedGroup>>,
    mut timer_query: Query<(Entity, &ComputedNode, &mut Node), With<GameTimerContainer>>,
) {
    let Ok((header_entity, header_node, header_children)) = header_query.single() else {
        return;
    };
    let Ok((nav_entity, nav_node)) = nav_query.single() else {
        return;
    };
    let Ok((title_entity, title_node)) = title_query.single() else {
        return;
    };
    let Ok((timer_entity, timer_node, mut timer_style)) = timer_query.single_mut() else {
        return;
    };

    let available_width = header_node.size().x;
    if available_width <= 0.0 {
        return;
    }

    let nav_width = nav_node.size().x;
    let title_width = title_node.size().x;
    let timer_width = timer_node.size().x;
    if nav_width <= 0.0 || title_width <= 0.0 || timer_width <= 0.0 {
        return;
    }

    const HEADER_COLUMN_GAP: f32 = 16.0;
    let total_required = nav_width + title_width + timer_width + (2.0 * HEADER_COLUMN_GAP);

    let fits_one_row = total_required <= available_width;
    let desired_children: [Entity; 3] = if fits_one_row {
        [nav_entity, title_entity, timer_entity]
    } else {
        [nav_entity, timer_entity, title_entity]
    };

    let current_children: &[Entity] = header_children;
    let needs_reorder = if current_children.len() != desired_children.len() {
        true
    } else {
        current_children
            .iter()
            .zip(desired_children.iter())
            .any(|(current, desired)| current != desired)
    };

    if needs_reorder {
        // Use auto margins to align each row without also distributing space via SpaceBetween.
        timer_style.margin.left = if fits_one_row { Val::ZERO } else { Val::Auto };
        commands
            .entity(header_entity)
            .replace_children(&desired_children);
    }
}

fn game_timer_system(
    time: Res<Time>,
    mut game_timer: ResMut<GameTimer>,
    mut timer_text_query: Query<&mut Text, With<GameTimerText>>,
) {
    let mut timer_text = timer_text_query
        .single_mut()
        .expect("exactly one GameTimerText should exist");

    game_timer.elapsed += time.delta();
    let total_seconds = game_timer.elapsed.as_secs();
    if total_seconds == game_timer.last_displayed_seconds {
        return;
    }

    game_timer.last_displayed_seconds = total_seconds;
    let minutes = total_seconds / 60;
    let seconds = total_seconds % 60;
    timer_text.0 = format!("{minutes:01}:{seconds:02}");
}

fn copy_seed(
    activation: On<Activate>,
    buttons: Query<&Children, With<SeedButton>>,
    mut icon_query: Query<(Entity, &mut SvgIcon), With<SeedCopyIcon>>,
    clipboard: Option<ResMut<ClipboardResource>>,
    puzzle_settings: Res<PuzzleSettings>,
    mut commands: Commands,
) {
    let (Ok(children), Some(mut clipboard)) = (buttons.get(activation.entity), clipboard) else {
        return;
    };
    if !clipboard.copy(&puzzle_settings.seed) {
        return;
    }

    for child in children.iter() {
        if let Ok((icon_entity, mut icon)) = icon_query.get_mut(child) {
            icon.source = CHECK_ICON;
            commands
                .entity(icon_entity)
                .insert(SeedCopyFeedbackTimer(Timer::from_seconds(
                    1.5,
                    TimerMode::Once,
                )));
        }
    }
}

fn seed_copy_feedback_system(
    time: Res<Time>,
    mut commands: Commands,
    mut query: Query<(Entity, &mut SeedCopyFeedbackTimer, &mut SvgIcon), With<SeedCopyIcon>>,
) {
    for (entity, mut feedback_timer, mut icon) in &mut query {
        if feedback_timer.0.tick(time.delta()).is_finished() {
            icon.source = COPY_ICON;
            commands.entity(entity).remove::<SeedCopyFeedbackTimer>();
        }
    }
}

fn classic_puzzle_cell_apply_edit_system(
    mut events: MessageReader<PuzzleCellEdited>,
    mut grid_state: ResMut<ClassicGridState>,
) {
    for event in events.read() {
        grid_state.set(event.position.row, event.position.col, event.value);
    }
}

fn classic_puzzle_neighbor_highlight_system(
    theme: Res<Theme>,
    input_focus: Res<InputFocus>,
    mut commands: Commands,
    position_query: Query<&PuzzleCellPosition, With<PuzzleCell>>,
    mut cell_query: PuzzleCellHighlightQuery,
) {
    let Some(current) = input_focus.get() else {
        for (entity, _, mut background, highlight, kind, _) in &mut cell_query {
            if highlight.is_some() {
                *background = BackgroundColor(base_color_for_kind(&theme, kind));
                commands
                    .entity(entity)
                    .remove::<PuzzleCellNeighborHighlight>();
            }
        }
        return;
    };

    let focus_position = match position_query.get(current) {
        Ok(position) => position,
        Err(_) => {
            for (entity, _, mut background, highlight, kind, _) in &mut cell_query {
                if highlight.is_some() {
                    *background = BackgroundColor(base_color_for_kind(&theme, kind));
                    commands
                        .entity(entity)
                        .remove::<PuzzleCellNeighborHighlight>();
                }
            }
            return;
        }
    };

    let mut neighbor_mask = [[false; NUM_COLS]; NUM_ROWS];
    for (row, col) in ClassicGrid::neighbor_positions(focus_position.row, focus_position.col) {
        neighbor_mask[row][col] = true;
    }

    for (entity, position, mut background, highlight, kind, interaction) in &mut cell_query {
        let should_highlight = neighbor_mask[position.row][position.col];
        let base_color = base_color_for_kind(&theme, kind);
        if should_highlight {
            if let Some(mut highlight) = highlight {
                highlight.previous = base_color;
                if *interaction != Interaction::Hovered {
                    *background = BackgroundColor(PUZZLE_CELL_NEIGHBOR_HIGHLIGHT_COLOR);
                }
            } else {
                if *interaction != Interaction::Hovered {
                    *background = BackgroundColor(PUZZLE_CELL_NEIGHBOR_HIGHLIGHT_COLOR);
                }
                commands.entity(entity).insert(PuzzleCellNeighborHighlight {
                    previous: base_color,
                });
            }
        } else if highlight.is_some() {
            *background = BackgroundColor(base_color);
            commands
                .entity(entity)
                .remove::<PuzzleCellNeighborHighlight>();
        }
    }
}

fn base_color_for_kind(theme: &Theme, kind: Option<&PuzzleCellKind>) -> Color {
    if kind.is_some_and(|k| matches!(k, PuzzleCellKind::Given)) {
        theme.puzzle_given_background_color()
    } else {
        theme.button_normal_background_color()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::{
        common::theme::{
            focus::{focus_plugin, test_support::queue_mouse_press},
            node::themed_node_plugin,
        },
        nav::nav_plugin,
    };
    use bevy::{
        input::{
            keyboard::{Key, KeyboardInput},
            ButtonState, InputPlugin,
        },
        input_focus::InputFocusPlugin,
        picking::DefaultPickingPlugins,
        state::app::StatesPlugin,
        window::PrimaryWindow,
    };

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn escape_clears_cell_focus_before_returning_home() {
        let mut app = game_app();

        let world = app.world_mut();
        let window = world
            .query_filtered::<Entity, With<PrimaryWindow>>()
            .single(world)
            .unwrap();
        let (cell, position) = world
            .query::<(Entity, &PuzzleCellPosition, &PuzzleCellKind)>()
            .iter(world)
            .find(|(_, position, kind)| {
                **kind == PuzzleCellKind::Editable && position.col + 1 < NUM_COLS
            })
            .map(|(cell, position, _)| (cell, *position))
            .unwrap();
        queue_mouse_press(world, window, Some(cell), MouseButton::Left);
        press_key(&mut app, KeyCode::Digit4, Key::Character("4".into()), false);

        let world = app.world_mut();
        assert_eq!(world.resource::<InputFocus>().get(), Some(cell));
        assert_ne!(
            world.get::<BorderColor>(cell),
            Some(&BorderColor::all(Color::NONE))
        );
        assert_eq!(
            world
                .resource::<ClassicGridState>()
                .get(position.row, position.col),
            Some(4)
        );

        queue_mouse_press(world, window, None, MouseButton::Left);
        app.update();
        let world = app.world_mut();
        assert_eq!(world.resource::<InputFocus>().get(), None);
        assert_eq!(
            world.get::<BorderColor>(cell),
            Some(&BorderColor::all(Color::NONE))
        );

        press_key(&mut app, KeyCode::ArrowRight, Key::ArrowRight, false);
        let world = app.world();
        let focused_cell = world.resource::<InputFocus>().get().unwrap();
        let focused_position = world.get::<PuzzleCellPosition>(focused_cell).unwrap();
        assert_eq!(focused_position.row, position.row);
        assert_eq!(focused_position.col, position.col + 1);
        assert_ne!(
            world.get::<BorderColor>(focused_cell),
            Some(&BorderColor::all(Color::NONE))
        );

        for repeat in [false, true] {
            press_key(&mut app, KeyCode::Escape, Key::Escape, repeat);
            let world = app.world();
            assert_eq!(world.resource::<InputFocus>().get(), None);
            assert_eq!(
                world.get::<BorderColor>(focused_cell),
                Some(&BorderColor::all(Color::NONE))
            );
            assert!(matches!(
                world.resource::<NextState<ScreenState>>(),
                NextState::Unchanged
            ));
            assert_eq!(
                world.resource::<State<ScreenState>>().get(),
                &ScreenState::Game
            );
        }

        press_key(&mut app, KeyCode::Escape, Key::Escape, false);
        app.update();
        assert_eq!(
            app.world().resource::<State<ScreenState>>().get(),
            &ScreenState::Home
        );
    }

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn arrows_navigate_between_header_and_grid() {
        let mut app = game_app();
        let world = app.world_mut();
        let pause = world
            .query_filtered::<Entity, With<PauseButton>>()
            .single(world)
            .unwrap();
        let seed = world
            .query_filtered::<Entity, With<SeedButton>>()
            .single(world)
            .unwrap();

        for (code, key, target) in [
            (KeyCode::ArrowLeft, Key::ArrowLeft, pause),
            (KeyCode::ArrowRight, Key::ArrowRight, seed),
            (KeyCode::ArrowLeft, Key::ArrowLeft, pause),
            (KeyCode::ArrowRight, Key::ArrowRight, seed),
        ] {
            press_key(&mut app, code, key, false);
            assert_eq!(app.world().resource::<InputFocus>().get(), Some(target));
        }

        for (code, key, column) in [
            (KeyCode::ArrowDown, Key::ArrowDown, 0),
            (KeyCode::ArrowRight, Key::ArrowRight, 1),
        ] {
            press_key(&mut app, code, key, false);
            let cell = app.world().resource::<InputFocus>().get().unwrap();
            let position = app.world().get::<PuzzleCellPosition>(cell).unwrap();
            assert_eq!((position.row, position.col), (0, column));
        }

        let last_cell = app.world().resource::<InputFocus>().get();
        press_key(&mut app, KeyCode::ArrowUp, Key::ArrowUp, false);
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(seed));
        press_key(&mut app, KeyCode::ArrowDown, Key::ArrowDown, false);
        assert_eq!(app.world().resource::<InputFocus>().get(), last_cell);
    }

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn digit_before_arrow_in_one_update_edits_the_original_cell() {
        let mut app = game_app();
        let world = app.world_mut();
        let (cell, position) = world
            .query::<(Entity, &PuzzleCellPosition, &PuzzleCellKind)>()
            .iter(world)
            .find(|(_, position, kind)| {
                **kind == PuzzleCellKind::Editable && position.col + 1 < NUM_COLS
            })
            .map(|(cell, position, _)| (cell, *position))
            .unwrap();
        world
            .resource_mut::<InputFocus>()
            .set(cell, bevy::input_focus::FocusCause::Navigated);
        let neighbor_before = world
            .resource::<ClassicGridState>()
            .get(position.row, position.col + 1);
        for (key_code, logical_key) in [
            (KeyCode::Digit4, Key::Character("4".into())),
            (KeyCode::ArrowRight, Key::ArrowRight),
        ] {
            world.write_message(KeyboardInput {
                key_code,
                logical_key,
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window: Entity::PLACEHOLDER,
            });
        }
        app.update();

        let world = app.world();
        let grid = world.resource::<ClassicGridState>();
        assert_eq!(grid.get(position.row, position.col), Some(4));
        assert_eq!(grid.get(position.row, position.col + 1), neighbor_before);
        let focused = world.resource::<InputFocus>().get().unwrap();
        let focused_position = world.get::<PuzzleCellPosition>(focused).unwrap();
        assert_eq!(
            (focused_position.row, focused_position.col),
            (position.row, position.col + 1)
        );
    }

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn cell_press_then_escape_and_digit_in_one_update_edits_the_pressed_cell() {
        let mut app = game_app();
        let world = app.world_mut();
        let window = world
            .query_filtered::<Entity, With<PrimaryWindow>>()
            .single(world)
            .unwrap();
        let mut editable = world.query::<(Entity, &PuzzleCellPosition, &PuzzleCellKind)>();
        let mut cells = editable
            .iter(world)
            .filter(|(_, _, kind)| **kind == PuzzleCellKind::Editable);
        let (previous, previous_position, _) = cells.next().unwrap();
        let (pressed, pressed_position, _) = cells.next().unwrap();
        let (previous_position, pressed_position) = (*previous_position, *pressed_position);
        world.resource_mut::<PuzzleCellBoard>().last_focused_cell = Some(previous);
        queue_mouse_press(world, window, Some(pressed), MouseButton::Left);
        for (key_code, logical_key) in [
            (KeyCode::Escape, Key::Escape),
            (KeyCode::Digit4, Key::Character("4".into())),
        ] {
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
        let grid = world.resource::<ClassicGridState>();
        assert_eq!(grid.get(previous_position.row, previous_position.col), None);
        assert_eq!(
            grid.get(pressed_position.row, pressed_position.col),
            Some(4)
        );
        assert_eq!(world.resource::<InputFocus>().get(), Some(pressed));
    }

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn pending_edit_does_not_reach_the_board_recreated_by_continue() {
        let mut app = game_app();
        app.add_plugins(super::super::home::home_menu_plugin);
        let world = app.world_mut();
        let (cell, position, _) = world
            .query::<(Entity, &PuzzleCellPosition, &PuzzleCellKind)>()
            .iter(world)
            .find(|(_, _, kind)| **kind == PuzzleCellKind::Editable)
            .unwrap();
        let position = *position;
        world
            .resource_mut::<InputFocus>()
            .set(cell, bevy::input_focus::FocusCause::Navigated);

        queue_key(world, KeyCode::Digit4, Key::Character("4".into()), false);
        queue_key(world, KeyCode::KeyP, Key::Character("p".into()), false);
        queue_key(world, KeyCode::Enter, Key::Enter, false);
        app.update();
        assert_eq!(
            app.world().resource::<State<ScreenState>>().get(),
            &ScreenState::Home
        );

        let world = app.world_mut();
        queue_key(world, KeyCode::ArrowUp, Key::ArrowUp, false);
        queue_key(world, KeyCode::Enter, Key::Enter, false);
        app.update();
        let world = app.world();
        assert_eq!(
            world.resource::<State<ScreenState>>().get(),
            &ScreenState::Game
        );
        assert_eq!(
            world
                .resource::<ClassicGridState>()
                .get(position.row, position.col),
            None
        );
    }

    fn game_app() -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            StatesPlugin,
            InputPlugin,
            InputFocusPlugin,
            DefaultPickingPlugins,
        ))
        .insert_state(ScreenState::Game)
        .init_resource::<PuzzleSettings>()
        .init_resource::<Theme>()
        .add_plugins((focus_plugin, themed_node_plugin, nav_plugin, game_plugin));
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.update();

        app
    }

    fn press_key(app: &mut App, key_code: KeyCode, logical_key: Key, repeat: bool) {
        queue_key(app.world_mut(), key_code, logical_key, repeat);
        app.update();
    }

    fn queue_key(world: &mut World, key_code: KeyCode, logical_key: Key, repeat: bool) {
        world.write_message(KeyboardInput {
            key_code,
            logical_key,
            state: ButtonState::Pressed,
            text: None,
            repeat,
            window: Entity::PLACEHOLDER,
        });
    }
}
