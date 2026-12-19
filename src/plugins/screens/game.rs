use std::time::Duration;

use bevy::{
    ecs::schedule::common_conditions::resource_exists,
    input_focus::InputFocus,
    picking::{events::PointerState, hover::Hovered, pointer::PointerButton, Pickable},
    prelude::*,
};

use crate::{
    plugins::{
        common::{
            bundles::puzzle_cell::{
                remember_focused_cell, sync_puzzle_cell_values, PuzzleCell, PuzzleCellBoard,
                PuzzleCellKind, PuzzleCellPosition, PUZZLE_CELL_NEIGHBOR_HIGHLIGHT_COLOR,
            },
            scene::BundleScene,
            theme::{
                button::{update_button_backgrounds, KeyboardButtonPresses},
                node::{
                    ThemedBackgroundColor, ThemedBorderColor, ThemedBorderRadius, ThemedBorderRect,
                },
                text::{ThemedFontWeight, ThemedTextColor},
                Theme,
            },
        },
        nav::{
            go_back, nav_button_bundle, PauseButton, NAV_BUTTON_HEIGHT, NAV_BUTTON_INSET,
            NAV_BUTTON_WIDTH,
        },
        puzzles::{
            classic::{classic_puzzle_bundle, fit_classic_digits, ClassicBoard},
            ActiveGame,
        },
    },
    puzzles::classic::grid::NUM_ROWS,
};

use super::ScreenState;

#[cfg(target_family = "wasm")]
mod browser_accessibility;
#[cfg(target_family = "wasm")]
mod browser_info;
mod info;
mod number_pad;

#[cfg(any(
    all(target_family = "wasm", feature = "browser-test-ui"),
    all(not(target_family = "wasm"), feature = "native-test-ui"),
))]
pub(in crate::plugins) use info::PuzzleInfoCopy;
pub(in crate::plugins) use info::{PuzzleInfoButton, PuzzleInfoDialog};
pub(in crate::plugins) use number_pad::{NumberPadKey, PadMode};

#[derive(Component, Clone, Default)]
struct GameTimerText {
    displayed_seconds: u64,
}

#[derive(Component, Clone, Default)]
struct GameHeader;

#[derive(Component, Clone, Default)]
struct GameTitle;

#[derive(Component)]
struct GameScreen;

#[derive(Component)]
struct GamePlayArea;

#[derive(Component)]
struct GameControls;

#[derive(Component, Clone, Default)]
#[require(
    ThemedBackgroundColor,
    ThemedBorderColor,
    ThemedBorderRadius,
    ThemedBorderRect
)]
struct GameTimerContainer;

type TimerContainerFilter = (With<GameTimerContainer>, Without<GameHeader>);

const HEADER_COLUMN_GAP: f32 = 16.0;
const GAME_ROW_GAP_VH: f32 = 2.0;
const MAX_BOARD_SIDE: f32 = 680.0;
const PAD_GAP: f32 = 12.0;
const LANDSCAPE_CONTROLS_WIDTH: f32 = 304.0;
const NARROW_LANDSCAPE_CONTROLS_WIDTH: f32 = 224.0;
const WIDE_PLAY_AREA_MIN_WIDTH: f32 = 520.0;
const LANDSCAPE_VERTICAL_INSET: f32 = 12.0;
const NARROW_HEADER_ROW_HEIGHT: f32 = 44.0;
const NARROW_HEADER_ROW_GAP: f32 = 6.0;

pub fn game_plugin(app: &mut App) {
    #[cfg(not(target_family = "wasm"))]
    app.add_message::<bevy::a11y::ActionRequest>().add_systems(
        Update,
        number_pad::activate_accessible_key.run_if(in_state(ScreenState::Game)),
    );

    #[cfg(target_family = "wasm")]
    app.init_non_send::<Option<browser_accessibility::BrowserGrid>>()
        .add_systems(
            PostUpdate,
            browser_accessibility::sync_board.after(bevy::ui::UiSystems::PostLayout),
        );

    app.init_resource::<number_pad::PadMode>()
        .add_systems(OnEnter(ScreenState::Game), game_setup)
        .add_systems(OnExit(ScreenState::Game), clear_game_board)
        .add_systems(
            Update,
            (
                info::update_elapsed.run_if(resource_exists::<PuzzleInfoDialog>),
                info::despawn_closed_info,
            ),
        )
        // PreUpdate still has the screen that was active during the elapsed frame.
        .add_systems(
            PreUpdate,
            advance_game_time.run_if(in_state(ScreenState::Game)),
        )
        .add_systems(
            Update,
            (
                remember_focused_cell,
                sync_puzzle_cell_values
                    .run_if(in_state(ScreenState::Game))
                    .run_if(resource_exists::<ActiveGame>),
                update_cell_styles
                    .run_if(in_state(ScreenState::Game))
                    .run_if(resource_exists::<ActiveGame>),
                place_game_header.run_if(in_state(ScreenState::Game)),
                game_header_layout_system.run_if(in_state(ScreenState::Game)),
                layout_play_area.run_if(in_state(ScreenState::Game)),
                number_pad::sync_enabled
                    .before(update_button_backgrounds)
                    .run_if(in_state(ScreenState::Game)),
                number_pad::sync_mode.run_if(in_state(ScreenState::Game)),
                fit_classic_digits
                    .pipe(number_pad::fit_digits)
                    .after(sync_puzzle_cell_values)
                    .run_if(in_state(ScreenState::Game)),
                game_timer_system
                    .run_if(in_state(ScreenState::Game))
                    .run_if(resource_exists::<ActiveGame>),
            ),
        );
}

fn game_setup(mut commands: Commands, session: Res<ActiveGame>) {
    let container_entity = commands
        .spawn((
            GameScreen,
            DespawnOnExit(ScreenState::Game),
            Node {
                width: vw(100.0),
                height: vh(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::FlexStart,
                padding: UiRect::all(px(NAV_BUTTON_INSET)),
                row_gap: vh(GAME_ROW_GAP_VH),
                ..default()
            },
        ))
        .id();

    let title = session.definition().map(|_| session.puzzle_type().title());
    commands
        .spawn(ChildOf(container_entity))
        .apply_scene(game_header(title, session.elapsed()));

    if let Some(puzzle) = session.definition() {
        let side = puzzle.side();
        let play_area = commands
            .spawn((
                GamePlayArea,
                Pickable::IGNORE,
                Node {
                    width: percent(100.0),
                    flex_grow: 1.0,
                    flex_basis: Val::ZERO,
                    min_height: Val::ZERO,
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(PAD_GAP),
                    column_gap: px(PAD_GAP),
                    ..default()
                },
                ChildOf(container_entity),
            ))
            .with_child(classic_puzzle_bundle(puzzle, &session))
            .id();
        let controls = commands
            .spawn((
                GameControls,
                Pickable::IGNORE,
                Node {
                    max_width: percent(100.0),
                    flex_shrink: 0.0,
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(PAD_GAP),
                    ..default()
                },
                ChildOf(play_area),
            ))
            .id();
        number_pad::spawn(&mut commands, controls);
        commands.insert_resource(number_pad::PadMode::default());
        commands.insert_resource(PuzzleCellBoard::new(side, side));
    }
}

fn game_header(title: Option<&'static str>, elapsed: Duration) -> impl Scene {
    let timer_left_margin = if title.is_some() {
        Val::ZERO
    } else {
        Val::Auto
    };
    let timer_margin = UiRect::left(timer_left_margin);
    let title = title.map(|title| bsn_list! { @title_with_info(title) });
    let seconds = elapsed.as_secs();
    let timer_label = format_game_time(seconds);
    let timer = bsn! {
        GameTimerText { displayed_seconds: seconds }
        Text(timer_label)
    };
    #[cfg(any(
        all(target_family = "wasm", feature = "browser-test-ui"),
        all(not(target_family = "wasm"), feature = "native-test-ui"),
    ))]
    let timer = {
        use super::super::test_ui::{GameTimerStart, UiControl};

        let control = UiControl::GameTimer;
        let start = GameTimerStart {
            secs: seconds,
            nanos: elapsed.subsec_nanos(),
        };
        bsn! { @timer control start }
    };

    bsn! {
        GameHeader
        Node {
            width: percent(100.0),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::FlexStart,
            flex_wrap: FlexWrap::Wrap,
            flex_shrink: 0.0,
            row_gap: px(12.0),
            column_gap: px(HEADER_COLUMN_GAP),
        }
        Children [
            @pause_button()
            --
            {title}
            --
            GameTimerContainer
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexEnd,
                justify_content: JustifyContent::Center,
                margin: timer_margin,
                padding: UiRect::all(px(12.0)),
                row_gap: px(4.0),
                flex_shrink: 0.0,
            }
            Children [
                @timer
                TextFont { font_size: FontSize::Rem(1.4) }
                TextLayout { justify: Justify::Right }
                ThemedTextColor
                ThemedFontWeight::Bold
            ]
        ]
    }
}

