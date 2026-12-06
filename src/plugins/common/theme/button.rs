use accesskit::{Node as AccessKitNode, Role};
use bevy::{
    a11y::{AccessibilityNode, AccessibilitySystems},
    ecs::message::Messages,
    picking::{events::PointerPress, pointer::PointerButton},
    prelude::*,
    ui::FocusPolicy,
};

use super::{node::ThemedBackgroundColor, Theme};
use crate::plugins::common::bundles::puzzle_cell::PuzzleCellKind;
use crate::plugins::common::Interaction;

/// Preserves the legacy UI button's hit testing, interaction colors, and accessible role.
#[derive(Component, Default)]
#[require(
    Node,
    FocusPolicy::Block,
    // TODO(#218): Use Hovered and Pressed for button styling.
    Interaction,
    AccessibilityNode(AccessKitNode::new(Role::Button))
)]
pub(in crate::plugins) struct ThemedButton;

pub fn themed_button_plugin(app: &mut App) {
    app.add_systems(Update, themed_button_interaction_system)
        .add_systems(
            PostUpdate,
            sync_button_accessible_labels.before(AccessibilitySystems::Update),
        );
}

fn sync_button_accessible_labels(
    mut buttons: Query<(&Children, &mut AccessibilityNode), With<ThemedButton>>,
    text: Query<&Text>,
) {
    for (children, mut node) in &mut buttons {
        // The legacy button used the last text child. This gives the hidden
        // Copy Seed label precedence over the displayed seed.
        let label = children
            .iter()
            .rev()
            .find_map(|child| text.get(child).ok())
            .map(|text| text.0.as_str());
        if node.label() != label {
            match label {
                Some(label) => node.set_label(label),
                None => node.clear_label(),
            }
        }
    }
}

#[allow(clippy::type_complexity)]
fn themed_button_interaction_system(
    theme: Res<Theme>,
    mut themed_button_query: Query<
        (&mut BackgroundColor, &Interaction, Option<&PuzzleCellKind>),
        (
            Changed<Interaction>,
            (With<ThemedBackgroundColor>, With<ThemedButton>),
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
    presses: Option<&Messages<PointerPress>>,
) -> bool {
    // TODO(#219): Filter the originating pointer press before emitting Activate so mixed-button
    // presses in one update can't suppress a valid primary activation.
    presses.is_some_and(|presses| {
        presses
            .iter_current_update_messages()
            .any(|press| press.entity == entity && press.button != PointerButton::Primary)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::{
        common::{
            bundles::puzzle_cell::{puzzle_cell_bundle, PuzzleCellBundleOptions},
            svg::icon_label,
        },
        nav::nav_button_bundle,
    };
    use bevy::ui_widgets::Button as WidgetButton;

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn themed_buttons_preserve_accessible_roles_and_labels() {
        let mut app = App::new();
        app.init_resource::<Theme>()
            .add_plugins(themed_button_plugin);
        let world = app.world_mut();
        let start = world
            .spawn((ThemedButton, WidgetButton, children![Text::new("Start")]))
            .id();
        let back = world
            .spawn((
                WidgetButton,
                nav_button_bundle(default(), "icons/back.svg", "Back"),
            ))
            .id();
        let copy_seed = world
            .spawn((
                ThemedButton,
                WidgetButton,
                children![Text::new("example-seed"), icon_label("Copy seed")],
            ))
            .id();
        let cell = world
            .spawn(puzzle_cell_bundle(PuzzleCellBundleOptions {
                label: "5".into(),
                ..default()
            }))
            .id();

        app.update();

        for (entity, label) in [
            (start, "Start"),
            (back, "Back"),
            (copy_seed, "Copy seed"),
            (cell, "5"),
        ] {
            let node = app.world().get::<AccessibilityNode>(entity).unwrap();
            assert_eq!(node.role(), Role::Button);
            assert_eq!(node.label(), Some(label));
        }
    }
}
