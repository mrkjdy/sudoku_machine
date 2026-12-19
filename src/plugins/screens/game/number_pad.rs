use accesskit::{Node as AccessKitNode, Role, Toggled};
use bevy::{
    a11y::AccessibilityNode, input_focus::InputFocus, picking::Pickable, prelude::*,
    text::LineHeight, ui::InteractionDisabled, ui_widgets::Activate,
};

use crate::{
    plugins::{
        common::{
            bundles::puzzle_cell::{
                candidate_font_fit, candidate_grid_node, candidate_slot, logical_content_size,
                CellEntries, PuzzleCellKind, CANDIDATE_LINE_HEIGHT,
            },
            svg::{icon_label, SvgIcon},
            theme::{
                button::{NumberPadButton, ThemedButton},
                node::{
                    ThemedBackgroundColor, ThemedBorderColor, ThemedBorderRadius, ThemedBorderRect,
                },
                text::{ThemedFontWeight, ThemedTextColor},
                Theme,
            },
        },
        puzzles::classic::ClassicDigitSizes,
    },
    puzzles::{classic::grid::NUM_COLS, CellValue},
};

use super::PuzzleInfoDialog;

pub(super) const PAD_LABEL: &str = "Number pad";
pub(super) const ERASE_LABEL: &str = "Erase cell";
pub(super) const MODE_LABEL: &str = "Mark candidates";
pub(super) const MODE_DESCRIPTION: &str = "Press Space on the board to switch entry modes.";
const WIDE_COLUMNS: u16 = 5;
const WIDE_ROWS: u16 = 2;
const NARROW_COLUMNS: u16 = 4;
const NARROW_ROWS: u16 = 3;
const MODE_HEIGHT: f32 = 36.0;
pub(super) const MODE_ROW_HEIGHT: f32 = MODE_HEIGHT + KEY_GAP;
const MIN_KEY_WIDTH: f32 = 48.0;
const MIN_KEY_HEIGHT: f32 = 44.0;
const KEY_GAP: f32 = 6.0;
const PEN_LINE_HEIGHT: f32 = 1.2;
const MIN_PEN_FONT_SIZE: f32 = 12.0;
const MIN_CANDIDATE_FONT_SIZE: f32 = 10.0;
pub(super) const COMPACT_WIDTH: f32 =
    MIN_KEY_WIDTH * WIDE_COLUMNS as f32 + (WIDE_COLUMNS - 1) as f32 * KEY_GAP;
pub(super) const COMPACT_HEIGHT: f32 = minimum_height(false);

pub(super) const fn minimum_height(narrow: bool) -> f32 {
    let rows = if narrow { NARROW_ROWS } else { WIDE_ROWS };
    MODE_ROW_HEIGHT + rows as f32 * MIN_KEY_HEIGHT + (rows - 1) as f32 * KEY_GAP
}

#[derive(Component)]
pub(super) struct NumberPad;

#[derive(Component)]
pub(super) struct DigitLabel(PadMode);

#[derive(Component)]
pub(super) struct ModeButton;

#[derive(Component)]
pub(super) struct ModeIcon(PadMode);

pub(super) struct PadLayout {
    pub(super) size: Vec2,
    columns: u16,
    rows: u16,
}

impl PadLayout {
    pub(super) fn apply(&self, style: &mut Mut<Node>) {
        let width = px(self.size.x);
        let height = px(self.size.y);
        if style.width != width || style.height != height {
            style.width = width;
            style.height = height;
        }
        let rows = RepeatedGridTrack::flex(self.rows, 1.0);
        if style.grid_template_rows != std::slice::from_ref(&rows) {
            style.grid_template_rows = vec![rows];
            style.grid_template_columns = RepeatedGridTrack::flex(self.columns, 1.0);
        }
    }
}

pub(super) fn fit(board_side: f32, available: Vec2, narrow: bool) -> PadLayout {
    let (columns, rows) = if narrow {
        (NARROW_COLUMNS, NARROW_ROWS)
    } else {
        (WIDE_COLUMNS, WIDE_ROWS)
    };
    let row_gaps = (rows - 1) as f32 * KEY_GAP;
    let column_gaps = (columns - 1) as f32 * KEY_GAP;
    let key_side = (board_side / NUM_COLS as f32)
        .min((available.x - column_gaps) / columns as f32)
        .min((available.y - MODE_ROW_HEIGHT - row_gaps) / rows as f32);
    let key_width = key_side.max(MIN_KEY_WIDTH);
    let key_height = key_side.max(MIN_KEY_HEIGHT);
    PadLayout {
        size: Vec2::new(
            (key_width * columns as f32 + column_gaps).min(available.x.max(0.0)),
            key_height * rows as f32 + row_gaps,
        ),
        columns,
        rows,
    }
}

