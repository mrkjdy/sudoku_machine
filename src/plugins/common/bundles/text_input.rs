use bevy::{
    ecs::system::SystemParam,
    input::keyboard::{Key, KeyboardInput},
    input_focus::InputFocus,
    picking::Pickable,
    prelude::*,
    text::{
        EditableText, EditableTextFilter, EditableTextSystems, FontCx, LayoutCx, LineHeight,
        PreeditCursor, TextCursorStyle, TextEdit,
    },
    ui::UiSystems,
    window::Ime,
};

use crate::plugins::common::{
    clipboard::{clipboard_plugin, ClipboardResource},
    theme::{
        node::{ThemedBackgroundColor, ThemedBorderColor, ThemedBorderRadius, ThemedBorderRect},
        text::{ThemedFontWeight, ThemedTextColor},
    },
};

pub fn text_input_plugin(app: &mut App) {
    app.add_plugins((
        clipboard_plugin,
        crate::plugins::keyboard_navigation::keyboard_navigation_plugin,
    ))
    .add_systems(
        PostUpdate,
        update_placeholder
            .after(EditableTextSystems)
            .before(UiSystems::Layout),
    );
}

#[derive(Component)]
#[require(
    EditableText,
    Node,
    Interaction,
    ThemedBackgroundColor,
    ThemedBorderColor,
    ThemedBorderRadius,
    ThemedBorderRect
)]
pub struct TextInput;

#[derive(Component)]
struct TextInputPlaceholder;

pub fn text_input_bundle(placeholder: &str, font_size: f32, node: Node) -> impl Bundle {
    let placeholder_node = Node {
        position_type: PositionType::Absolute,
        left: node.padding.left,
        top: node.padding.top,
        ..default()
    };
    let font = TextFont::from_font_size(font_size);
    (
        TextInput,
        EditableText {
            cursor_width: 1.0 / font_size,
            ..default()
        },
        EditableTextFilter::new(single_line_character),
        TextCursorStyle {
            unfocused_selection_color: Color::NONE,
            ..default()
        },
        Node {
            overflow: Overflow::clip(),
            ..node
        },
        font.clone(),
        LineHeight::Px(font_size),
        TextLayout::no_wrap(),
        ThemedFontWeight::Regular,
        ThemedTextColor,
        children![(
            TextInputPlaceholder,
            Text::new(placeholder),
            placeholder_node,
            font,
            LineHeight::Px(font_size),
            TextLayout::no_wrap(),
            ThemedFontWeight::Regular,
            ThemedTextColor,
            Pickable::IGNORE,
        )],
    )
}