fn pause_button() -> impl Scene {
    bsn! {
        @{BundleScene(|| (
            PauseButton,
            nav_button_bundle(
                Node {
                    width: px(NAV_BUTTON_WIDTH),
                    height: px(NAV_BUTTON_HEIGHT),
                    align_self: AlignSelf::FlexStart,
                    flex_shrink: 0.0,
                    ..default()
                },
                "icons/pause.svg",
                "Pause",
            ),
        ))}
        on(go_back)
    }
}

fn title_with_info(title: &'static str) -> impl Scene {
    bsn! {
        GameTitle
        Node {
            align_items: AlignItems::Center,
            max_width: percent(100.0),
            min_width: Val::ZERO,
            column_gap: px(4.0),
            margin: UiRect::horizontal(Val::Auto),
        }
        Children [
            Text(title)
            TextFont { font_size: FontSize::Rem(1.5) }
            TextLayout { justify: Justify::Center }
            ThemedFontWeight::Bold
            ThemedTextColor
            --
            @info::info_button()
        ]
    }
}

fn clear_game_board(mut commands: Commands, mut keyboard_buttons: ResMut<KeyboardButtonPresses>) {
    commands.remove_resource::<PuzzleCellBoard>();
    commands.remove_resource::<PuzzleInfoDialog>();
    keyboard_buttons.clear();
}

fn layout_play_area(
    header: Query<(&ComputedNode, &ChildOf), With<GameHeader>>,
    area: Query<(Entity, &ComputedNode), With<GamePlayArea>>,
    controls: Query<Entity, With<GameControls>>,
    board: Query<Entity, With<ClassicBoard>>,
    pad: Query<Entity, With<number_pad::NumberPad>>,
    mut styles: Query<&mut Node>,
) {
    let (Ok((header_node, header_parent)), Ok((area, area_node)), Ok(controls), Ok(board), Ok(pad)) = (
        header.single(),
        area.single(),
        controls.single(),
        board.single(),
        pad.single(),
    ) else {
        return;
    };
    let available = area_node.size() * area_node.inverse_scale_factor();
    let landscape_controls =
        (header_parent.parent() == controls).then(|| landscape_controls_width(available.x));
    let narrow_pad = landscape_controls == Some(NARROW_LANDSCAPE_CONTROLS_WIDTH);
    let (side, alongside) = fit_board(available, landscape_controls);
    let board_and_gap = side + PAD_GAP;
    let pad_space = if let Some(controls_width) = landscape_controls {
        let header_height = header_node.size().y * header_node.inverse_scale_factor();
        Vec2::new(controls_width, available.y - header_height - PAD_GAP)
    } else if alongside {
        available - Vec2::new(board_and_gap, 0.0)
    } else {
        available - Vec2::new(0.0, board_and_gap)
    };
    let pad_layout = number_pad::fit(side, pad_space, narrow_pad);

    if let Ok(mut style) = styles.get_mut(area) {
        let (direction, align, justify) = if alongside {
            (
                FlexDirection::Row,
                AlignItems::FlexStart,
                JustifyContent::Center,
            )
        } else {
            (
                FlexDirection::Column,
                AlignItems::Center,
                JustifyContent::FlexStart,
            )
        };
        if style.flex_direction != direction {
            style.flex_direction = direction;
            style.align_items = align;
            style.justify_content = justify;
        }
    }
    if let Ok(mut style) = styles.get_mut(board) {
        let side = px(side);
        if style.width != side || style.height != side {
            style.width = side;
            style.height = side;
        }
    }
    if let Ok(mut style) = styles.get_mut(controls) {
        let width = px(landscape_controls.unwrap_or(pad_layout.size.x));
        if style.width != width {
            style.width = width;
        }
    }
    if let Ok(mut style) = styles.get_mut(pad) {
        pad_layout.apply(&mut style);
    }
}

fn landscape_controls_width(available_width: f32) -> f32 {
    if available_width < WIDE_PLAY_AREA_MIN_WIDTH {
        NARROW_LANDSCAPE_CONTROLS_WIDTH
    } else {
        LANDSCAPE_CONTROLS_WIDTH
    }
}

fn fit_board(available: Vec2, landscape_controls: Option<f32>) -> (f32, bool) {
    let alongside = landscape_controls.is_some()
        || (available.x >= WIDE_PLAY_AREA_MIN_WIDTH
            && available.x > available.y
            && available.y >= number_pad::COMPACT_HEIGHT);
    let reserved = if let Some(width) = landscape_controls {
        Vec2::new(width + PAD_GAP, 0.0)
    } else if alongside {
        Vec2::new(number_pad::COMPACT_WIDTH + PAD_GAP, 0.0)
    } else {
        Vec2::new(0.0, number_pad::COMPACT_HEIGHT + PAD_GAP)
    };
    let side = (available - reserved)
        .min_element()
        .clamp(0.0, MAX_BOARD_SIDE);
    (side, alongside)
}

