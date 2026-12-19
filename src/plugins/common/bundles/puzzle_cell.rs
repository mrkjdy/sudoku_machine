use accesskit::{Node as AccessKitNode, Role};
use bevy::{
    a11y::AccessibilityNode,
    ecs::{spawn::SpawnIter, system::SystemParam},
    input_focus::InputFocus,
    picking::{hover::Hovered, Pickable},
    prelude::*,
    text::LineHeight,
    ui::FocusPolicy,
};

use crate::{
    plugins::{
        common::theme::{
            focus::PointerFocusable,
            node::{ThemedBorderRadius, ThemedBorderRect},
            text::{ThemedFontWeight, ThemedTextColor},
        },
        puzzles::ActiveGame,
    },
    puzzles::{classic::grid::NUM_ROWS, ClassicCandidates, Grid},
    utility::bitset::BitSet16,
};

#[derive(Default, Clone)]
pub struct PuzzleCellBundleOptions {
    pub label: String,
    pub font_size: f32,
    pub given: bool,
    pub position: PuzzleCellPosition,
    pub cell_node: Node,
    pub text_node: Node,
}

#[derive(Component)]
#[require(
    PointerFocusable,
    Pickable,
    Hovered,
    Node,
    FocusPolicy::Block,
    ThemedBorderRadius,
    ThemedBorderRect
)]
pub struct PuzzleCell;

pub(in crate::plugins) const PUZZLE_BOARD_LABEL: &str = "Sudoku board";
pub const PUZZLE_CELL_NEIGHBOR_HIGHLIGHT_COLOR: Color = Color::srgba(0.45, 0.55, 0.95, 0.35);

#[derive(Component, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(
    any(
        all(target_family = "wasm", feature = "browser-test-ui"),
        all(not(target_family = "wasm"), feature = "native-test-ui"),
    ),
    derive(Reflect),
    reflect(Component)
)]
pub enum PuzzleCellKind {
    #[default]
    Editable,
    Given,
}

#[derive(Component)]
#[cfg_attr(
    any(
        all(target_family = "wasm", feature = "browser-test-ui"),
        all(not(target_family = "wasm"), feature = "native-test-ui"),
    ),
    derive(Reflect),
    reflect(Component)
)]
#[require(Text, ThemedTextColor)]
pub struct PuzzleCellValue;

#[derive(Component)]
struct CandidateGrid;

#[derive(Component)]
pub(in crate::plugins) struct CandidateDigit(u8);

pub(in crate::plugins) const CANDIDATE_INSET: f32 = 3.0;
pub(in crate::plugins) const CANDIDATE_LINE_HEIGHT: f32 = 0.8;

pub(in crate::plugins) fn candidate_font_fit(side: f32) -> f32 {
    (side / (3.0 * CANDIDATE_LINE_HEIGHT)).floor()
}

pub(in crate::plugins) fn logical_content_size(node: &ComputedNode) -> Vec2 {
    let inset = node.content_inset();
    (node.size() - inset.min_inset - inset.max_inset) * node.inverse_scale_factor()
}

#[derive(SystemParam)]
pub(in crate::plugins) struct CandidateNodes<'w, 's> {
    grids: Query<'w, 's, Option<&'static Children>, With<CandidateGrid>>,
    digits: Query<'w, 's, &'static CandidateDigit>,
}

#[derive(Component, Clone, Copy, Default)]
#[cfg_attr(
    any(
        all(target_family = "wasm", feature = "browser-test-ui"),
        all(not(target_family = "wasm"), feature = "native-test-ui"),
    ),
    derive(Reflect),
    reflect(Component)
)]
pub struct PuzzleCellPosition {
    pub row: usize,
    pub col: usize,
}

#[derive(SystemParam)]
pub(in crate::plugins) struct CellEntries<'w, 's> {
    pub(in crate::plugins) cells:
        Query<'w, 's, (Entity, &'static PuzzleCellPosition), With<PuzzleCell>>,
    session: Option<ResMut<'w, ActiveGame>>,
}

impl CellEntries<'_, '_> {
    pub(in crate::plugins) fn place_digit(&mut self, cell: Entity, digit: u8) -> bool {
        let (Some(session), Ok((_, position))) =
            (self.session.as_deref_mut(), self.cells.get(cell))
        else {
            return false;
        };
        session.set_entry(position.row, position.col, Some(digit))
    }

