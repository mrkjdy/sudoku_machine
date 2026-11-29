use bevy::{
    input::{keyboard::Key, keyboard::KeyboardInput, ButtonState},
    input_focus::{FocusCause, InputFocus},
    prelude::*,
};

use crate::plugins::nav::{PauseButton, SeedButton};

use crate::plugins::common::theme::{
    focus::{EscapeHandled, FocusOutline},
    node::{ThemedBackgroundColor, ThemedBorderColor, ThemedBorderRadius, ThemedBorderRect},
    text::{ThemedFontWeight, ThemedTextColor},
};

#[derive(Default, Clone)]
pub struct PuzzleCellBundleOptions {
    pub label: String,
    pub font_size: f32,
    pub given: bool,
    pub cell_node: Node,
    pub text_node: Node,
}

#[derive(Component)]
#[require(
    Button,
    Node,
    Interaction,
    BorderColor,
    FocusOutline,
    ThemedBackgroundColor,
    ThemedBorderColor,
    ThemedBorderRadius,
    ThemedBorderRect
)]
pub struct PuzzleCell;

#[derive(Component)]
pub struct PuzzleCellNeighborHighlight {
    pub previous: Color,
}

pub const PUZZLE_CELL_NEIGHBOR_HIGHLIGHT_COLOR: Color = Color::srgba(0.45, 0.55, 0.95, 0.35);

#[derive(Component, Clone, Copy, PartialEq, Eq, Default)]
pub enum PuzzleCellKind {
    #[default]
    Editable,
    Given,
}

#[derive(Component)]
#[require(Text, ThemedTextColor)]
pub struct PuzzleCellValue;

#[derive(Component, Clone, Copy, Default)]
pub struct PuzzleCellPosition {
    pub row: usize,
    pub col: usize,
}

#[derive(Resource)]
pub struct PuzzleCellBoard {
    rows: usize,
    cols: usize,
    last_focused_cell: Option<Entity>,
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

