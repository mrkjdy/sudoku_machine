use bevy::{
    camera::NormalizedRenderTarget,
    ecs::message::MessageCursor,
    input_focus::{AcquireFocus, FocusCause, InputFocus},
    picking::{
        events::pointer_events,
        hover::{generate_hovermap, HoverMap},
        pointer::{PointerAction, PointerButton, PointerId, PointerInput},
    },
    prelude::*,
    ui::InteractionDisabled,
};

use super::button::ActionButton;
#[cfg(target_family = "wasm")]
use crate::plugins::common::bundles::text_input::browser::active_text_input;
use crate::plugins::screens::ScreenState;

/// A control that can receive focus from a primary pointer press.
#[derive(Component, Default)]
pub(in crate::plugins) struct PointerFocusable;

/// Escape was pressed with no focused control.
#[derive(Message, Default)]
pub struct EscapeNavigation;

#[derive(Component, Clone, Copy)]
pub struct FocusOutline {
    pub normal: Color,
    pub focused: Option<Color>,
}

impl FocusOutline {
    #[must_use]
    pub const fn transparent() -> Self {
        Self {
            normal: Color::NONE,
            focused: None,
        }
    }
}

impl Default for FocusOutline {
    fn default() -> Self {
        Self::transparent()
    }
}

pub fn focus_plugin(app: &mut App) {
    app.init_resource::<InputFocus>()
        .add_observer(acquire_pointer_focus)
        .add_observer(clear_despawned_focus)
        .add_systems(
            PreUpdate,
            request_pointer_focus
                .after(generate_hovermap)
                .before(pointer_events),
        );
}

pub(in crate::plugins) fn request_pointer_focus(
    inputs: Option<Res<Messages<PointerInput>>>,
    hover_map: Option<Res<HoverMap>>,
    screen: Option<Res<State<ScreenState>>>,
    mut input_cursor: Local<MessageCursor<PointerInput>>,
    mut commands: Commands,
) {
    let (Some(inputs), Some(hover_map)) = (inputs, hover_map) else {
        return;
    };
    if screen.as_deref().map(State::get) == Some(&ScreenState::Game) {
        // The ordered Game router has already applied these presses.
        input_cursor.clear(&inputs);
        return;
    }
    // Resolve focus before picking observers activate buttons. The dropdown can
    // then move focus to its selected item before the keyboard router runs.
    #[cfg(target_family = "wasm")]
    let browser_input_focused = web_sys::window()
        .and_then(|window| active_text_input(&window))
        .is_some();
    for input in input_cursor.read(&inputs) {
        let (PointerAction::Press(button), NormalizedRenderTarget::Window(window)) =
            (&input.action, &input.location.target)
        else {
            continue;
        };
        #[cfg(target_family = "wasm")]
        if browser_input_focused && matches!(input.pointer_id, PointerId::Touch(_)) {
            // A swipe starts with a press, but the browser may keep editing its input.
            continue;
        }
        let window = window.entity();
        let target = hover_map
            .get(&input.pointer_id)
            .and_then(|hits| {
                hits.iter()
                    .filter(|(entity, _)| **entity != window)
                    .min_by(|(_, a), (_, b)| a.depth.total_cmp(&b.depth))
            })
            .map_or(window, |(entity, _)| *entity);

        if *button == PointerButton::Primary {
            commands.trigger(AcquireFocus {
                focused_entity: target,
                window,
            });
        } else if input.pointer_id == PointerId::Mouse {
            commands.queue(move |world: &mut World| {
                // Use the focus after any earlier presses in this update. A
                // secondary press over the focused button leaves it usable by keyboard.
                if world.resource::<InputFocus>().get() != Some(target)
                    || world.get::<ActionButton>(target).is_none()
                {
                    world.trigger(AcquireFocus {
                        focused_entity: window,
                        window,
                    });
                }
            });
        }
    }
}

fn acquire_pointer_focus(
    mut request: On<AcquireFocus>,
    focusable: Query<(), (With<PointerFocusable>, Without<InteractionDisabled>)>,
    mut input_focus: ResMut<InputFocus>,
) {
    let target = request.focused_entity;
    if focusable.contains(target) {
        request.propagate(false);
        if input_focus.get() != Some(target) {
            input_focus.set(target, FocusCause::Pressed);
        }
    }
}

fn clear_despawned_focus(
    event: On<Despawn<PointerFocusable>>,
    mut input_focus: ResMut<InputFocus>,
) {
    if input_focus.get() == Some(event.entity) {
        input_focus.clear();
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;
    use bevy::{
        input::{mouse::MouseButtonInput, ButtonState},
        picking::backend::{HitData, PointerHits},
        window::WindowEvent,
    };

    pub(crate) fn queue_mouse_press(
        world: &mut World,
        window: Entity,
        hit: Option<Entity>,
        button: MouseButton,
    ) {
        if let Some(hit) = hit {
            world.write_message(PointerHits::new(
                PointerId::Mouse,
                vec![(hit, HitData::new(window, 0.0, None, None))],
                0.0,
            ));
        }
        // Winit writes the press to both channels. Only hit testing is simulated.
        let press = MouseButtonInput {
            button,
            state: ButtonState::Pressed,
            window,
        };
        world.write_message(press);
        world.write_message(WindowEvent::MouseButtonInput(press));
    }
}

#[cfg(test)]
mod tests {
    use super::{test_support::queue_mouse_press, *};
    use crate::plugins::common::bundles::{
        puzzle_cell::{puzzle_cell_bundle, PuzzleCellBundleOptions},
        text_input::TextInput,
    };
    use bevy::{
        input::{
            touch::{TouchInput, TouchPhase},
            InputPlugin,
        },
        input_focus::InputFocusPlugin,
        picking::{
            backend::{HitData, PointerHits},
            DefaultPickingPlugins,
        },
        window::{PrimaryWindow, WindowEvent},
    };

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn pointer_focus_uses_picked_controls_and_blurs_outside() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            InputPlugin,
            InputFocusPlugin,
            DefaultPickingPlugins,
            focus_plugin,
        ))
        .add_message::<WindowEvent>();
        let world = app.world_mut();
        let window = world.spawn((Window::default(), PrimaryWindow)).id();
        let button = world.spawn(ActionButton).id();
        let seed = world.spawn(TextInput).id();
        let given = world
            .spawn(puzzle_cell_bundle(PuzzleCellBundleOptions {
                given: true,
                label: "5".into(),
                ..default()
            }))
            .id();
        app.update();

        for (hit, button, expected_focus) in [
            (Some(button), MouseButton::Left, Some(button)),
            (Some(button), MouseButton::Right, Some(button)),
            (Some(seed), MouseButton::Right, None),
            (Some(given), MouseButton::Left, Some(given)),
            (None, MouseButton::Right, None),
        ] {
            let world = app.world_mut();
            world.resource_mut::<ButtonInput<MouseButton>>().reset_all();
            queue_mouse_press(world, window, hit, button);
            app.update();
            assert_eq!(app.world().resource::<InputFocus>().get(), expected_focus);
        }

        let world = app.world_mut();
        let touch = TouchInput {
            phase: TouchPhase::Started,
            position: Vec2::ZERO,
            window,
            force: None,
            id: 1,
        };
        world.write_message(PointerHits::new(
            PointerId::Touch(touch.id),
            vec![(seed, HitData::new(window, 0.0, None, None))],
            0.0,
        ));
        world.write_message(touch);
        world.write_message(WindowEvent::TouchInput(touch));
        app.update();
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(seed));

        app.world_mut().despawn(seed);
        assert_eq!(app.world().resource::<InputFocus>().get(), None);
    }
}
