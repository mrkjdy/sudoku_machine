use accesskit::{Node as AccessNode, Role};
use bevy::{
    a11y::AccessibilityNode,
    input_focus::{FocusCause, InputFocus},
    picking::{events::PointerDrag, pointer::PointerId, Pickable},
    prelude::*,
    text::LineBreak,
    ui::{widget::Label, InteractionDisabled, ScrollPosition},
    ui_widgets::{Activate, ScrollArea},
};

use crate::plugins::{
    common::{
        bundles::{
            copy_button::{copy_button, copy_button_status, CopyButton},
            puzzle_cell::{PuzzleCell, PuzzleCellBoard},
        },
        scene::BundleScene,
        svg::{icon_label, SvgIcon},
        theme::{
            button::ActionButton,
            focus::FocusOutline,
            node::{
                ThemedBackgroundColor, ThemedBorderColor, ThemedBorderRadius, ThemedBorderRect,
            },
            text::{ThemedFontWeight, ThemedTextColor},
        },
    },
    puzzles::ActiveGame,
    screens::playthrough_format::{elapsed_label, format_timestamp},
};

use super::GameScreen;

pub(super) const INFO_LABEL: &str = "Puzzle info";
pub(super) const ELAPSED_LABEL: &str = "Elapsed time";

#[derive(Component, Clone, Default)]
#[require(
    ActionButton,
    ThemedBackgroundColor,
    ThemedBorderColor,
    ThemedBorderRect
)]
#[cfg_attr(
    any(
        all(target_family = "wasm", feature = "browser-test-ui"),
        all(not(target_family = "wasm"), feature = "native-test-ui"),
    ),
    require(crate::plugins::test_ui::UiControl::PuzzleInfo)
)]
pub(in crate::plugins) struct PuzzleInfoButton;

#[derive(Component, Clone, Default)]
#[cfg_attr(
    any(
        all(target_family = "wasm", feature = "browser-test-ui"),
        all(not(target_family = "wasm"), feature = "native-test-ui"),
    ),
    require(crate::plugins::test_ui::UiControl::CopySeed)
)]
pub(in crate::plugins) struct PuzzleInfoCopy;

#[derive(Component)]
#[cfg_attr(
    any(
        all(target_family = "wasm", feature = "browser-test-ui"),
        all(not(target_family = "wasm"), feature = "native-test-ui"),
    ),
    require(crate::plugins::test_ui::UiControl::ClosePuzzleInfo)
)]
struct ClosePuzzleInfo;

#[derive(Component)]
pub(super) struct ClosedPuzzleInfo;

#[derive(Resource)]
pub(in crate::plugins) struct PuzzleInfoDialog {
    overlay: Entity,
    opener: Entity,
    pub(in crate::plugins) close: Entity,
    pub(in crate::plugins) copy: Entity,
    #[cfg(target_family = "wasm")]
    pub(super) body: Entity,
}

#[derive(Component)]
pub(super) struct InfoElapsed(u64);

pub(super) fn info_button() -> impl Scene {
    bsn! {
        PuzzleInfoButton
        Node {
            width: px(44.0),
            height: px(44.0),
            border_radius: BorderRadius::MAX,
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
        }
        @{BundleScene(FocusOutline::transparent)}
        on(open_info)
        Children [
            @{BundleScene(|| SvgIcon::new("icons/info.svg"))}
            Node { width: px(24.0), height: px(24.0) }
            ~{Pickable::IGNORE}
            --
            @{BundleScene(|| icon_label(INFO_LABEL))}
        ]
    }
}

