use accesskit::{Node as AccessKitNode, Role};
use bevy::{
    a11y::AccessibilityNode,
    input::keyboard::Key,
    input_focus::InputFocus,
    picking::{hover::Hovered, Pickable},
    prelude::*,
    ui::FocusPolicy,
};

use crate::plugins::common::theme::{
    focus::{FocusOutline, PointerFocusable},
    node::{ThemedBorderColor, ThemedBorderRadius, ThemedBorderRect},
    text::{ThemedFontWeight, ThemedTextColor},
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
    BorderColor,
    FocusOutline,
    ThemedBorderColor,
    ThemedBorderRadius,
    ThemedBorderRect
)]
pub struct PuzzleCell;

pub(in crate::plugins) const PUZZLE_BOARD_LABEL: &str = "Sudoku board";
pub const PUZZLE_CELL_NEIGHBOR_HIGHLIGHT_COLOR: Color = Color::srgba(0.45, 0.55, 0.95, 0.35);

#[derive(Component, Clone, Copy, PartialEq, Eq, Default)]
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

#[derive(Message)]
pub struct PuzzleCellEdited {
    pub entity: Entity,
    pub position: PuzzleCellPosition,
    pub value: Option<u8>,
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

    let focus_outline = if given {
        FocusOutline::new(Color::NONE, Some(Color::srgb(0.6, 0.6, 0.6)))
    } else {
        FocusOutline::transparent()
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
        focus_outline,
        BorderColor::DEFAULT,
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

enum PuzzleCellEdit {
    Set(u8),
    Clear,
}

fn key_to_cell_edit(key: &Key) -> Option<PuzzleCellEdit> {
    match key {
        Key::Character(value) => {
            let mut chars = value.chars();
            let ch = chars.next()?;
            if chars.next().is_some() {
                return None;
            }
            let digit = ch.to_digit(10)? as u8;
            if (1..=9).contains(&digit) {
                Some(PuzzleCellEdit::Set(digit))
            } else {
                None
            }
        }
        Key::Backspace | Key::Delete => Some(PuzzleCellEdit::Clear),
        _ => None,
    }
}

#[derive(bevy::ecs::system::SystemParam)]
pub(in crate::plugins) struct PuzzleCellKeyboard<'w, 's> {
    cells: Query<
        'w,
        's,
        (
            &'static PuzzleCellPosition,
            &'static PuzzleCellKind,
            &'static Children,
            &'static mut AccessibilityNode,
        ),
    >,
    values: Query<'w, 's, &'static mut Text, With<PuzzleCellValue>>,
    edits: MessageWriter<'w, PuzzleCellEdited>,
}

impl PuzzleCellKeyboard<'_, '_> {
    pub(in crate::plugins) fn edit(&mut self, cell: Entity, key: &Key) -> bool {
        let Some(edit) = key_to_cell_edit(key) else {
            return false;
        };
        let Ok((&position, &PuzzleCellKind::Editable, children, mut accessible)) =
            self.cells.get_mut(cell)
        else {
            return false;
        };
        let Some(value_entity) = children.iter().find(|child| self.values.contains(*child)) else {
            return false;
        };

        let mut text = self.values.get_mut(value_entity).unwrap();
        let value = match edit {
            PuzzleCellEdit::Set(value) => {
                text.0 = value.to_string();
                Some(value)
            }
            PuzzleCellEdit::Clear => {
                text.0.clear();
                None
            }
        };
        update_accessible_value(&mut accessible, position, PuzzleCellKind::Editable, &text.0);
        self.edits.write(PuzzleCellEdited {
            entity: cell,
            position,
            value,
        });
        true
    }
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
