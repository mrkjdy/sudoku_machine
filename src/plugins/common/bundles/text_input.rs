use bevy::{
    ecs::system::SystemParam,
    input::keyboard::{Key, KeyboardInput},
    input_focus::InputFocus,
    picking::Pickable,
    prelude::*,
    text::{
        load_font_assets_into_font_collection, EditableText, EditableTextFilter,
        EditableTextSystems, FontCx, LayoutCx, LineHeight, PreeditCursor, TextCursorStyle,
        TextEdit,
    },
    ui::{widget::update_editable_text_styles, UiSystems},
    ui_widgets::TextInput as WidgetTextInput,
    window::Ime,
};

use crate::plugins::common::{
    clipboard::{clipboard_plugin, ClipboardResource},
    theme::{
        focus::PointerFocusable,
        node::{ThemedBackgroundColor, ThemedBorderColor, ThemedBorderRadius, ThemedBorderRect},
        text::{ThemedFontWeight, ThemedTextColor},
    },
};

#[cfg(target_family = "wasm")]
pub(in crate::plugins) mod browser;

pub fn text_input_plugin(app: &mut App) {
    #[cfg(target_family = "wasm")]
    app.init_non_send::<Option<browser::KeyboardViewport>>()
        .add_systems(Last, browser::sync_keyboard_viewport);

    app.add_plugins((
        clipboard_plugin,
        crate::plugins::keyboard_navigation::keyboard_navigation_plugin,
    ))
    .add_systems(
        PostUpdate,
        (
            apply_ordered_copies
                .after(load_font_assets_into_font_collection)
                .after(update_editable_text_styles)
                .before(EditableTextSystems)
                .in_set(UiSystems::Content),
            (restore_blocked_edits, update_placeholder)
                .after(EditableTextSystems)
                .before(UiSystems::PostLayout),
        ),
    );
}

#[derive(Component)]
#[require(
    EditableText,
    WidgetTextInput,
    BlockedTextEdits,
    Node,
    PointerFocusable,
    ThemedBackgroundColor,
    ThemedBorderColor,
    ThemedBorderRadius,
    ThemedBorderRect
)]
pub struct TextInput;

/// Holds edits behind a pending paste while Bevy's own text-edit system runs.
#[derive(Component, Default)]
struct BlockedTextEdits(Vec<TextEdit>);

#[derive(Component)]
struct TextInputPlaceholder;

pub fn text_input_bundle(
    placeholder: &str,
    font_size: impl Into<FontSize>,
    node: Node,
) -> impl Bundle {
    let font_size = font_size.into();
    let placeholder_node = Node {
        position_type: PositionType::Absolute,
        left: node.padding.left,
        top: node.padding.top,
        ..default()
    };
    let font = TextFont {
        font_size,
        ..default()
    };
    (
        TextInput,
        EditableText {
            cursor_width: match font_size {
                FontSize::Px(size) => size.recip(),
                _ => 0.05,
            },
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
        LineHeight::RelativeToFont(1.0),
        TextLayout::no_wrap(),
        ThemedFontWeight::Regular,
        ThemedTextColor,
        children![(
            TextInputPlaceholder,
            Text::new(placeholder),
            placeholder_node,
            font,
            LineHeight::RelativeToFont(1.0),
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
    bevy_clipboard: ResMut<'w, Clipboard>,
    clipboard: Option<ResMut<'w, ClipboardResource>>,
}

impl TextInputEdits<'_> {
    /// Bevy normally applies these edits in PostUpdate. Actions such as Start and
    /// Copy need the value from all edits that preceded their key in this update.
    /// Returns false while a browser clipboard read is blocking those edits.
    pub(in crate::plugins) fn apply(&mut self, input: &mut EditableText) -> bool {
        while let Some(copy_index) = input
            .pending_edits
            .iter()
            .position(|edit| matches!(edit, TextEdit::Copy))
        {
            let mut later_edits = input.pending_edits.split_off(copy_index + 1);
            input.pending_edits.pop();
            self.apply_bevy_edits(input);
            if input.pending_paste.is_some() {
                input.pending_edits.push(TextEdit::Copy);
                input.pending_edits.append(&mut later_edits);
                return false;
            }
            if let Some(clipboard) = self.clipboard.as_deref_mut() {
                let text = input
                    .editor()
                    .selected_text()
                    .map_or_else(|| input.value().to_string(), String::from);
                clipboard.copy(text);
            }
            input.pending_edits = later_edits;
        }
        self.apply_bevy_edits(input);
        input.pending_paste.is_none()
    }

    fn apply_bevy_edits(&mut self, input: &mut EditableText) {
        input.apply_pending_edits(
            &mut self.fonts,
            &mut self.layout,
            &mut self.bevy_clipboard,
            single_line_character,
        );
    }
}

fn apply_ordered_copies(
    mut edits: TextInputEdits,
    mut inputs: Query<(&mut EditableText, &mut BlockedTextEdits)>,
) {
    for (mut input, mut blocked) in &mut inputs {
        // The app handles Copy so browser writes still participate in the pointer-up retry.
        if input.pending_edits.contains(&TextEdit::Copy) && !edits.apply(&mut input) {
            blocked.0 = std::mem::take(&mut input.pending_edits);
        }
    }
}

fn restore_blocked_edits(mut inputs: Query<(&mut EditableText, &mut BlockedTextEdits)>) {
    for (mut input, mut blocked) in &mut inputs {
        if !blocked.0.is_empty() {
            blocked.0.append(&mut input.pending_edits);
            input.pending_edits = std::mem::take(&mut blocked.0);
        }
    }
}

#[derive(SystemParam)]
pub(in crate::plugins) struct TextInputKeyboard<'w, 's> {
    inputs: Query<'w, 's, &'static mut EditableText, With<TextInput>>,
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
                if let Some(edits) = &mut self.edits {
                    input.queue_edit(TextEdit::Copy);
                    edits.apply(&mut input);
                }
                return;
            }
            Key::Paste => {
                #[cfg(not(target_family = "wasm"))]
                if let Some(text) = self
                    .edits
                    .as_mut()
                    .and_then(|edits| edits.clipboard.as_deref_mut())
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