pub(super) fn fit_digits(
    In(board_sizes): In<Option<ClassicDigitSizes>>,
    keys: Query<(&NumberPadKey, &ComputedNode)>,
    mut labels: Query<(&DigitLabel, &mut TextFont)>,
) {
    let Some(board_sizes) = board_sizes else {
        return;
    };
    let Some(key_size) = keys
        .iter()
        .filter(|(key, node)| matches!(key, NumberPadKey::Digit(_)) && !node.is_empty())
        .map(|(_, node)| logical_content_size(node))
        .reduce(Vec2::min)
    else {
        return;
    };

    // A short board can have tiny digits even when its touch targets have room.
    let pen_fit = key_size.x.min(key_size.y / PEN_LINE_HEIGHT).floor();
    let pen = FontSize::Px(board_sizes.placed.min(pen_fit).max(MIN_PEN_FONT_SIZE));
    let pencil_fit = candidate_font_fit(key_size.min_element());
    let pencil = FontSize::Px(
        board_sizes
            .candidate
            .min(pencil_fit)
            .max(MIN_CANDIDATE_FONT_SIZE),
    );

    for (label, mut font) in &mut labels {
        let size = match label.0 {
            PadMode::Digits => pen,
            PadMode::Candidates => pencil,
        };
        if font.font_size != size {
            font.font_size = size;
        }
    }
}

#[derive(Component, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::plugins) enum NumberPadKey {
    Digit(u8),
    Erase,
    ToggleMode,
}

#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::plugins) enum PadMode {
    #[default]
    Digits,
    Candidates,
}

impl PadMode {
    pub(super) fn toggled(self) -> Self {
        match self {
            Self::Digits => Self::Candidates,
            Self::Candidates => Self::Digits,
        }
    }

    pub(in crate::plugins) fn edit(
        self,
        entries: &mut CellEntries,
        cell: Entity,
        value: CellValue,
    ) -> bool {
        match (value, self) {
            (None, _) => entries.clear(cell),
            (Some(digit), Self::Digits) => entries.place_digit(cell, digit),
            (Some(digit), Self::Candidates) => entries.toggle_candidate(cell, digit),
        }
    }
}