fn open_info(
    activation: On<Activate>,
    mut commands: Commands,
    screen: Single<Entity, With<GameScreen>>,
    session: Res<ActiveGame>,
    dialog: Option<Res<PuzzleInfoDialog>>,
    mut focus: ResMut<InputFocus>,
) {
    if dialog.is_some() {
        return;
    }

    let mut accessibility = AccessNode::new(Role::Dialog);
    accessibility.set_label(INFO_LABEL);
    accessibility.set_modal();
    let overlay = commands
        .spawn((
            ChildOf(*screen),
            GlobalZIndex(2),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100.0),
                height: percent(100.0),
                padding: UiRect::all(px(12.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
        ))
        .id();
    let panel = commands
        .spawn((
            ChildOf(overlay),
            AccessibilityNode(accessibility),
            ThemedBackgroundColor,
            ThemedBorderColor,
            ThemedBorderRadius,
            ThemedBorderRect,
            Node {
                width: percent(100.0),
                max_width: rem(28.0),
                max_height: percent(100.0),
                padding: UiRect::all(rem(0.85)),
                flex_direction: FlexDirection::Column,
                row_gap: rem(0.5),
                ..default()
            },
        ))
        .id();
    let header = commands
        .spawn((
            ChildOf(panel),
            Node {
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                flex_shrink: 0.0,
                column_gap: rem(0.5),
                ..default()
            },
            children![info_text(INFO_LABEL, 1.0, ThemedFontWeight::Bold)],
        ))
        .id();
    let close = commands
        .spawn((
            ChildOf(header),
            ClosePuzzleInfo,
            ActionButton,
            ThemedBackgroundColor,
            ThemedBorderColor,
            ThemedBorderRadius,
            ThemedBorderRect,
            Node {
                min_height: px(44.0),
                padding: UiRect::horizontal(rem(0.75)),
                align_items: AlignItems::Center,
                ..default()
            },
            children![info_text("Close", 1.0, ThemedFontWeight::Regular)],
        ))
        .observe(close_info)
        .id();
    let body = commands
        .spawn((
            ChildOf(panel),
            ScrollArea,
            Node {
                min_height: px(0.0),
                min_width: px(0.0),
                flex_direction: FlexDirection::Column,
                row_gap: rem(0.45),
                overflow: Overflow::scroll_y(),
                ..default()
            },
        ))
        .observe(drag_info)
        .id();

    commands.spawn((
        ChildOf(body),
        Node {
            flex_direction: FlexDirection::Column,
            ..default()
        },
        children![
            info_text("Rules", 0.9, ThemedFontWeight::Bold),
            info_text(
                session.puzzle_type().description().trim(),
                0.9,
                ThemedFontWeight::Regular
            ),
        ],
    ));

    let seed = commands
        .spawn((
            ChildOf(body),
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: rem(0.25),
                ..default()
            },
        ))
        .id();
    let seed_heading = commands
        .spawn((
            ChildOf(seed),
            Node {
                width: percent(100.0),
                min_width: px(0.0),
                align_items: AlignItems::Center,
                column_gap: rem(0.5),
                ..default()
            },
            children![info_text("Seed", 0.9, ThemedFontWeight::Bold)],
        ))
        .id();
    let copy = commands
        .spawn((ChildOf(seed), PuzzleInfoCopy))
        .apply_scene(copy_button(CopyButton::new(
            session.seed().to_owned(),
            "Copy seed",
        )))
        .id();
    commands
        .spawn(ChildOf(seed_heading))
        .apply_scene(copy_button_status(copy));

    let metadata = commands
        .spawn((
            ChildOf(body),
            Node {
                flex_wrap: FlexWrap::Wrap,
                column_gap: rem(0.75),
                row_gap: rem(0.25),
                ..default()
            },
        ))
        .id();
    for (label, value) in info_dates(&session) {
        commands.spawn((
            ChildOf(metadata),
            metadata_column(),
            children![
                info_text(label, 0.9, ThemedFontWeight::Bold),
                info_text(value, 0.9, ThemedFontWeight::Regular),
            ],
        ));
    }
    let seconds = session.elapsed().as_secs();
    commands.spawn((
        ChildOf(metadata),
        metadata_column(),
        children![
            info_text(ELAPSED_LABEL, 0.9, ThemedFontWeight::Bold),
            (
                InfoElapsed(seconds),
                info_text(elapsed_label(seconds), 0.9, ThemedFontWeight::Regular)
            ),
        ],
    ));

    commands.insert_resource(PuzzleInfoDialog {
        overlay,
        opener: activation.entity,
        close,
        copy,
        #[cfg(target_family = "wasm")]
        body,
    });
    focus.set(close, FocusCause::Navigated);
}

fn metadata_column() -> Node {
    Node {
        width: rem(12.0),
        max_width: percent(100.0),
        min_width: px(0.0),
        flex_grow: 1.0,
        flex_direction: FlexDirection::Column,
        ..default()
    }
}

fn info_text(value: impl Into<String>, size: f32, weight: ThemedFontWeight) -> impl Bundle {
    (
        Text::new(value),
        Label,
        TextLayout::new(Justify::Left, LineBreak::WordOrCharacter),
        TextFont {
            font_size: FontSize::Rem(size),
            ..default()
        },
        weight,
        ThemedTextColor,
        Pickable::IGNORE,
    )
}

fn close_info(
    _: On<Activate>,
    dialog: Option<Res<PuzzleInfoDialog>>,
    mut commands: Commands,
    mut focus: ResMut<InputFocus>,
    board: Option<Res<PuzzleCellBoard>>,
    cells: Query<(), With<PuzzleCell>>,
) {
    let Some(dialog) = dialog else {
        return;
    };
    let target = board
        .and_then(|board| board.last_focused_cell)
        .filter(|cell| cells.contains(*cell))
        .unwrap_or(dialog.opener);
    focus.set(target, FocusCause::Navigated);
    // Picking still has the current frame’s hit targets when the dialog closes.
    commands
        .entity(dialog.overlay)
        .insert((ClosedPuzzleInfo, Visibility::Hidden));
    commands.entity(dialog.close).insert(InteractionDisabled);
    commands.entity(dialog.copy).insert(InteractionDisabled);
    commands.remove_resource::<PuzzleInfoDialog>();
}

pub(super) fn despawn_closed_info(mut commands: Commands) {
    commands.despawn_all::<With<ClosedPuzzleInfo>>();
}

fn drag_info(
    mut drag: On<PointerDrag>,
    mut scroll: Query<(&ComputedNode, &mut ScrollPosition), With<ScrollArea>>,
) {
    if !matches!(drag.pointer.id, PointerId::Touch(_)) {
        return;
    }
    if let Ok((layout, mut scroll)) = scroll.get_mut(drag.entity) {
        drag.propagate(false);
        let max = (layout.content_size().y - layout.size().y) * layout.inverse_scale_factor();
        scroll.y = (scroll.y - drag.delta.y).clamp(0.0, max.max(0.0));
    }
}

pub(super) fn update_elapsed(
    session: Res<ActiveGame>,
    label: Single<(&mut InfoElapsed, &mut Text)>,
) {
    let seconds = session.elapsed().as_secs();
    let (mut elapsed, mut text) = label.into_inner();
    if elapsed.0 != seconds {
        elapsed.0 = seconds;
        text.0 = elapsed_label(seconds);
    }
}

pub(super) fn info_dates(session: &ActiveGame) -> impl Iterator<Item = (&'static str, String)> {
    [
        ("Created", session.created_at_ms()),
        ("Last played", session.last_played_at_ms()),
    ]
    .into_iter()
    .filter_map(|(label, millis)| format_timestamp(millis).map(|date| (label, date)))
}