fn place_game_header(
    mut commands: Commands,
    screen: Single<(Entity, &ComputedNode), With<GameScreen>>,
    controls: Single<Entity, With<GameControls>>,
    header: Single<(Entity, &ChildOf), With<GameHeader>>,
    pause: Single<Entity, With<PauseButton>>,
    timer: Single<(Entity, &ComputedNode), With<GameTimerContainer>>,
    mut styles: Query<&mut Node>,
) {
    let (screen, screen_node) = screen.into_inner();
    let (header, header_parent) = header.into_inner();
    let (timer, timer_node) = timer.into_inner();
    let screen_size = screen_node.size() * screen_node.inverse_scale_factor();
    let width = screen_size.x - 2.0 * NAV_BUTTON_INSET;
    let timer_height = timer_node.size().y * timer_node.inverse_scale_factor();
    let header_row_height = NAV_BUTTON_HEIGHT.max(timer_height);
    let controls_width = landscape_controls_width(width);
    let narrow_pad = controls_width == NARROW_LANDSCAPE_CONTROLS_WIDTH;
    let header_height = if narrow_pad {
        // The title can wrap below Pause and the timer in the narrower control panel.
        2.0 * NARROW_HEADER_ROW_HEIGHT + NARROW_HEADER_ROW_GAP
    } else {
        header_row_height
    };
    let controls_height = header_height + PAD_GAP + number_pad::minimum_height(narrow_pad);
    let landscape_height = screen_size.y - 2.0 * LANDSCAPE_VERTICAL_INSET;
    let (board_beside, _) = fit_board(Vec2::new(width, landscape_height), Some(controls_width));
    // One header row gives the layout with the header above the board its best case.
    // Its height does not depend on where the header is currently placed.
    let row_gap = screen_size.y * GAME_ROW_GAP_VH / 100.0;
    let height_below_header = screen_size.y - 2.0 * NAV_BUTTON_INSET - header_row_height - row_gap;
    let (board_below, _) = fit_board(Vec2::new(width, height_below_header), None);
    let header_beside = (controls_height..=416.0).contains(&landscape_height)
        && board_beside >= 180.0
        && board_beside > board_below;
    let parent = if header_beside { *controls } else { screen };
    let Ok([mut screen_style, mut header_style, mut pause_style, mut timer_style]) =
        styles.get_many_mut([screen, header, *pause, timer])
    else {
        return;
    };
    let narrow_header = header_beside && narrow_pad;
    let pause_height = px(if narrow_header {
        NARROW_HEADER_ROW_HEIGHT
    } else {
        NAV_BUTTON_HEIGHT
    });
    if header_parent.parent() == parent && pause_style.height == pause_height {
        return;
    }
    let (vertical_inset, gap, pause_width, timer_padding) = if header_beside {
        (LANDSCAPE_VERTICAL_INSET, 8.0, 56.0, 8.0)
    } else {
        (NAV_BUTTON_INSET, HEADER_COLUMN_GAP, NAV_BUTTON_WIDTH, 12.0)
    };
    screen_style.padding = UiRect::axes(px(NAV_BUTTON_INSET), px(vertical_inset));
    header_style.column_gap = px(gap);
    header_style.row_gap = px(if narrow_header {
        NARROW_HEADER_ROW_GAP
    } else {
        PAD_GAP
    });
    pause_style.width = px(pause_width);
    pause_style.height = pause_height;
    timer_style.padding = UiRect::axes(
        px(timer_padding),
        px(if narrow_header { 6.0 } else { 12.0 }),
    );
    if header_parent.parent() != parent {
        commands.entity(parent).insert_children(0, &[header]);
    }
}

fn game_header_layout_system(
    mut commands: Commands,
    header_query: Query<(Entity, &ComputedNode, &Children, &Node), With<GameHeader>>,
    nav_query: Query<(Entity, &ComputedNode), With<PauseButton>>,
    title_query: Query<(Entity, &ComputedNode), With<GameTitle>>,
    mut timer_query: Query<(Entity, &ComputedNode, &mut Node), TimerContainerFilter>,
) {
    let Ok((header_entity, header_node, header_children, header_style)) = header_query.single()
    else {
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

    // Flex wrapping uses unrounded physical pixels.
    let available_width = header_node.unrounded_size().x;
    if available_width <= 0.0 {
        return;
    }

    let nav_width = nav_node.unrounded_size().x;
    let title_width = title_node.unrounded_size().x;
    let timer_width = timer_node.unrounded_size().x;
    if nav_width <= 0.0 || title_width <= 0.0 || timer_width <= 0.0 {
        return;
    }

    let Val::Px(column_gap) = header_style.column_gap else {
        return;
    };
    let column_gap = column_gap / header_node.inverse_scale_factor();
    let total_required = nav_width + title_width + timer_width + 2.0 * column_gap;

    let fits_one_row = total_required <= available_width;
    let desired_children: [Entity; 3] = if fits_one_row {
        [nav_entity, title_entity, timer_entity]
    } else {
        [nav_entity, timer_entity, title_entity]
    };

    let current_children: &[Entity] = header_children;
    if current_children != desired_children {
        // Use auto margins to align each row without also distributing space via SpaceBetween.
        timer_style.margin.left = if fits_one_row { Val::ZERO } else { Val::Auto };
        commands
            .entity(header_entity)
            .replace_children(&desired_children);
    }
}

fn advance_game_time(time: Res<Time>, mut session: ResMut<ActiveGame>) {
    session.advance_time(time.delta());
}

fn game_timer_system(session: Res<ActiveGame>, timer: Single<(&mut GameTimerText, &mut Text)>) {
    let (mut timer, mut text) = timer.into_inner();
    let seconds = session.elapsed().as_secs();
    if timer.displayed_seconds != seconds {
        timer.displayed_seconds = seconds;
        text.0 = format_game_time(seconds);
    }
}

fn format_game_time(total_seconds: u64) -> String {
    let minutes = total_seconds / 60;
    let seconds = total_seconds % 60;
    format!("{minutes}:{seconds:02}")
}

type CellStyleQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static PuzzleCellPosition,
        &'static PuzzleCellKind,
        &'static Hovered,
        &'static mut BackgroundColor,
        &'static mut Outline,
    ),
    With<PuzzleCell>,
>;

