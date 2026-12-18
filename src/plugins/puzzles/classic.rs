use accesskit::{Node as AccessKitNode, Role};
use bevy::{
    a11y::AccessibilityNode,
    ecs::spawn::SpawnIter,
    prelude::*,
    text::{RemSize, DEFAULT_REM_SIZE_PX},
};

use crate::{
    plugins::common::{
        bundles::puzzle_cell::{
            puzzle_cell_bundle, CandidateDigit, PuzzleCell, PuzzleCellBundleOptions,
            PuzzleCellPosition, PuzzleCellValue, CANDIDATE_INSET, CANDIDATE_LINE_HEIGHT,
            PUZZLE_BOARD_LABEL,
        },
        theme::node::{
            ThemedBackgroundColor, ThemedBorderColor, ThemedBorderRadius, ThemedBorderRect,
        },
    },
    puzzles::{
        classic::grid::{BOX_SIZE, NUM_COLS},
        ClassicDefinition, GameSession, Row,
    },
};

const THIN_LINE: f32 = 1.0;
const THICK_LINE: f32 = 3.0;
const DIGIT_SIZE_REM: f32 = 1.8;

#[derive(Component)]
pub(in crate::plugins) struct ClassicBoard;

fn block_separator_width(index: usize, max_index: usize) -> f32 {
    if index >= max_index {
        0.0
    } else if (index + 1).is_multiple_of(BOX_SIZE) {
        THICK_LINE
    } else {
        THIN_LINE
    }
}

fn cell_border(row: usize, col: usize, side: usize) -> UiRect {
    let right = block_separator_width(col, side - 1);
    let bottom = block_separator_width(row, side - 1);

    UiRect {
        left: Val::Px(0.0),
        right: Val::Px(right),
        top: Val::Px(0.0),
        bottom: Val::Px(bottom),
    }
}

fn row_bundle(
    givens: Row<NUM_COLS>,
    values: Row<NUM_COLS>,
    row: usize,
    side: usize,
) -> impl Bundle {
    let cell_bundles = values.into_iter().enumerate().map(move |(col, cell)| {
        let given = givens[col].is_some();
        let label = cell.map(|value| value.to_string()).unwrap_or_default();
        let cell_options = PuzzleCellBundleOptions {
            label,
            font_size: DIGIT_SIZE_REM * DEFAULT_REM_SIZE_PX,
            given,
            position: PuzzleCellPosition { row, col },
            cell_node: Node {
                border: UiRect::all(Val::Px(2.0)),
                overflow: Overflow::clip(),
                ..default()
            },
            text_node: default(),
        };
        let cell_width = 100.0 / side as f32;

        (
            Node {
                width: Val::Percent(cell_width),
                height: Val::Percent(100.0),
                align_items: AlignItems::Stretch,
                justify_content: JustifyContent::Stretch,
                border: cell_border(row, col, side),
                ..default()
            },
            ThemedBorderColor,
            // Bevy connects accessibility nodes through their immediate parents.
            // AccessKit exposes the separator wrapper's children under the row.
            AccessibilityNode(AccessKitNode::new(Role::GenericContainer)),
            children![puzzle_cell_bundle(cell_options)],
        )
    });

    let row_height = 100.0 / side as f32;
    let mut accessible = AccessKitNode::new(Role::Row);
    accessible.set_row_index(row);

    (
        Node {
            width: Val::Percent(100.0),
            height: Val::Percent(row_height),
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::Stretch,
            align_items: AlignItems::Stretch,
            ..default()
        },
        AccessibilityNode(accessible),
        Children::spawn(SpawnIter(cell_bundles)),
    )
}

