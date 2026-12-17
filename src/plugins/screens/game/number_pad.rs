use accesskit::{Node as AccessKitNode, Role};
use bevy::{
    a11y::AccessibilityNode, input_focus::InputFocus, picking::Pickable, prelude::*,
    ui::InteractionDisabled, ui_widgets::Activate,
};

use crate::{
    plugins::common::{
        bundles::puzzle_cell::{CellEntries, PuzzleCellKind},
        svg::{icon_label, SvgIcon},
        theme::{
            button::ActionButton,
            node::{
                ThemedBackgroundColor, ThemedBorderColor, ThemedBorderRadius, ThemedBorderRect,
            },
            text::{ThemedFontWeight, ThemedTextColor},
        },
    },
    puzzles::CellValue,
};

use super::PuzzleInfoDialog;

pub(super) const PAD_LABEL: &str = "Number pad";
pub(super) const ERASE_LABEL: &str = "Erase digit";
pub(super) const PAD_WIDTH: f32 = 264.0;
const KEY_HEIGHT: f32 = 44.0;
const KEY_GAP: f32 = 6.0;
pub(super) const PAD_HEIGHT: f32 = KEY_HEIGHT * 2.0 + KEY_GAP;

#[derive(Component, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::plugins) enum NumberPadKey {
    Digit(u8),
    Erase,
}

impl NumberPadKey {
    fn entry(self) -> CellValue {
        match self {
            Self::Digit(digit) => Some(digit),
            Self::Erase => None,
        }
    }
}

pub(super) fn spawn(commands: &mut Commands, parent: Entity) {
    let mut accessible = AccessKitNode::new(Role::Group);
    accessible.set_label(PAD_LABEL);
    let pad = commands
        .spawn((
            ChildOf(parent),
            AccessibilityNode(accessible),
            Pickable::IGNORE,
            Node {
                display: Display::Grid,
                width: px(PAD_WIDTH),
                max_width: percent(100.0),
                height: px(PAD_HEIGHT),
                flex_shrink: 0.0,
                grid_template_columns: RepeatedGridTrack::flex(5, 1.0),
                grid_template_rows: RepeatedGridTrack::px(2, KEY_HEIGHT),
                column_gap: px(KEY_GAP),
                row_gap: px(KEY_GAP),
                ..default()
            },
        ))
        .id();
    for key in (1..=9)
        .map(NumberPadKey::Digit)
        .chain([NumberPadKey::Erase])
    {
        let mut button = commands.spawn((
            key,
            ChildOf(pad),
            ActionButton,
            InteractionDisabled,
            ThemedBackgroundColor,
            ThemedBorderColor,
            ThemedBorderRadius,
            ThemedBorderRect,
            Node {
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
        ));
        button.with_children(|parent| match key {
            NumberPadKey::Digit(digit) => {
                parent.spawn((
                    Text::new(digit.to_string()),
                    TextFont::from_font_size(16.0),
                    ThemedFontWeight::Bold,
                    ThemedTextColor,
                    Pickable::IGNORE,
                ));
            }
            NumberPadKey::Erase => {
                parent.spawn((
                    SvgIcon::new("icons/backspace.svg"),
                    Node {
                        width: px(24.0),
                        height: px(24.0),
                        ..default()
                    },
                ));
                parent.spawn(icon_label(ERASE_LABEL));
            }
        });
        #[cfg(all(target_family = "wasm", feature = "browser-test-ui"))]
        button.insert(match key {
            NumberPadKey::Digit(digit) => crate::plugins::test_ui::UiControl::NumberPadDigit(digit),
            NumberPadKey::Erase => crate::plugins::test_ui::UiControl::ErasePuzzleEntry,
        });
        button.observe(activate);
    }
}

pub(super) fn sync_enabled(
    mut commands: Commands,
    focus: Res<InputFocus>,
    cells: Query<&PuzzleCellKind>,
    dialog: Option<Res<PuzzleInfoDialog>>,
    keys: Query<(Entity, Has<InteractionDisabled>), With<NumberPadKey>>,
) {
    let enabled = dialog.is_none()
        && focus.get().and_then(|cell| cells.get(cell).ok()) == Some(&PuzzleCellKind::Editable);
    for (entity, disabled) in &keys {
        match (enabled, disabled) {
            (true, true) => {
                commands.entity(entity).remove::<InteractionDisabled>();
            }
            (false, false) => {
                commands.entity(entity).insert(InteractionDisabled);
            }
            _ => {}
        }
    }
}

fn activate(
    event: On<Activate>,
    keys: Query<&NumberPadKey>,
    focus: Res<InputFocus>,
    dialog: Option<Res<PuzzleInfoDialog>>,
    mut entries: CellEntries,
) {
    if let (None, Some(cell), Ok(key)) = (dialog, focus.get(), keys.get(event.entity)) {
        entries.apply(cell, key.entry());
    }
}