fn update_cell_styles(
    theme: Res<Theme>,
    session: Res<ActiveGame>,
    focus: Res<InputFocus>,
    pointers: Option<Res<PointerState>>,
    mut cells: CellStyleQuery,
) {
    let selected_cell = focus.get();
    let mut peers = [[false; NUM_ROWS]; NUM_ROWS];
    if let (Some(puzzle), Some((_, position, ..))) = (
        session.definition(),
        selected_cell.and_then(|entity| cells.get(entity).ok()),
    ) {
        for (row, col) in puzzle.peers(position.row, position.col) {
            peers[row][col] = true;
        }
    }

    for (entity, position, kind, hovered, mut background, mut outline) in &mut cells {
        // Picking tracks the original press target through drag, release, and cancel.
        let pressed = pointers.as_ref().is_some_and(|pointers| {
            pointers.pointer_buttons.iter().any(|((_, button), state)| {
                *button == PointerButton::Primary && state.pressing.contains_key(&entity)
            })
        });
        let selected = selected_cell == Some(entity);
        let neighbor = peers[position.row][position.col];
        let color = match (*kind, pressed, hovered.get(), neighbor) {
            (PuzzleCellKind::Editable, true, _, _) => theme.button_pressed_background.0,
            _ if selected => theme.puzzle_selection_background,
            (PuzzleCellKind::Editable, _, true, _) => theme.button_hovered_background.0,
            (_, _, false, true) => PUZZLE_CELL_NEIGHBOR_HIGHLIGHT_COLOR,
            (PuzzleCellKind::Given, ..) => theme.puzzle_given_background_color(),
            (PuzzleCellKind::Editable, ..) => theme.button_normal_background_color(),
        };
        background.set_if_neq(BackgroundColor(color));
        let outline_color = if selected {
            theme.puzzle_selection_outline
        } else {
            Color::NONE
        };
        if outline.color != outline_color {
            outline.color = outline_color;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::{
        common::theme::{
            button::themed_button_plugin,
            focus::{focus_plugin, test_support::queue_mouse_press},
            node::themed_node_plugin,
        },
        nav::nav_plugin,
        screens::screen_plugin,
    };
    use crate::puzzles::{classic::grid::NUM_COLS, GameSession, PuzzleType};
    use accesskit::Role;
    use bevy::a11y::AccessibilityNode;
    use bevy::{
        asset::AssetPlugin,
        input::{
            keyboard::{Key, KeyboardInput},
            mouse::MouseButtonInput,
            ButtonState, InputPlugin,
        },
        input_focus::InputFocusPlugin,
        picking::{
            backend::{HitData, PointerHits},
            pointer::PointerId,
            DefaultPickingPlugins,
        },
        scene::ScenePlugin,
        state::app::StatesPlugin,
        text::TextPlugin,
        time::TimeUpdateStrategy,
        ui::{UiGlobalTransform, UiStack},
        window::{CursorMoved, PrimaryWindow, WindowEvent},
    };

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn header_wraps_and_restores_its_child_order() {
        let mut app = game_app();
        let world = app.world_mut();
        let header = world
            .query_filtered::<Entity, With<GameHeader>>()
            .single(world)
            .unwrap();
        let children: &[Entity] = world.get::<Children>(header).unwrap();
        let &[pause, title, timer] = children else {
            panic!("expected Pause, title and info, and timer in the header");
        };
        assert!(world.get::<PauseButton>(pause).is_some());
        assert!(world.get::<GameTitle>(title).is_some());
        assert!(world.get::<GameTimerContainer>(timer).is_some());

        for (scale, threshold) in [(1.0_f32, 412.0_f32), (2.0, 824.0)] {
            let world = app.world_mut();
            for (entity, logical_width) in [(pause, 80.0), (title, 240.0), (timer, 60.0)] {
                let mut node = world.get_mut::<ComputedNode>(entity).unwrap();
                node.inverse_scale_factor = scale.recip();
                node.size.x = logical_width * scale;
                node.unrounded_size.x = node.size.x;
            }

            for (width, order, timer_margin) in [
                (threshold - 1.0, [pause, timer, title], Val::Auto),
                (threshold - 0.25, [pause, timer, title], Val::Auto),
                (threshold, [pause, title, timer], Val::ZERO),
            ] {
                let mut node = app.world_mut().get_mut::<ComputedNode>(header).unwrap();
                node.inverse_scale_factor = scale.recip();
                node.size.x = width.round();
                node.unrounded_size.x = width;
                app.update();

                let world = app.world();
                let children: &[Entity] = world.get::<Children>(header).unwrap();
                assert_eq!(children, order, "{scale}× at {width} physical pixels");
                assert_eq!(world.get::<Node>(timer).unwrap().margin.left, timer_margin);
            }
        }
    }

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn keyboard_navigation_exposes_the_grid_and_updates_cell_values() {
        let mut app = game_app();

        #[cfg(target_family = "wasm")]
        let canvas = {
            let world = app.world_mut();
            world
                .query_filtered::<&mut Window, With<PrimaryWindow>>()
                .single_mut(world)
                .unwrap()
                .canvas = Some("#sudoku-test-canvas".into());
            let document = web_sys::window().unwrap().document().unwrap();
            let canvas = document.create_element("canvas").unwrap();
            canvas.set_id("sudoku-test-canvas");
            document.body().unwrap().append_child(&canvas).unwrap();
            canvas
        };

        let world = app.world_mut();
        let erase_key = world
            .query::<(&NumberPadKey, &AccessibilityNode)>()
            .iter(world)
            .find_map(|(key, node)| (*key == NumberPadKey::Erase).then_some(node))
            .unwrap();
        assert_eq!(erase_key.role(), Role::Button);
        assert_eq!(erase_key.label(), Some("Erase cell"));

        let givens = *world
            .resource::<ActiveGame>()
            .definition()
            .unwrap()
            .givens();
        let (board, rows) = world
            .query::<(&AccessibilityNode, &Children)>()
            .iter(world)
            .find(|(node, _)| node.role() == Role::Grid)
            .unwrap();
        assert_eq!(board.label(), Some("Sudoku board"));
        assert_eq!(board.row_count(), Some(NUM_ROWS));
        assert_eq!(board.column_count(), Some(NUM_COLS));
        assert_eq!(rows.len(), NUM_ROWS);
        for (row_index, row) in rows.iter().enumerate() {
            let node = world.get::<AccessibilityNode>(row).unwrap();
            assert_eq!(node.role(), Role::Row);
            assert_eq!(node.row_index(), Some(row_index));
            let columns = world.get::<Children>(row).unwrap();
            assert_eq!(columns.len(), NUM_COLS);
            for (column_index, wrapper) in columns.iter().enumerate() {
                assert_eq!(
                    world.get::<AccessibilityNode>(wrapper).unwrap().role(),
                    Role::GenericContainer
                );
                let cell = world.get::<Children>(wrapper).unwrap()[0];
                let node = world.get::<AccessibilityNode>(cell).unwrap();
                assert_eq!(node.role(), Role::GridCell);
                assert_eq!(node.row_index(), Some(row_index));
                assert_eq!(node.column_index(), Some(column_index));
                let given = givens[row_index][column_index];
                let value = given.map_or_else(|| "Empty".to_owned(), |digit| digit.to_string());
                assert_eq!(node.value(), Some(value.as_str()));
                assert_eq!(node.is_read_only(), given.is_some());
            }
        }

        let mut previous_cell = None;
        // Down enters the board on the first cell. Right moves to its editable neighbor.
        for (key_code, key, column, value, read_only) in [
            (KeyCode::ArrowDown, Key::ArrowDown, 1, "5", true),
            (KeyCode::Digit4, Key::Character("4".into()), 1, "5", true),
            (KeyCode::Backspace, Key::Backspace, 1, "5", true),
            (KeyCode::ArrowRight, Key::ArrowRight, 2, "Empty", false),
            (KeyCode::Digit5, Key::Character("5".into()), 2, "5", false),
            (KeyCode::Digit0, Key::Character("0".into()), 2, "5", false),
            (KeyCode::Digit4, Key::Character("4".into()), 2, "4", false),
            (KeyCode::Backspace, Key::Backspace, 2, "Empty", false),
            (KeyCode::Digit6, Key::Character("6".into()), 2, "6", false),
            (KeyCode::Delete, Key::Delete, 2, "Empty", false),
        ] {
            press_key(&mut app, key_code, key, false);
            let world = app.world();
            let focused_cell = world.resource::<InputFocus>().get().unwrap();
            let theme = world.resource::<Theme>();
            assert_eq!(
                world.get::<Outline>(focused_cell).unwrap().color,
                theme.puzzle_selection_outline
            );
            assert_eq!(
                world.get::<BackgroundColor>(focused_cell).unwrap().0,
                theme.puzzle_selection_background
            );
            if let Some(previous) = previous_cell.filter(|&cell| cell != focused_cell) {
                assert_eq!(world.get::<Outline>(previous).unwrap().color, Color::NONE);
                assert_eq!(
                    world.get::<BackgroundColor>(previous).unwrap().0,
                    PUZZLE_CELL_NEIGHBOR_HIGHLIGHT_COLOR
                );
            }
            previous_cell = Some(focused_cell);
            let node = world.get::<AccessibilityNode>(focused_cell).unwrap();
            let value_entity = world.get::<Children>(focused_cell).unwrap()[0];
            let text = &world.get::<Text>(value_entity).unwrap().0;
            let read_only_label = if read_only { ", read-only" } else { "" };
            let label = format!("Row 1, column {column}, {value}{read_only_label}");
            assert_eq!(node.label(), Some(label.as_str()));
            assert_eq!(node.value(), Some(value));
            assert_eq!(node.is_read_only(), read_only);
            assert_eq!(node.row_index(), Some(0));
            assert_eq!(node.column_index(), Some(column - 1));
            assert_eq!(text, if value == "Empty" { "" } else { value });
            assert_eq!(
                world
                    .resource::<ActiveGame>()
                    .definition()
                    .unwrap()
                    .givens(),
                &givens
            );

            #[cfg(target_family = "wasm")]
            {
                assert_eq!(canvas.get_attribute("role").as_deref(), Some("grid"));
                let id = format!("sudoku-cell-1-{column}");
                assert_eq!(
                    canvas.get_attribute("aria-activedescendant").as_deref(),
                    Some(id.as_str())
                );
                let cell = canvas.query_selector(&format!("#{id}")).unwrap().unwrap();
                assert_eq!(
                    cell.get_attribute("aria-label").as_deref(),
                    Some(label.as_str())
                );
                assert_eq!(cell.text_content().as_deref(), Some(value));
                assert_eq!(cell.has_attribute("aria-readonly"), read_only);
            }
        }

        #[cfg(target_family = "wasm")]
        {
            press_key(&mut app, KeyCode::Escape, Key::Escape, false);
            assert!(!canvas.has_attribute("aria-activedescendant"));
            press_key(&mut app, KeyCode::Escape, Key::Escape, false);
            app.update();
            assert!(!canvas.has_attribute("role"));
            assert!(canvas.first_child().is_none());
            canvas.remove();
        }
    }

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn cell_selection_and_pointer_states_are_distinct_from_peers() {
        let mut app = game_app();
        let world = app.world_mut();
        let window = world
            .query_filtered::<Entity, With<PrimaryWindow>>()
            .single(world)
            .unwrap();
        let mut query = world.query::<(Entity, &PuzzleCellPosition)>();
        let mut cell_at = |col| {
            query
                .iter(world)
                .find(|(_, position)| position.row == 0 && position.col == col)
                .unwrap()
                .0
        };
        let given = cell_at(0);
        let editable = cell_at(1);
        let neighbor = cell_at(2);
        let color = |app: &App, cell| *app.world().get::<BackgroundColor>(cell).unwrap();
        let outline = |app: &App, cell| app.world().get::<Outline>(cell).unwrap().color;
        let theme = world.resource::<Theme>().clone();

        queue_mouse_press(world, window, Some(given), MouseButton::Left);
        app.update();
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(given));
        assert_eq!(color(&app, given).0, theme.puzzle_selection_background);
        assert_eq!(outline(&app, given), theme.puzzle_selection_outline);
        assert_eq!(outline(&app, editable), Color::NONE);
        assert_eq!(
            color(&app, editable).0,
            PUZZLE_CELL_NEIGHBOR_HIGHLIGHT_COLOR
        );

        let release = MouseButtonInput {
            button: MouseButton::Left,
            state: ButtonState::Released,
            window,
        };
        let world = app.world_mut();
        world.write_message(release);
        world.write_message(WindowEvent::MouseButtonInput(release));
        world.write_message(PointerHits::new(
            PointerId::Mouse,
            vec![(editable, HitData::new(window, 0.0, None, None))],
            0.0,
        ));
        app.update();
        assert_eq!(color(&app, editable), theme.button_hovered_background);
        assert_eq!(
            color(&app, neighbor).0,
            PUZZLE_CELL_NEIGHBOR_HIGHLIGHT_COLOR
        );

        queue_mouse_press(app.world_mut(), window, Some(editable), MouseButton::Left);
        app.update();
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(editable));
        assert_eq!(color(&app, editable), theme.button_pressed_background);
        assert_eq!(outline(&app, editable), theme.puzzle_selection_outline);
        assert_eq!(outline(&app, given), Color::NONE);
        assert_eq!(color(&app, given).0, PUZZLE_CELL_NEIGHBOR_HIGHLIGHT_COLOR);

        let world = app.world_mut();
        world.write_message(release);
        world.write_message(WindowEvent::MouseButtonInput(release));
        world.write_message(PointerHits::new(
            PointerId::Mouse,
            vec![(editable, HitData::new(window, 0.0, None, None))],
            0.0,
        ));
        app.update();
        assert_eq!(color(&app, editable).0, theme.puzzle_selection_background);
        assert_eq!(outline(&app, editable), theme.puzzle_selection_outline);
        press_key(&mut app, KeyCode::Escape, Key::Escape, false);
        assert_eq!(outline(&app, editable), Color::NONE);
        assert_eq!(
            color(&app, editable).0,
            theme.button_normal_background_color()
        );
        assert_eq!(color(&app, given).0, theme.puzzle_given_background_color());
        assert_eq!(
            color(&app, neighbor).0,
            theme.button_normal_background_color()
        );
    }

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
        assert_eq!(
            world.get::<Outline>(cell).unwrap().color,
            world.resource::<Theme>().puzzle_selection_outline
        );
        assert_eq!(
            world
                .resource::<ActiveGame>()
                .value(position.row, position.col),
            Some(4)
        );

        queue_mouse_press(world, window, None, MouseButton::Left);
        app.update();
        let world = app.world_mut();
        assert_eq!(world.resource::<InputFocus>().get(), None);
        assert_eq!(world.get::<Outline>(cell).unwrap().color, Color::NONE);

        press_key(&mut app, KeyCode::ArrowRight, Key::ArrowRight, false);
        let world = app.world();
        let focused_cell = world.resource::<InputFocus>().get().unwrap();
        let focused_position = world.get::<PuzzleCellPosition>(focused_cell).unwrap();
        assert_eq!(focused_position.row, position.row);
        assert_eq!(focused_position.col, position.col + 1);
        assert_eq!(
            world.get::<Outline>(focused_cell).unwrap().color,
            world.resource::<Theme>().puzzle_selection_outline
        );

        for repeat in [false, true] {
            press_key(&mut app, KeyCode::Escape, Key::Escape, repeat);
            let world = app.world();
            assert_eq!(world.resource::<InputFocus>().get(), None);
            assert_eq!(
                world.get::<Outline>(focused_cell).unwrap().color,
                Color::NONE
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
        let info = world
            .query_filtered::<Entity, With<PuzzleInfoButton>>()
            .single(world)
            .unwrap();

        for (code, key, target) in [
            (KeyCode::ArrowLeft, Key::ArrowLeft, pause),
            (KeyCode::ArrowRight, Key::ArrowRight, info),
            (KeyCode::ArrowLeft, Key::ArrowLeft, pause),
            (KeyCode::ArrowRight, Key::ArrowRight, info),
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
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(info));
        press_key(&mut app, KeyCode::ArrowDown, Key::ArrowDown, false);
        assert_eq!(app.world().resource::<InputFocus>().get(), last_cell);
    }

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn puzzle_info_keeps_board_input_out_and_restores_focus() {
        use bevy::input_focus::FocusCause;

        let mut app = game_app();
        let world = app.world_mut();
        let window = world
            .query_filtered::<Entity, With<PrimaryWindow>>()
            .single(world)
            .unwrap();
        let opener = world
            .query_filtered::<Entity, With<PuzzleInfoButton>>()
            .single(world)
            .unwrap();
        let pause = world
            .query_filtered::<Entity, With<PauseButton>>()
            .single(world)
            .unwrap();
        let entries = *world.resource::<ActiveGame>().entries();
        let cell = world
            .query_filtered::<(Entity, &PuzzleCellKind), With<PuzzleCell>>()
            .iter(world)
            .find_map(|(cell, kind)| (*kind == PuzzleCellKind::Editable).then_some(cell))
            .unwrap();

        press_key(&mut app, KeyCode::KeyC, Key::Character("c".into()), false);
        press_key(&mut app, KeyCode::Enter, Key::Enter, false);
        let dialog = app.world().resource::<PuzzleInfoDialog>();
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(dialog.close)
        );
        let copy = dialog.copy;
        press_key(&mut app, KeyCode::ArrowDown, Key::ArrowDown, false);
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(copy));
        press_key(&mut app, KeyCode::Escape, Key::Escape, false);
        assert!(!app.world().contains_resource::<PuzzleInfoDialog>());
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(opener));

        let world = app.world_mut();
        world
            .resource_mut::<InputFocus>()
            .set(cell, FocusCause::Navigated);
        queue_mouse_press(world, window, Some(opener), MouseButton::Left);
        app.update();
        let close = app.world().resource::<PuzzleInfoDialog>().close;
        let world = app.world_mut();
        assert_eq!(world.resource::<InputFocus>().get(), Some(close));
        queue_mouse_press(world, window, Some(pause), MouseButton::Left);
        queue_key(world, KeyCode::Digit4, Key::Character("4".into()), false);
        app.update();
        let world = app.world_mut();
        assert_eq!(
            world.resource::<State<ScreenState>>().get(),
            &ScreenState::Game
        );
        assert_eq!(world.resource::<InputFocus>().get(), Some(close));
        assert_eq!(world.resource::<ActiveGame>().entries(), &entries);

        world.resource_mut::<ButtonInput<MouseButton>>().reset_all();
        queue_mouse_press(world, window, Some(close), MouseButton::Left);
        app.update();
        #[cfg(target_family = "wasm")]
        {
            assert!(app.world().contains_resource::<PuzzleInfoDialog>());
            press_key(&mut app, KeyCode::Escape, Key::Escape, false);
        }
        assert!(!app.world().contains_resource::<PuzzleInfoDialog>());
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(cell));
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
            .resource::<ActiveGame>()
            .value(position.row, position.col + 1);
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
        let grid = world.resource::<ActiveGame>();
        assert_eq!(grid.value(position.row, position.col), Some(4));
        assert_eq!(grid.value(position.row, position.col + 1), neighbor_before);
        assert_cell_value(world, cell, "4");
        let focused = world.resource::<InputFocus>().get().unwrap();
        let focused_position = world.get::<PuzzleCellPosition>(focused).unwrap();
        assert_eq!(
            (focused_position.row, focused_position.col),
            (position.row, position.col + 1)
        );
    }

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn erase_clears_only_the_selected_editable_cell_in_both_modes() {
        use crate::plugins::common::bundles::puzzle_cell::CandidateDigit;

        for mode in [PadMode::Digits, PadMode::Candidates] {
            for key in [
                None,
                Some((KeyCode::Backspace, Key::Backspace)),
                Some((KeyCode::Delete, Key::Delete)),
            ] {
                let mut app = game_app();
                let world = app.world_mut();
                let window = world
                    .query_filtered::<Entity, With<PrimaryWindow>>()
                    .single(world)
                    .unwrap();
                let erase_button = world
                    .query::<(Entity, &NumberPadKey)>()
                    .iter(world)
                    .find_map(|(entity, key)| (*key == NumberPadKey::Erase).then_some(entity))
                    .unwrap();
                let erase = |app: &mut App| {
                    if let Some((code, key)) = &key {
                        press_key(app, *code, key.clone(), false);
                    } else {
                        let world = app.world_mut();
                        queue_mouse_press(world, window, Some(erase_button), MouseButton::Left);
                        let release = MouseButtonInput {
                            button: MouseButton::Left,
                            state: ButtonState::Released,
                            window,
                        };
                        world.write_message(release);
                        world.write_message(WindowEvent::MouseButtonInput(release));
                        app.update();
                    }
                    assert!(*app.world().resource::<PadMode>() == mode);
                };
                *world.resource_mut::<PadMode>() = mode;
                press_key(&mut app, KeyCode::ArrowDown, Key::ArrowDown, false);
                let given = app.world().resource::<InputFocus>().get().unwrap();
                erase(&mut app);
                assert_cell_value(app.world(), given, "5");
                assert_eq!(app.world().resource::<InputFocus>().get(), Some(given));

                press_key(&mut app, KeyCode::ArrowRight, Key::ArrowRight, false);
                let cell = app.world().resource::<InputFocus>().get().unwrap();
                let assert_empty = |app: &mut App| {
                    let world = app.world_mut();
                    assert_eq!(world.resource::<InputFocus>().get(), Some(cell));
                    assert_cell_value(world, cell, "");
                    assert_eq!(world.query::<&CandidateDigit>().iter(world).count(), 0);
                    let session = world.resource::<ActiveGame>();
                    assert_eq!(session.value(0, 1), None);
                    assert!(session.candidates()[0][1].is_empty());
                };

                assert!(app
                    .world_mut()
                    .resource_mut::<ActiveGame>()
                    .set_entry(0, 1, Some(6)));
                app.update();
                assert_cell_value(app.world(), cell, "6");
                erase(&mut app);
                assert_empty(&mut app);

                let mut session = app.world_mut().resource_mut::<ActiveGame>();
                assert!(session.toggle_candidate(0, 1, 2));
                assert!(session.toggle_candidate(0, 1, 9));
                app.update();
                assert_eq!(
                    app.world().get::<AccessibilityNode>(cell).unwrap().value(),
                    Some("Candidates 2, 9")
                );
                let world = app.world_mut();
                assert_eq!(world.query::<&CandidateDigit>().iter(world).count(), 2);
                erase(&mut app);
                assert_empty(&mut app);
                erase(&mut app);
                assert_empty(&mut app);

                assert!(app
                    .world_mut()
                    .resource_mut::<ActiveGame>()
                    .set_entry(0, 1, Some(6)));
                press_key(&mut app, KeyCode::Escape, Key::Escape, false);
                erase(&mut app);
                assert_eq!(app.world().resource::<InputFocus>().get(), None);
                assert_cell_value(app.world(), cell, "6");
            }
        }
    }

    #[test]
    #[cfg(not(target_family = "wasm"))]
    fn hardware_keys_switch_modes_and_keep_pad_buttons_pressed_until_release() {
        use crate::plugins::common::{
            bundles::puzzle_cell::CandidateDigit, theme::focus::PointerFocusable,
        };

        let mut app = game_app();
        let world = app.world_mut();
        let cell = world
            .query::<(Entity, &PuzzleCellPosition)>()
            .iter(world)
            .find_map(|(entity, position)| {
                (position.row == 0 && position.col == 1).then_some(entity)
            })
            .unwrap();
        let mut pad = world.query::<(Entity, &NumberPadKey)>();
        let [toggle, six, erase] = [
            NumberPadKey::ToggleMode,
            NumberPadKey::Digit(6),
            NumberPadKey::Erase,
        ]
        .map(|button| {
            pad.iter(world)
                .find_map(|(entity, key)| (*key == button).then_some(entity))
                .unwrap()
        });
        assert!(pad
            .iter(world)
            .all(|(entity, _)| world.get::<PointerFocusable>(entity).is_none()));
        world
            .resource_mut::<InputFocus>()
            .set(cell, bevy::input_focus::FocusCause::Navigated);
        assert!(world.resource_mut::<ActiveGame>().set_entry(0, 1, Some(7)));
        let pressed = world.resource::<Theme>().button_pressed_background;
        let released = BackgroundColor(world.resource::<Theme>().button_normal_background_color());
        let erase_released =
            BackgroundColor(world.resource::<Theme>().puzzle_given_background_color());

        press_key(&mut app, KeyCode::Space, Key::Space, false);
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(cell));
        assert_eq!(
            *app.world().get::<BackgroundColor>(toggle).unwrap(),
            pressed
        );
        press_key(&mut app, KeyCode::Space, Key::Space, true);
        assert!(matches!(
            *app.world().resource::<PadMode>(),
            PadMode::Candidates
        ));

        press_key(&mut app, KeyCode::Digit6, Key::Character("6".into()), false);
        let world = app.world_mut();
        let session = world.resource::<ActiveGame>();
        assert_eq!(session.value(0, 1), None);
        assert!(session.candidates()[0][1].has(6));
        let existing_mark = world
            .query_filtered::<Entity, With<CandidateDigit>>()
            .single(world)
            .unwrap();
        assert_eq!(*world.get::<BackgroundColor>(six).unwrap(), pressed);

        press_key(&mut app, KeyCode::Digit6, Key::Character("6".into()), true);
        assert!(app.world().resource::<ActiveGame>().candidates()[0][1].has(6));
        press_key(&mut app, KeyCode::Digit2, Key::Character("2".into()), false);
        assert!(app.world().get::<CandidateDigit>(existing_mark).is_some());
        assert_eq!(*app.world().get::<BackgroundColor>(six).unwrap(), pressed);
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::Digit6,
            logical_key: Key::Character("6".into()),
            state: ButtonState::Released,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.update();
        assert_eq!(*app.world().get::<BackgroundColor>(six).unwrap(), released);

        press_key(&mut app, KeyCode::Backspace, Key::Backspace, false);
        let world = app.world();
        assert!(world.resource::<ActiveGame>().candidates()[0][1].is_empty());
        assert_eq!(*world.get::<BackgroundColor>(erase).unwrap(), pressed);
        app.world_mut()
            .write_message(bevy::input::keyboard::KeyboardFocusLost);
        app.update();
        assert_eq!(
            *app.world().get::<BackgroundColor>(toggle).unwrap(),
            released
        );
        assert_eq!(
            *app.world().get::<BackgroundColor>(erase).unwrap(),
            erase_released
        );

        press_key(&mut app, KeyCode::Space, Key::Space, false);
        press_key(
            &mut app,
            KeyCode::Numpad6,
            Key::Character("6".into()),
            false,
        );
        assert_eq!(app.world().resource::<ActiveGame>().value(0, 1), Some(6));
    }

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn quick_number_pad_taps_keep_visible_feedback_after_release() {
        use bevy::input::touch::{TouchInput, TouchPhase};

        let mut app = game_app();
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            16,
        )));
        let world = app.world_mut();
        let window = world
            .query_filtered::<Entity, With<PrimaryWindow>>()
            .single(world)
            .unwrap();
        let cell = world
            .query::<(Entity, &PuzzleCellPosition)>()
            .iter(world)
            .find_map(|(entity, position)| {
                (position.row == 0 && position.col == 1).then_some(entity)
            })
            .unwrap();
        let mut keys = world.query::<(Entity, &NumberPadKey)>();
        let [digit, erase] = [NumberPadKey::Digit(6), NumberPadKey::Erase].map(|key| {
            keys.iter(world)
                .find_map(|(entity, candidate)| (*candidate == key).then_some(entity))
                .unwrap()
        });
        let theme = world.resource::<Theme>();
        let pressed = theme.button_pressed_background;
        let digit_idle = BackgroundColor(theme.button_normal_background_color());
        let erase_idle = BackgroundColor(theme.puzzle_given_background_color());
        let background = |app: &App, key| *app.world().get::<BackgroundColor>(key).unwrap();
        let tap = |app: &mut App, key, id| {
            let world = app.world_mut();
            world.write_message(PointerHits::new(
                PointerId::Touch(id),
                vec![(key, HitData::new(window, 0.0, None, None))],
                0.0,
            ));
            for phase in [TouchPhase::Started, TouchPhase::Ended] {
                let touch = TouchInput {
                    phase,
                    position: Vec2::ONE,
                    window,
                    force: None,
                    id,
                };
                world.write_message(touch);
                world.write_message(WindowEvent::TouchInput(touch));
            }
            app.update();
        };

        let inactive = background(&app, digit);
        assert_ne!(inactive, BackgroundColor(Color::NONE));
        assert_ne!(inactive, digit_idle);
        tap(&mut app, digit, 1);
        assert_eq!(background(&app, digit), inactive);

        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(cell, bevy::input_focus::FocusCause::Navigated);
        for (id, key, idle, value) in [
            (2, digit, digit_idle, Some(6)),
            (3, erase, erase_idle, None),
        ] {
            app.update();
            assert_eq!(background(&app, key), idle);
            tap(&mut app, key, id);
            assert_eq!(app.world().resource::<ActiveGame>().value(0, 1), value);
            app.update();
            assert_eq!(background(&app, key), pressed);
            for _ in 0..10 {
                app.update();
            }
            assert_eq!(background(&app, key), idle);
        }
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
        let grid = world.resource::<ActiveGame>();
        assert_eq!(
            grid.value(previous_position.row, previous_position.col),
            None
        );
        assert_eq!(
            grid.value(pressed_position.row, pressed_position.col),
            Some(4)
        );
        assert_eq!(world.resource::<InputFocus>().get(), Some(pressed));
    }

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn cell_click_and_edit_before_pause_click_in_one_update() {
        for move_after_pause in [false, true] {
            let mut app = game_app();
            let world = app.world_mut();
            let window = world
                .query_filtered::<Entity, With<PrimaryWindow>>()
                .single(world)
                .unwrap();
            let pause = world
                .query_filtered::<Entity, With<PauseButton>>()
                .single(world)
                .unwrap();
            let cell = first_editable_cell(world);
            let cell_position = Vec2::new(80.0, 100.0);
            let pause_position = Vec2::new(20.0, 20.0);
            for (entity, position) in [(cell, cell_position), (pause, pause_position)] {
                world.entity_mut(entity).insert((
                    ComputedNode {
                        size: Vec2::splat(24.0),
                        ..default()
                    },
                    UiGlobalTransform::from_translation(position),
                    InheritedVisibility::VISIBLE,
                ));
            }
            world.insert_resource(UiStack {
                uinodes: vec![pause, cell],
                partition: default(),
            });
            let queue_move = |world: &mut World, position| {
                world.write_message(WindowEvent::CursorMoved(CursorMoved {
                    window,
                    position,
                    delta: None,
                }));
            };
            queue_move(world, cell_position);
            queue_mouse_press(world, window, None, MouseButton::Left);
            world.write_message(WindowEvent::MouseButtonInput(MouseButtonInput {
                button: MouseButton::Left,
                state: ButtonState::Released,
                window,
            }));
            queue_key(world, KeyCode::Digit4, Key::Character("4".into()), false);
            queue_move(world, pause_position);
            // Only the latest pointer position appears in Bevy's hover map.
            queue_mouse_press(
                world,
                window,
                (!move_after_pause).then_some(pause),
                MouseButton::Left,
            );
            if move_after_pause {
                queue_move(world, Vec2::new(150.0, 150.0));
            }
            queue_key(world, KeyCode::Digit8, Key::Character("8".into()), false);
            app.update();

            let world = app.world();
            assert_eq!(
                world.resource::<State<ScreenState>>().get(),
                &ScreenState::Home
            );
            assert_eq!(world.resource::<ActiveGame>().value(0, 1), Some(4));
        }
    }

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn classic_session_survives_pause_and_is_replaced_by_start() {
        for pointer_pause in [false, true] {
            assert_classic_pause_and_restart(pointer_pause);
        }
    }

    fn assert_classic_pause_and_restart(pointer_pause: bool) {
        let mut app = game_app();
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            250,
        )));
        for _ in 0..4 {
            app.update();
        }

        let world = app.world_mut();
        let cell = first_editable_cell(world);
        let givens = *world
            .resource::<ActiveGame>()
            .definition()
            .unwrap()
            .givens();
        world
            .resource_mut::<InputFocus>()
            .set(cell, bevy::input_focus::FocusCause::Navigated);

        // Test a digit and pause in one frame. A key after Pause must be discarded.
        queue_key(world, KeyCode::Digit4, Key::Character("4".into()), false);
        if pointer_pause {
            let window = world
                .query_filtered::<Entity, With<PrimaryWindow>>()
                .single(world)
                .unwrap();
            let pause = world
                .query_filtered::<Entity, With<PauseButton>>()
                .single(world)
                .unwrap();
            queue_mouse_press(world, window, Some(pause), MouseButton::Left);
        } else {
            queue_key(world, KeyCode::KeyP, Key::Character("p".into()), false);
            queue_key(world, KeyCode::Enter, Key::Enter, false);
        }
        queue_key(world, KeyCode::Digit8, Key::Character("8".into()), false);
        app.update();
        let world = app.world();
        assert_eq!(
            world.resource::<State<ScreenState>>().get(),
            &ScreenState::Home
        );
        assert!(world.get_entity(cell).is_err());
        assert_eq!(world.resource::<InputFocus>().get(), None);
        let paused = world.resource::<ActiveGame>();
        assert_eq!(paused.value(0, 1), Some(4));
        let elapsed = paused.elapsed();
        assert!(elapsed >= Duration::from_secs(1));
        for _ in 0..8 {
            app.update();
        }
        assert_eq!(app.world().resource::<ActiveGame>().elapsed(), elapsed);

        let world = app.world_mut();
        queue_key(world, KeyCode::ArrowUp, Key::ArrowUp, false);
        queue_key(world, KeyCode::Enter, Key::Enter, false);
        app.update();
        let world = app.world_mut();
        let resumed_cell = first_editable_cell(world);
        assert_ne!(resumed_cell, cell);
        assert_cell_value(world, resumed_cell, "4");
        let session = world.resource::<ActiveGame>();
        assert_eq!(
            world.resource::<State<ScreenState>>().get(),
            &ScreenState::Game
        );
        assert_eq!(session.value(0, 1), Some(4));
        assert_eq!(session.definition().unwrap().givens(), &givens);
        assert_eq!(session.elapsed(), elapsed);
        assert_eq!(timer_label(world), "0:01");
        app.update();
        assert_eq!(
            app.world().resource::<ActiveGame>().elapsed(),
            elapsed + Duration::from_millis(250)
        );

        // Starting with the same seed still creates a clean playthrough.
        for (code, key) in [
            (KeyCode::KeyP, Key::Character("p".into())),
            (KeyCode::Enter, Key::Enter),
            (KeyCode::ArrowDown, Key::ArrowDown),
            (KeyCode::Enter, Key::Enter),
            (KeyCode::ArrowUp, Key::ArrowUp),
            (KeyCode::KeyT, Key::Character("test".into())),
            (KeyCode::ArrowDown, Key::ArrowDown),
        ] {
            press_key(&mut app, code, key, false);
        }
        let world = app.world_mut();
        assert_eq!(world.resource::<ActiveGame>().value(0, 1), Some(4));
        for (code, key) in [
            (KeyCode::Enter, Key::Enter),
            (KeyCode::ArrowDown, Key::ArrowDown),
            (KeyCode::ArrowRight, Key::ArrowRight),
            (KeyCode::Digit9, Key::Character("9".into())),
        ] {
            queue_key(world, code, key, false);
        }
        app.update();
        app.update();
        let world = app.world_mut();
        let session = world.resource::<ActiveGame>();
        assert_eq!(session.seed(), "test");
        assert_eq!(session.definition().unwrap().givens(), &givens);
        assert_eq!(session.value(0, 1), None);
        assert_eq!(session.elapsed(), Duration::from_millis(250));
        assert_eq!(world.resource::<InputFocus>().get(), None);
        let replacement_cell = first_editable_cell(world);
        assert_cell_value(world, replacement_cell, "");
        assert_eq!(timer_label(world), "0:00");
    }

    fn first_editable_cell(world: &mut World) -> Entity {
        world
            .query::<(Entity, &PuzzleCellPosition)>()
            .iter(world)
            .find(|(_, position)| (position.row, position.col) == (0, 1))
            .unwrap()
            .0
    }

    fn assert_cell_value(world: &World, cell: Entity, expected: &str) {
        let text = world.get::<Children>(cell).unwrap()[0];
        assert_eq!(world.get::<Text>(text).unwrap().0, expected);
        let accessible = world.get::<AccessibilityNode>(cell).unwrap();
        assert_eq!(
            accessible.value(),
            Some(if expected.is_empty() {
                "Empty"
            } else {
                expected
            })
        );
    }

    fn timer_label(world: &mut World) -> &str {
        &world
            .query_filtered::<&Text, With<GameTimerText>>()
            .single(world)
            .unwrap()
            .0
    }

    fn game_app() -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            ScenePlugin,
            TextPlugin,
            StatesPlugin,
            InputPlugin,
            InputFocusPlugin,
            DefaultPickingPlugins,
        ))
        .insert_state(ScreenState::Game)
        .insert_resource(ActiveGame(GameSession::from_seed(
            PuzzleType::Classic,
            "test".into(),
        )))
        .init_resource::<Theme>()
        .add_plugins((
            focus_plugin,
            themed_node_plugin,
            themed_button_plugin,
            nav_plugin,
            screen_plugin,
        ));
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.update();

        app
    }

    fn press_key(app: &mut App, key_code: KeyCode, logical_key: Key, repeat: bool) {
        queue_key(app.world_mut(), key_code, logical_key, repeat);
        app.update();
    }

    fn queue_key(world: &mut World, key_code: KeyCode, logical_key: Key, repeat: bool) {
        let input = KeyboardInput {
            key_code,
            logical_key,
            state: ButtonState::Pressed,
            text: None,
            repeat,
            window: Entity::PLACEHOLDER,
        };
        world.write_message(input.clone());
        world.write_message(WindowEvent::KeyboardInput(input));
    }
}