#[must_use]
pub(in crate::plugins) fn classic_puzzle_bundle(
    puzzle: &ClassicDefinition,
    session: &GameSession,
) -> impl Bundle {
    let side = puzzle.side();
    let mut accessible = AccessKitNode::new(Role::Grid);
    accessible.set_label(PUZZLE_BOARD_LABEL);
    accessible.set_row_count(side);
    accessible.set_column_count(side);

    let values = std::array::from_fn::<_, NUM_COLS, _>(|row| {
        std::array::from_fn(|col| session.value(row, col))
    });
    let row_bundles = (*puzzle.givens())
        .into_iter()
        .zip(values)
        .enumerate()
        .map(move |(row, (givens, values))| row_bundle(givens, values, row, side));

    (
        ClassicBoard,
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            justify_content: JustifyContent::Stretch,
            flex_shrink: 0.0,
            ..default()
        },
        AccessibilityNode(accessible),
        #[cfg(any(
            all(target_family = "wasm", feature = "browser-test-ui"),
            all(not(target_family = "wasm"), feature = "native-test-ui"),
        ))]
        crate::plugins::test_ui::UiControl::PuzzleBoard,
        ThemedBackgroundColor,
        ThemedBorderColor,
        ThemedBorderRadius,
        ThemedBorderRect,
        Children::spawn(SpawnIter(row_bundles)),
    )
}

type CellDigits<'w, 's> = Query<
    'w,
    's,
    (&'static mut TextFont, Has<CandidateDigit>),
    Or<(With<PuzzleCellValue>, With<CandidateDigit>)>,
>;

pub(in crate::plugins) fn fit_classic_digits(
    cells: Query<&ComputedNode, With<PuzzleCell>>,
    mut values: CellDigits,
    rem_size: Option<Res<RemSize>>,
) {
    let Some(cell_side) = cells
        .iter()
        .filter(|cell| !cell.is_empty())
        .map(|cell| {
            let inset = cell.content_inset();
            let inner_size = cell.size() - inset.min_inset - inset.max_inset;
            inner_size.min_element() * cell.inverse_scale_factor()
        })
        .reduce(f32::min)
    else {
        return;
    };

    let rem_size = rem_size.map_or(DEFAULT_REM_SIZE_PX, |size| size.0);
    // Keep the font uniform across cells and leave room for the 1.2em line height.
    let fit = (cell_side * 0.75).floor().max(1.0);
    let font_size = if fit < DIGIT_SIZE_REM * rem_size {
        FontSize::Px(fit)
    } else {
        FontSize::Rem(DIGIT_SIZE_REM)
    };
    let candidate_size = FontSize::Px(
        ((cell_side - 2.0 * CANDIDATE_INSET) / (3.0 * CANDIDATE_LINE_HEIGHT))
            .floor()
            .clamp(1.0, rem_size),
    );
    for (mut font, candidate) in &mut values {
        let size = if candidate { candidate_size } else { font_size };
        if font.font_size != size {
            font.font_size = size;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_fit_the_smallest_cell_at_either_display_scale() {
        for scale in [1.0_f32, 2.0] {
            let mut app = App::new();
            app.insert_resource(RemSize(25.0))
                .add_systems(Update, fit_classic_digits);

            // Give the smaller cell a 2px border per side. Its usable width
            // starts just below the 60 logical pixels needed for 1.8rem text.
            let mut smaller = ComputedNode {
                size: Vec2::new(63.0, 68.0) * scale,
                inverse_scale_factor: scale.recip(),
                ..default()
            };
            smaller.border.min_inset = Vec2::splat(2.0 * scale);
            smaller.border.max_inset = smaller.border.min_inset;
            let larger = ComputedNode {
                size: Vec2::splat(72.0 * scale),
                ..smaller
            };
            let world = app.world_mut();
            let small_cell = world.spawn((PuzzleCell, smaller)).id();
            world.spawn((PuzzleCell, larger));
            world.spawn(PuzzleCell);
            let values = [
                world.spawn(PuzzleCellValue).id(),
                world.spawn(PuzzleCellValue).id(),
            ];

            for (width, expected) in [(63.0, FontSize::Px(44.0)), (64.0, FontSize::Rem(1.8))] {
                app.world_mut()
                    .get_mut::<ComputedNode>(small_cell)
                    .unwrap()
                    .size
                    .x = width * scale;
                app.update();

                for value in values {
                    let font = app.world().get::<TextFont>(value).unwrap();
                    assert_eq!(font.font_size, expected, "{width}px at {scale}×");
                }
            }
        }
    }
}
