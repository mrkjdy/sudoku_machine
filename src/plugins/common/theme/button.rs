use bevy::{
    ecs::message::Messages,
    picking::{
        events::{Pointer, Press},
        pointer::PointerButton,
    },
    prelude::*,
};

use super::{node::ThemedBackgroundColor, Theme};
use crate::plugins::common::bundles::puzzle_cell::PuzzleCellKind;

pub fn themed_button_plugin(app: &mut App) {
    app.add_systems(Update, themed_button_interaction_system);
}

#[allow(clippy::type_complexity)]
fn themed_button_interaction_system(
    theme: Res<Theme>,
    mut themed_button_query: Query<
        (&mut BackgroundColor, &Interaction, Option<&PuzzleCellKind>),
        (
            Changed<Interaction>,
            (With<ThemedBackgroundColor>, With<Button>),
        ),
    >,
) {
    for (mut background_color, interaction, kind) in &mut themed_button_query {
        if kind.is_some_and(|k| matches!(k, PuzzleCellKind::Given)) {
            *background_color = theme.puzzle_given_background;
            continue;
        }
        *background_color = match *interaction {
            Interaction::None => theme.button_normal_background,
            Interaction::Hovered => theme.button_hovered_background,
            Interaction::Pressed => theme.button_pressed_background,
        };
    }
}

/// Bevy's widget also activates on secondary presses. Menu actions use the primary press.
pub(crate) fn is_non_primary_activation(
    entity: Entity,
    presses: Option<&Messages<Pointer<Press>>>,
) -> bool {
    // TODO: Filter the originating pointer press before emitting Activate so mixed-button
    // presses in one update can't suppress a valid primary activation.
    presses.is_some_and(|presses| {
        presses
            .iter_current_update_messages()
            .any(|press| press.entity == entity && press.button != PointerButton::Primary)
    })
}
