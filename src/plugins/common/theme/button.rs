use accesskit::{Node as AccessKitNode, Role};
use bevy::{
    a11y::{AccessibilityNode, AccessibilitySystems},
    picking::{events::PointerPress, pointer::PointerButton},
    prelude::*,
    ui::{FocusPolicy, InteractionDisabled},
    ui_widgets::Activate,
};

use super::{focus::PointerFocusable, node::ThemedBackgroundColor, Theme};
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

/// A control that activates on a primary pointer press or through keyboard navigation.
#[derive(Component, Default)]
#[require(ThemedButton, PointerFocusable)]
pub(in crate::plugins) struct ActionButton;

pub fn themed_button_plugin(app: &mut App) {
    app.add_observer(activate_on_primary_press)
        .add_systems(Update, themed_button_interaction_system)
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

fn activate_on_primary_press(
    mut press: On<PointerPress>,
    buttons: Query<Has<InteractionDisabled>, With<ActionButton>>,
    mut commands: Commands,
) {
    let Ok(disabled) = buttons.get(press.entity) else {
        return;
    };
    press.propagate(false);
    // Picking maps both left mouse presses and touch starts to Primary.
    if press.button == PointerButton::Primary && !disabled {
        commands.trigger(Activate {
            entity: press.entity,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::{
        common::{
            bundles::puzzle_cell::{puzzle_cell_bundle, PuzzleCellBundleOptions},
            svg::icon_label,
            theme::focus::focus_plugin,
        },
        keyboard_navigation::keyboard_navigation_plugin,
        nav::nav_button_bundle,
    };
    use bevy::{
        input::{
            keyboard::{Key, KeyboardInput},
            mouse::MouseButtonInput,
            ButtonState, InputPlugin,
        },
        input_focus::{FocusCause, InputFocus, InputFocusPlugin},
        picking::{
            backend::{HitData, PointerHits},
            pointer::PointerId,
            DefaultPickingPlugins,
        },
        window::{PrimaryWindow, WindowEvent},
    };

    #[derive(Resource, Default)]
    struct ActivationCount(usize);

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn button_activates_once_with_mixed_input_in_one_update() {
        use MouseButton::{Left, Middle, Right};

        let cases = [
            (&[Right][..], None, false, 0),
            (&[Middle][..], None, false, 0),
            (&[Left, Right][..], None, false, 1),
            (&[Right, Left][..], None, false, 1),
            (&[Right][..], Some((KeyCode::Enter, Key::Enter)), false, 1),
            (&[Right][..], Some((KeyCode::Space, Key::Space)), false, 1),
            (&[Left][..], None, true, 0),
        ];
        for (mouse_buttons, key, disabled, expected) in cases {
            let mut app = App::new();
            app.add_plugins((
                MinimalPlugins,
                InputPlugin,
                InputFocusPlugin,
                DefaultPickingPlugins,
                focus_plugin,
                keyboard_navigation_plugin,
                themed_button_plugin,
            ))
            .init_resource::<Theme>()
            .init_resource::<ActivationCount>();
            let world = app.world_mut();
            let window = world.spawn((Window::default(), PrimaryWindow)).id();
            let mut button = world.spawn(ActionButton);
            if disabled {
                button.insert(InteractionDisabled);
            }
            let button = button
                .observe(|_: On<Activate>, mut count: ResMut<ActivationCount>| count.0 += 1)
                .id();
            app.update();

            let world = app.world_mut();
            world
                .resource_mut::<InputFocus>()
                .set(button, FocusCause::Navigated);
            world.write_message(PointerHits::new(
                PointerId::Mouse,
                vec![(button, HitData::new(window, 0.0, None, None))],
                0.0,
            ));
            for &button in mouse_buttons {
                let press = MouseButtonInput {
                    button,
                    state: ButtonState::Pressed,
                    window,
                };
                world.write_message(press);
                world.write_message(WindowEvent::MouseButtonInput(press));
            }
            if let Some((key_code, logical_key)) = key.as_ref() {
                let press = KeyboardInput {
                    key_code: *key_code,
                    logical_key: logical_key.clone(),
                    state: ButtonState::Pressed,
                    text: None,
                    repeat: false,
                    window,
                };
                world.write_message(press.clone());
                world.write_message(WindowEvent::KeyboardInput(press));
            }
            app.update();

            assert_eq!(
                app.world().resource::<ActivationCount>().0,
                expected,
                "mouse buttons: {mouse_buttons:?}, key: {key:?}, disabled: {disabled}"
            );
        }
    }

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn themed_buttons_preserve_accessible_roles_and_labels() {
        let mut app = App::new();
        app.init_resource::<Theme>()
            .add_plugins(themed_button_plugin);
        let world = app.world_mut();
        let start = world
            .spawn((ActionButton, children![Text::new("Start")]))
            .id();
        let back = world
            .spawn(nav_button_bundle(default(), "icons/back.svg", "Back"))
            .id();
        let copy_seed = world
            .spawn((
                ActionButton,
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