    (
        PuzzleCell,
        PuzzleCellKind::from(given),
        focus_outline,
        BorderColor::DEFAULT,
        cell_node,
        children![(
            PuzzleCellValue,
            Text::from(label),
            TextFont::from_font_size(font_size),
            weight,
            ThemedTextColor,
            text_node,
        )],
    )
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

type GameHeaderButtons<'w, 's> =
    Query<'w, 's, (Entity, Has<SeedButton>), Or<(With<PauseButton>, With<SeedButton>)>>;

pub(in crate::plugins) fn puzzle_cell_input_system(
    mut input_focus: ResMut<InputFocus>,
    mut keyboard_input_events: MessageReader<KeyboardInput>,
    cell_query: Query<(Entity, &PuzzleCellPosition, &PuzzleCellKind, &Children)>,
    mut value_query: Query<&mut Text, With<PuzzleCellValue>>,
    board: Option<ResMut<PuzzleCellBoard>>,
    (mut edit_events, mut escape_handled): (
        MessageWriter<PuzzleCellEdited>,
        MessageWriter<EscapeHandled>,
    ),
    header: GameHeaderButtons,
) {
    let Some(mut board) = board else {
        keyboard_input_events.clear();
        return;
    };
    let current_focus = input_focus.get();
    let target_cell = current_focus.or(board.last_focused_cell);
    let Some((target_entity, position_ref, kind_ref, children_ref)) =
        target_cell.and_then(|entity| cell_query.get(entity).ok())
    else {
        let direction = keyboard_input_events
            .read()
            .filter(|event| event.state == ButtonState::Pressed && !event.repeat)
            .filter_map(|event| match event.logical_key {
                Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight => {
                    Some(&event.logical_key)
                }
                _ => None,
            })
            .last();
        let pause = header
            .iter()
            .find_map(|(entity, seed)| (!seed).then_some(entity));
        let seed = header
            .iter()
            .find_map(|(entity, seed)| seed.then_some(entity));
        let next = match direction {
            Some(Key::ArrowLeft) => pause,
            Some(Key::ArrowRight) => seed,
            Some(Key::ArrowUp) if current_focus.is_none_or(|entity| !header.contains(entity)) => {
                seed.or(pause)
            }
            Some(Key::ArrowDown) => board
                .last_focused_cell
                .filter(|cell| cell_query.contains(*cell))
                .or_else(|| find_cell_entity(&cell_query, 0, 0)),
            _ => None,
        };
        if let Some(entity) = next.filter(|entity| Some(*entity) != current_focus) {
            input_focus.set(entity, FocusCause::Navigated);
        }
        return;
    };
    board.last_focused_cell = Some(target_entity);
    let position = *position_ref;
    let kind = *kind_ref;
    let children: Vec<Entity> = children_ref.iter().collect::<Vec<Entity>>();

    let mut pending_edit: Option<PuzzleCellEdit> = None;
    let mut pending_move: Option<(isize, isize)> = None;
    let mut clear_focus = false;
    let has_current_focus = current_focus.is_some();

    for keyboard_input_event in keyboard_input_events.read() {
        if keyboard_input_event.state != ButtonState::Pressed {
            continue;
        }
        match &keyboard_input_event.logical_key {
            Key::Escape => {
                if has_current_focus && !keyboard_input_event.repeat {
                    clear_focus = true;
                }
            }
            Key::ArrowUp => pending_move = Some((-1, 0)),
            Key::ArrowDown => pending_move = Some((1, 0)),
            Key::ArrowLeft => pending_move = Some((0, -1)),
            Key::ArrowRight => pending_move = Some((0, 1)),
            _ => {
                if kind == PuzzleCellKind::Editable {
                    if let Some(edit) = key_to_cell_edit(&keyboard_input_event.logical_key) {
                        pending_edit = Some(edit);
                    }
                }
            }
        }
    }

    if clear_focus {
        escape_handled.write_default();
        input_focus.clear();
        return;
    }

    if let Some((row_delta, col_delta)) = pending_move {
        let new_row = position.row as isize + row_delta;
        let new_col = position.col as isize + col_delta;
        if new_row < 0 && has_current_focus {
            let above = header
                .iter()
                .find_map(|(entity, seed)| seed.then_some(entity))
                .or_else(|| header.iter().next().map(|(entity, _)| entity));
            if let Some(entity) = above {
                input_focus.set(entity, FocusCause::Navigated);
            }
            return;
        }
        if (0..board.rows as isize).contains(&new_row)
            && (0..board.cols as isize).contains(&new_col)
        {
            if let Some(new_focus) =
                find_cell_entity(&cell_query, new_row as usize, new_col as usize)
            {
                input_focus.set(new_focus, FocusCause::Navigated);
                board.last_focused_cell = Some(new_focus);
            }
        }
        return;
    }

    let Some(edit) = pending_edit else {
        return;
    };

    let mut value_entity = None;
    for child in &children {
        if value_query.get(*child).is_ok() {
            value_entity = Some(*child);
            break;
        }
    }
    let Some(value_entity) = value_entity else {
        return;
    };

    if let Ok(mut text) = value_query.get_mut(value_entity) {
        match edit {
            PuzzleCellEdit::Set(value) => {
                text.0 = value.to_string();
                edit_events.write(PuzzleCellEdited {
                    entity: target_entity,
                    position,
                    value: Some(value),
                });
            }
            PuzzleCellEdit::Clear => {
                text.0.clear();
                edit_events.write(PuzzleCellEdited {
                    entity: target_entity,
                    position,
                    value: None,
                });
            }
        }
    }

    if !has_current_focus {
        input_focus.set(target_entity, FocusCause::Navigated);
    }
}

fn find_cell_entity(
    cell_query: &Query<(Entity, &PuzzleCellPosition, &PuzzleCellKind, &Children)>,
    target_row: usize,
    target_col: usize,
) -> Option<Entity> {
    cell_query.iter().find_map(|(entity, position, _, _)| {
        (position.row == target_row && position.col == target_col).then_some(entity)
    })
}