pub(super) fn spawn(commands: &mut Commands, parent: Entity) {
    let mut accessible = AccessKitNode::new(Role::Group);
    accessible.set_label(PAD_LABEL);
    let group = commands
        .spawn((
            ChildOf(parent),
            AccessibilityNode(accessible),
            Pickable::IGNORE,
            Node {
                width: percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(KEY_GAP),
                flex_shrink: 0.0,
                ..default()
            },
        ))
        .id();
    spawn_mode_selector(commands, group);
    let pad = commands
        .spawn((
            NumberPad,
            ChildOf(group),
            AccessibilityNode(AccessKitNode::new(Role::GenericContainer)),
            Pickable::IGNORE,
            Node {
                display: Display::Grid,
                width: px(COMPACT_WIDTH),
                max_width: percent(100.0),
                height: px(COMPACT_HEIGHT - MODE_ROW_HEIGHT),
                flex_shrink: 0.0,
                grid_template_columns: RepeatedGridTrack::flex(WIDE_COLUMNS, 1.0),
                grid_template_rows: RepeatedGridTrack::flex(WIDE_ROWS, 1.0),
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
        let erase = key == NumberPadKey::Erase;
        let node = if erase {
            Node {
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border_radius: BorderRadius::all(px(16.0)),
                ..default()
            }
        } else {
            Node {
                padding: UiRect::all(px(3.0)),
                ..candidate_grid_node()
            }
        };
        let mut button = commands.spawn((
            key,
            ChildOf(pad),
            ThemedButton,
            NumberPadButton::new(erase),
            InteractionDisabled,
            ThemedBackgroundColor,
            ThemedBorderColor,
            ThemedBorderRect,
            node,
        ));
        if !erase {
            button.insert(ThemedBorderRadius);
        }
        button.with_children(|parent| match key {
            NumberPadKey::Digit(digit) => {
                parent.spawn((
                    DigitLabel(PadMode::Candidates),
                    Text::new(digit.to_string()),
                    TextFont::from_font_size(MIN_CANDIDATE_FONT_SIZE),
                    LineHeight::RelativeToFont(CANDIDATE_LINE_HEIGHT),
                    ThemedFontWeight::Bold,
                    ThemedTextColor,
                    Pickable::IGNORE,
                    Visibility::Hidden,
                    candidate_slot(digit),
                ));
                parent.spawn((
                    DigitLabel(PadMode::Digits),
                    Text::new(digit.to_string()),
                    LineHeight::RelativeToFont(PEN_LINE_HEIGHT),
                    ThemedFontWeight::Bold,
                    ThemedTextColor,
                    Pickable::IGNORE,
                    Node {
                        grid_row: GridPlacement::start_span(1, 3),
                        grid_column: GridPlacement::start_span(1, 3),
                        align_self: AlignSelf::Center,
                        justify_self: JustifySelf::Center,
                        ..default()
                    },
                ));
            }
            NumberPadKey::Erase => {
                parent.spawn((
                    SvgIcon::new("icons/backspace.svg"),
                    Node {
                        height: percent(60.0),
                        aspect_ratio: Some(1.0),
                        ..default()
                    },
                ));
                parent.spawn(icon_label(ERASE_LABEL));
            }
            NumberPadKey::ToggleMode => unreachable!("the mode toggle sits above the keypad"),
        });
        #[cfg(not(target_family = "wasm"))]
        button.insert(clickable_node(Role::Button));
        #[cfg(all(target_family = "wasm", feature = "browser-test-ui"))]
        button.insert(match key {
            NumberPadKey::Digit(digit) => crate::plugins::test_ui::UiControl::NumberPadDigit(digit),
            NumberPadKey::Erase => crate::plugins::test_ui::UiControl::ErasePuzzleEntry,
            NumberPadKey::ToggleMode => unreachable!("the mode toggle sits above the keypad"),
        });
        button.observe(activate);
    }
}

fn spawn_mode_selector(commands: &mut Commands, parent: Entity) {
    let mut accessible = clickable_node(Role::Button).0;
    accessible.set_toggled(Toggled::False);
    accessible.set_description(MODE_DESCRIPTION);
    let mut toggle = commands.spawn((
        NumberPadKey::ToggleMode,
        ModeButton,
        ThemedButton,
        ChildOf(parent),
        AccessibilityNode(accessible),
        ThemedBackgroundColor,
        ThemedBorderColor,
        ThemedBorderRect,
        Node {
            width: px(84.0),
            height: px(MODE_HEIGHT),
            flex_shrink: 0.0,
            border_radius: BorderRadius::all(px(MODE_HEIGHT / 2.0)),
            ..default()
        },
    ));
    toggle.with_children(|parent| {
        for (mode, icon) in [
            (PadMode::Digits, "icons/pen.svg"),
            (PadMode::Candidates, "icons/pencil.svg"),
        ] {
            parent.spawn((
                ModeIcon(mode),
                Pickable::IGNORE,
                BackgroundColor::default(),
                Node {
                    width: percent(50.0),
                    height: percent(100.0),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    border_radius: BorderRadius::all(px(MODE_HEIGHT / 2.0)),
                    ..default()
                },
                children![(
                    SvgIcon::new(icon),
                    Node {
                        width: px(20.0),
                        height: px(20.0),
                        ..default()
                    }
                )],
            ));
        }
        parent.spawn(icon_label(MODE_LABEL));
    });
    #[cfg(all(target_family = "wasm", feature = "browser-test-ui"))]
    toggle.insert(crate::plugins::test_ui::UiControl::NumberPadMode);
    toggle.observe(activate);
}

fn clickable_node(role: Role) -> AccessibilityNode {
    #[allow(unused_mut)]
    let mut node = AccessKitNode::new(role);
    #[cfg(not(target_family = "wasm"))]
    node.add_action(accesskit::Action::Click);
    AccessibilityNode(node)
}

#[cfg(not(target_family = "wasm"))]
pub(super) fn activate_accessible_key(
    mut requests: MessageReader<bevy::a11y::ActionRequest>,
    keys: Query<(), (With<NumberPadKey>, Without<InteractionDisabled>)>,
    mut commands: Commands,
) {
    for request in requests.read() {
        if request.0.action == accesskit::Action::Click {
            if let Some(entity) = Entity::try_from_bits(request.0.target_node.0)
                .filter(|&entity| keys.contains(entity))
            {
                commands.trigger(Activate { entity });
            }
        }
    }
}

pub(super) fn sync_enabled(
    mut commands: Commands,
    focus: Res<InputFocus>,
    cells: Query<&PuzzleCellKind>,
    dialog: Option<Res<PuzzleInfoDialog>>,
    keys: Query<(Entity, &NumberPadKey, Has<InteractionDisabled>)>,
) {
    let editable =
        focus.get().and_then(|cell| cells.get(cell).ok()) == Some(&PuzzleCellKind::Editable);
    for (entity, key, disabled) in &keys {
        let enabled = dialog.is_none() && (editable || *key == NumberPadKey::ToggleMode);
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

pub(super) fn sync_mode(
    mode: Res<PadMode>,
    theme: Option<Res<Theme>>,
    mut toggles: Query<&mut AccessibilityNode, With<ModeButton>>,
    mut icons: Query<(&ModeIcon, &mut BackgroundColor)>,
    mut labels: Query<(&DigitLabel, &mut Visibility)>,
) {
    let pressed = if *mode == PadMode::Candidates {
        Toggled::True
    } else {
        Toggled::False
    };
    for mut accessible in &mut toggles {
        if accessible.toggled() != Some(pressed) {
            accessible.set_toggled(pressed);
        }
    }
    for (label, mut visibility) in &mut labels {
        let visible = if label.0 == *mode {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        visibility.set_if_neq(visible);
    }
    if let Some(theme) = &theme {
        for (icon, mut background) in &mut icons {
            let fill = if icon.0 == *mode {
                theme.puzzle_selection_background
            } else {
                Color::NONE
            };
            background.set_if_neq(BackgroundColor(fill));
        }
    }
}

fn activate(
    event: On<Activate>,
    mut keys: Query<(&NumberPadKey, Option<&mut NumberPadButton>)>,
    (focus, cells): (Res<InputFocus>, Query<&PuzzleCellKind>),
    dialog: Option<Res<PuzzleInfoDialog>>,
    time: Res<Time<Real>>,
    mut mode: ResMut<PadMode>,
    mut entries: CellEntries,
) {
    let (None, Ok((key, feedback))) = (dialog, keys.get_mut(event.entity)) else {
        return;
    };
    let value: CellValue = match *key {
        NumberPadKey::ToggleMode => {
            *mode = mode.toggled();
            return;
        }
        NumberPadKey::Digit(digit) => Some(digit),
        NumberPadKey::Erase => None,
    };
    if let Some(cell) = focus
        .get()
        .filter(|&cell| cells.get(cell) == Ok(&PuzzleCellKind::Editable))
    {
        mode.edit(&mut entries, cell, value);
        if let Some(mut feedback) = feedback {
            feedback.flash(&time);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::{
        common::bundles::puzzle_cell::{PuzzleCell, PuzzleCellValue},
        puzzles::classic::fit_classic_digits,
    };

    #[test]
    fn labels_follow_the_board_until_key_fit_or_legibility_limits() {
        let mut app = App::new();
        app.add_systems(Update, fit_classic_digits.pipe(fit_digits));
        let world = app.world_mut();
        let cell = world.spawn(PuzzleCell).id();
        let value = world.spawn(PuzzleCellValue).id();
        let key = world
            .spawn((NumberPadKey::Digit(1), ComputedNode::default()))
            .id();
        let pen = world
            .spawn((DigitLabel(PadMode::Digits), TextFont::default()))
            .id();
        let pencil = world
            .spawn((DigitLabel(PadMode::Candidates), TextFont::default()))
            .id();

        // Sizes are the logical content boxes, after padding and borders.
        for (cell_side, key_size, placed, pen_size, pencil_size) in [
            (68.0, Vec2::splat(62.0), 36.0, 36.0, 20.0),
            (34.0, Vec2::new(38.0, 34.0), 25.0, 25.0, 11.0),
            (22.0, Vec2::new(38.0, 34.0), 16.0, 16.0, 10.0),
            (5.0, Vec2::new(38.0, 34.0), 3.0, 12.0, 10.0),
            (68.0, Vec2::new(38.0, 34.0), 36.0, 28.0, 14.0),
            (68.0, Vec2::splat(62.0), 36.0, 36.0, 20.0),
        ] {
            let world = app.world_mut();
            world.get_mut::<ComputedNode>(cell).unwrap().size = Vec2::splat(cell_side);
            world.get_mut::<ComputedNode>(key).unwrap().size = key_size;
            app.update();

            for (entity, expected) in [(value, placed), (pen, pen_size), (pencil, pencil_size)] {
                let font = app.world().get::<TextFont>(entity).unwrap();
                assert_eq!(
                    font.font_size,
                    FontSize::Px(expected),
                    "cell {cell_side}, key {key_size}"
                );
            }
        }
    }
}