fn update_placeholder(
    focus: Res<InputFocus>,
    inputs: Query<&EditableText, With<TextInput>>,
    mut placeholders: Query<(&ChildOf, &mut Visibility), With<TextInputPlaceholder>>,
) {
    for (parent, mut visibility) in &mut placeholders {
        let entity = parent.parent();
        let input = inputs.get(entity).unwrap();
        let show_placeholder = focus.get() != Some(entity) && input.value() == "";
        visibility.set_if_neq(if show_placeholder {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

fn single_line_character(character: char) -> bool {
    !matches!(
        character,
        '\n' | '\r' | '\u{000b}' | '\u{000c}' | '\u{0085}' | '\u{2028}' | '\u{2029}'
    )
}

pub(in crate::plugins) fn route_ime(
    In(event): In<Ime>,
    focus: Res<InputFocus>,
    mut inputs: Query<&mut EditableText, With<TextInput>>,
) {
    let Some(entity) = focus.get() else {
        return;
    };
    let Ok(mut input) = inputs.get_mut(entity) else {
        return;
    };
    input.queue_edit(match event {
        Ime::Preedit { value, cursor, .. } => TextEdit::ImeSetCompose {
            value: value.into(),
            cursor: cursor.map(|(anchor, focus)| PreeditCursor { anchor, focus }),
        },
        Ime::Commit { value, .. } => TextEdit::ImeCommit {
            value: value.into(),
        },
        Ime::Enabled { .. } | Ime::Disabled { .. } => TextEdit::clear_ime_compose(),
    });
}

#[derive(SystemParam)]
pub(in crate::plugins) struct TextInputEdits<'w> {
    fonts: ResMut<'w, FontCx>,
    layout: ResMut<'w, LayoutCx>,
    clipboard: ResMut<'w, Clipboard>,
}

impl TextInputEdits<'_> {
    /// Bevy normally applies these edits in PostUpdate. Actions such as Start and
    /// Copy need the value from all edits that preceded their key in this update.
    /// Returns false while a browser clipboard read is blocking those edits.
    pub(in crate::plugins) fn apply(&mut self, input: &mut EditableText) -> bool {
        input.apply_pending_edits(
            &mut self.fonts,
            &mut self.layout,
            &mut self.clipboard,
            single_line_character,
        );
        input.pending_paste.is_none()
    }
}

#[derive(SystemParam)]
pub(in crate::plugins) struct TextInputKeyboard<'w, 's> {
    inputs: Query<'w, 's, &'static mut EditableText, With<TextInput>>,
    clipboard: Option<ResMut<'w, ClipboardResource>>,
    edits: Option<TextInputEdits<'w>>,
}

impl TextInputKeyboard<'_, '_> {
    pub(in crate::plugins) fn is_composing(&self, entity: Entity) -> bool {
        let Ok(input) = self.inputs.get(entity) else {
            return false;
        };
        // A commit or preedit earlier in this batch may still be waiting to be applied.
        input
            .pending_edits
            .iter()
            .rev()
            .find_map(|edit| match edit {
                TextEdit::ImeSetCompose { value, .. } => Some(!value.is_empty()),
                TextEdit::ImeCommit { .. } => Some(false),
                _ => None,
            })
            .unwrap_or_else(|| input.is_composing())
    }

    pub(in crate::plugins) fn handle(
        &mut self,
        entity: Entity,
        event: &KeyboardInput,
        command: bool,
        alt: bool,
        shift: bool,
    ) {
        let Ok(mut input) = self.inputs.get_mut(entity) else {
            return;
        };

        // Route to Bevy's editor in the same key order as menu navigation.
        let key = match &event.logical_key {
            Key::Character(text) if command && text.eq_ignore_ascii_case("c") => &Key::Copy,
            Key::Character(text) if command && text.eq_ignore_ascii_case("v") => &Key::Paste,
            key => key,
        };
        let edit = match key {
            Key::Copy => {
                if let (Some(clipboard), Some(edits)) = (&mut self.clipboard, &mut self.edits) {
                    if !edits.apply(&mut input) {
                        return;
                    }
                    let text = input
                        .editor()
                        .selected_text()
                        .map_or_else(|| input.value().to_string(), String::from);
                    clipboard.copy(text);
                }
                return;
            }
            Key::Paste => {
                #[cfg(not(target_family = "wasm"))]
                if let Some(text) = self
                    .clipboard
                    .as_deref_mut()
                    .and_then(ClipboardResource::native_read_text)
                {
                    input.queue_edit(TextEdit::Insert(text.into()));
                }
                #[cfg(target_family = "wasm")]
                if ClipboardResource::wasm_clipboard_available() {
                    input.queue_edit(TextEdit::Paste);
                }
                return;
            }
            Key::Character(text) if command && text.eq_ignore_ascii_case("a") => {
                TextEdit::SelectAll
            }
            Key::Backspace if command => {
                input.queue_edit(TextEdit::SelectAll);
                TextEdit::Backspace
            }
            Key::Backspace => TextEdit::Backspace,
            Key::Delete => TextEdit::Delete,
            Key::ArrowLeft if command || alt => TextEdit::WordLeft(shift),
            Key::ArrowRight if command || alt => TextEdit::WordRight(shift),
            Key::ArrowLeft => TextEdit::Left(shift),
            Key::ArrowRight => TextEdit::Right(shift),
            Key::Home => TextEdit::TextStart(shift),
            Key::End => TextEdit::TextEnd(shift),
            Key::Character(_) | Key::Space | Key::Unidentified(_) if !command => {
                let text = event.text.clone().or_else(|| match key {
                    Key::Character(text) => Some(text.clone()),
                    Key::Space => Some(" ".into()),
                    _ => None,
                });
                let Some(text) = text else {
                    return;
                };
                TextEdit::Insert(text)
            }
            _ => return,
        };
        input.queue_edit(edit);
    }
}