    pub(in crate::plugins) fn toggle_candidate(&mut self, cell: Entity, digit: u8) -> bool {
        let (Some(session), Ok((_, position))) =
            (self.session.as_deref_mut(), self.cells.get(cell))
        else {
            return false;
        };
        session.toggle_candidate(position.row, position.col, digit)
    }

    pub(in crate::plugins) fn clear(&mut self, cell: Entity) -> bool {
        let (Some(session), Ok((_, position))) =
            (self.session.as_deref_mut(), self.cells.get(cell))
        else {
            return false;
        };
        session.clear_cell(position.row, position.col)
    }
}

#[derive(Resource)]
pub struct PuzzleCellBoard {
    pub(in crate::plugins) rows: usize,
    pub(in crate::plugins) cols: usize,
    pub(in crate::plugins) last_focused_cell: Option<Entity>,
}

impl PuzzleCellBoard {
    pub fn new(rows: usize, cols: usize) -> Self {
        Self {
            rows,
            cols,
            last_focused_cell: None,
        }
    }
}

pub fn puzzle_cell_bundle(options: PuzzleCellBundleOptions) -> impl Bundle {
    let PuzzleCellBundleOptions {
        label,
        font_size,
        given,
        position,
        mut cell_node,
        mut text_node,
    } = options;

    if matches!(cell_node.width, Val::Auto) {
        cell_node.width = Val::Percent(100.0);
    }
    if matches!(cell_node.height, Val::Auto) {
        cell_node.height = Val::Percent(100.0);
    }
    cell_node.align_items = AlignItems::Center;
    cell_node.justify_content = JustifyContent::Center;

    text_node.justify_content = JustifyContent::Center;

    let weight = if given {
        ThemedFontWeight::Bold
    } else {
        ThemedFontWeight::Regular
    };

    let kind = PuzzleCellKind::from(given);
    let mut accessible = AccessKitNode::new(Role::GridCell);
    accessible.set_row_index(position.row);
    accessible.set_column_index(position.col);
    if given {
        accessible.set_read_only();
    }
    update_accessible_value(&mut accessible, position, kind, &label);

    (
        PuzzleCell,
        kind,
        position,
        AccessibilityNode(accessible),
        // Draw the selection inside the cell to leave a gap by the grid lines.
        Outline::new(px(3.0), px(-5.0), Color::NONE),
        cell_node,
        children![(
            PuzzleCellValue,
            Pickable::IGNORE,
            Text::from(label),
            TextFont::from_font_size(font_size),
            weight,
            ThemedTextColor,
            text_node,
        )],
    )
}

fn update_accessible_value(
    node: &mut AccessKitNode,
    position: PuzzleCellPosition,
    kind: PuzzleCellKind,
    value: &str,
) {
    let value = if value.is_empty() { "Empty" } else { value };
    let read_only = if kind == PuzzleCellKind::Given {
        ", read-only"
    } else {
        ""
    };
    node.set_label(format!(
        "Row {}, column {}, {value}{read_only}",
        position.row + 1,
        position.col + 1,
    ));
    node.set_value(value);
}

impl From<bool> for PuzzleCellKind {
    fn from(value: bool) -> Self {
        if value {
            Self::Given
        } else {
            Self::Editable
        }
    }
}

pub(in crate::plugins) fn sync_puzzle_cell_values(
    session: Res<ActiveGame>,
    board: Option<Res<PuzzleCellBoard>>,
    mut previous: Local<(Grid<NUM_ROWS, NUM_ROWS>, ClassicCandidates)>,
    mut commands: Commands,
    mut cells: Query<
        (
            Entity,
            &PuzzleCellPosition,
            &PuzzleCellKind,
            &Children,
            &mut AccessibilityNode,
        ),
        With<PuzzleCell>,
    >,
    mut values: Query<&mut Text, With<PuzzleCellValue>>,
    candidates: CandidateNodes,
) {
    let Some(board) = board else { return };
    let (previous_entries, previous_candidates) = &mut *previous;
    let new_board = board.is_added();
    if !new_board
        && *previous_entries == *session.entries()
        && *previous_candidates == *session.candidates()
    {
        return;
    }
    for (entity, &position, &kind, children, mut accessible) in &mut cells {
        let PuzzleCellPosition { row, col } = position;
        let marks = session.candidates()[row][col];
        if kind == PuzzleCellKind::Given
            || (!new_board
                && previous_entries[row][col] == session.entries()[row][col]
                && previous_candidates[row][col] == marks)
        {
            continue;
        }
        let value = session
            .value(row, col)
            .map(|digit| digit.to_string())
            .unwrap_or_default();
        for child in children.iter() {
            if let Ok(mut text) = values.get_mut(child) {
                if text.0 != value {
                    text.0.clone_from(&value);
                }
            }
        }
        candidates.sync(&mut commands, entity, children, marks);
        if marks.is_empty() {
            update_accessible_value(&mut accessible.0, position, kind, &value);
        } else {
            let digits = marks
                .iter()
                .map(|digit| digit.to_string())
                .collect::<Vec<_>>();
            let label = format!("Candidates {}", digits.join(", "));
            update_accessible_value(&mut accessible.0, position, kind, &label);
        }
    }
    *previous_entries = *session.entries();
    *previous_candidates = *session.candidates();
}

impl CandidateNodes<'_, '_> {
    fn sync(&self, commands: &mut Commands, cell: Entity, children: &Children, marks: BitSet16) {
        let existing = children
            .iter()
            .find_map(|child| self.grids.get(child).ok().map(|digits| (child, digits)));
        let Some((grid, digits)) = existing else {
            if !marks.is_empty() {
                commands.entity(cell).with_child(candidate_grid(marks));
            }
            return;
        };
        if marks.is_empty() {
            commands.entity(grid).despawn();
            return;
        }

        let mut retained = BitSet16::default();
        for child in digits.into_iter().flat_map(|children| children.iter()) {
            if let Ok(&CandidateDigit(digit)) = self.digits.get(child) {
                if marks.has(digit) {
                    retained.insert(digit);
                } else {
                    commands.entity(child).despawn();
                }
            }
        }
        // Preserve unchanged digits and their text layout when a mark is toggled.
        for digit in marks.iter().filter(|&digit| !retained.has(digit)) {
            commands.entity(grid).with_child(candidate_digit(digit));
        }
    }
}

pub(in crate::plugins) fn candidate_slot(digit: u8) -> Node {
    let index = i16::from(digit - 1);
    Node {
        grid_row: GridPlacement::start(1 + index / 3),
        grid_column: GridPlacement::start(1 + index % 3),
        align_self: AlignSelf::Center,
        justify_self: JustifySelf::Center,
        ..default()
    }
}

pub(in crate::plugins) fn candidate_grid_node() -> Node {
    Node {
        display: Display::Grid,
        grid_template_columns: RepeatedGridTrack::flex(3, 1.0),
        grid_template_rows: RepeatedGridTrack::flex(3, 1.0),
        ..default()
    }
}

fn candidate_digit(digit: u8) -> impl Bundle {
    (
        CandidateDigit(digit),
        Pickable::IGNORE,
        Text::new(digit.to_string()),
        TextFont::from_font_size(9.0),
        LineHeight::RelativeToFont(CANDIDATE_LINE_HEIGHT),
        ThemedFontWeight::Regular,
        ThemedTextColor,
        candidate_slot(digit),
    )
}

fn candidate_grid(marks: BitSet16) -> impl Bundle {
    let digits = (1..=9)
        .filter(move |&digit| marks.has(digit))
        .map(candidate_digit);
    (
        CandidateGrid,
        Pickable::IGNORE,
        Node {
            position_type: PositionType::Absolute,
            top: px(CANDIDATE_INSET),
            bottom: px(CANDIDATE_INSET),
            left: px(CANDIDATE_INSET),
            right: px(CANDIDATE_INSET),
            ..candidate_grid_node()
        },
        Children::spawn(SpawnIter(digits)),
    )
}

pub(in crate::plugins) fn remember_focused_cell(
    focus: Res<InputFocus>,
    cells: Query<(), With<PuzzleCell>>,
    board: Option<ResMut<PuzzleCellBoard>>,
) {
    if let (Some(cell), Some(mut board)) = (focus.get().filter(|cell| cells.contains(*cell)), board)
    {
        board.last_focused_cell = Some(cell);
    }
}
