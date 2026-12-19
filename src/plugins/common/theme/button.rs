use std::time::Duration;

use accesskit::{Node as AccessKitNode, Role};
use bevy::{
    a11y::{AccessibilityNode, AccessibilitySystems},
    ecs::entity::EntityHashSet,
    picking::{
        events::{PointerClick, PointerPress, PointerState},
        hover::{HoverMap, Hovered},
        pointer::{PointerButton, PointerId},
        Pickable,
    },
    platform::collections::HashMap,
    prelude::*,
    ui::InteractionDisabled,
    ui_widgets::Activate,
    window::{PrimaryWindow, WindowEvent},
};

use super::{focus::PointerFocusable, node::ThemedBackgroundColor, Theme};
use crate::plugins::{common::bundles::touch_scroll::TouchScrollArea, screens::ScreenState};

/// A pickable UI button with themed interaction colors and an accessible role.
#[derive(Component, Default)]
#[require(
    Node,
    Pickable,
    Hovered,
    AccessibilityNode(AccessKitNode::new(Role::Button))
)]
pub(in crate::plugins) struct ThemedButton;

#[derive(Component)]
pub(in crate::plugins) struct NumberPadButton {
    erase: bool,
    pressed_until: Duration,
}

impl NumberPadButton {
    pub(in crate::plugins) fn new(erase: bool) -> Self {
        Self {
            erase,
            pressed_until: Duration::ZERO,
        }
    }

    pub(in crate::plugins) fn flash(&mut self, time: &Time<Real>) {
        // A quick tap can start and end before the next rendered frame.
        self.pressed_until = time.elapsed() + Duration::from_millis(150);
    }
}

/// A control that activates on a primary pointer press or through keyboard navigation.
#[derive(Component, Default)]
#[require(ThemedButton, PointerFocusable)]
pub(in crate::plugins) struct ActionButton;

/// A button whose screen handles pointer activation on release.
#[derive(Component, Default)]
#[require(ActionButton)]
pub(in crate::plugins) struct ActivateOnRelease;

#[derive(Resource, Default)]
pub(in crate::plugins) struct KeyboardButtonPresses(HashMap<KeyCode, Entity>);

impl KeyboardButtonPresses {
    pub(in crate::plugins) fn press(&mut self, key: KeyCode, button: Entity) {
        self.0.insert(key, button);
    }

    pub(in crate::plugins) fn clear(&mut self) {
        self.0.clear();
    }
}

pub fn themed_button_plugin(app: &mut App) {
    app.init_resource::<KeyboardButtonPresses>()
        .add_message::<WindowEvent>()
        .add_observer(activate_on_primary_press)
        .add_observer(activate_on_touch_tap)
        .add_systems(Update, update_button_backgrounds)
        .add_systems(
            PostUpdate,
            sync_button_accessibility.before(AccessibilitySystems::Update),
        );
}

fn sync_button_accessibility(
    mut buttons: Query<
        (&Children, &mut AccessibilityNode, Has<InteractionDisabled>),
        With<ThemedButton>,
    >,
    text: Query<&Text>,
) {
    for (children, mut node, disabled) in &mut buttons {
        if disabled != node.is_disabled() {
            if disabled {
                node.set_disabled();
            } else {
                node.clear_disabled();
            }
        }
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
pub(in crate::plugins) fn update_button_backgrounds(
    (theme, time): (Res<Theme>, Option<Res<Time<Real>>>),
    (pointers, hover_map): (Option<Res<PointerState>>, Option<Res<HoverMap>>),
    (mut keyboard, keys): (
        ResMut<KeyboardButtonPresses>,
        Option<Res<ButtonInput<KeyCode>>>,
    ),
    window: Query<(Entity, &Window), With<PrimaryWindow>>,
    mut window_events: MessageReader<WindowEvent>,
    mut mouse_press_targets: Local<EntityHashSet>,
    mut buttons: Query<
        (
            Entity,
            &Hovered,
            &mut BackgroundColor,
            Has<InteractionDisabled>,
            Option<&NumberPadButton>,
        ),
        (With<ThemedButton>, With<ThemedBackgroundColor>),
    >,
) {
    let window = window.single().ok();
    let window_entity = window.map(|(entity, _)| entity);
    let mouse_in_window = window.is_some_and(|(_, window)| window.cursor_position().is_some());
    let hover_map = hover_map.as_deref();
    let mouse_hits = hover_map.and_then(|map| map.get(&PointerId::Mouse));
    // Keep only the latest mouse press targets for styling. Picking can retain an old
    // press if the cursor leaves the window and the release happens outside it.
    let mut mouse_press = None;
    let mut mouse_pressed_this_update = false;
    for event in window_events.read() {
        match event {
            WindowEvent::CursorLeft(left) if Some(left.window) == window_entity => {
                mouse_press = Some(false);
                mouse_pressed_this_update = false;
            }
            WindowEvent::MouseButtonInput(input)
                if Some(input.window) == window_entity && input.button == MouseButton::Left =>
            {
                let pressed = input.state.is_pressed();
                mouse_press = Some(pressed);
                mouse_pressed_this_update |= pressed;
            }
            _ => {}
        }
    }
    match (mouse_in_window, mouse_press) {
        (false, _) | (_, Some(false)) => mouse_press_targets.clear(),
        (true, Some(true)) => {
            mouse_press_targets.clear();
            if let Some(hits) = mouse_hits {
                mouse_press_targets.extend(hits.keys().copied());
            }
        }
        (true, None) => {}
    }

    // Picking clears the held state on release. A click completed in this update
    // still shows the pressed color for one frame, as legacy Interaction did.
    let quick_click_hits = mouse_hits
        .filter(|_| mouse_in_window && mouse_pressed_this_update && mouse_press == Some(false));
    // Bevy also releases physical keys when the window loses keyboard focus.
    keyboard
        .0
        .retain(|key, _| keys.as_ref().is_some_and(|keys| keys.pressed(*key)));
    for (entity, hovered, mut background, disabled, pad_button) in &mut buttons {
        if disabled {
            let color = if pad_button.is_some() {
                theme.number_pad_inactive_background
            } else {
                BackgroundColor(Color::NONE)
            };
            background.set_if_neq(color);
            continue;
        }
        // Only current hits can be pressed. PointerState can retain entries for old touches.
        let pressed = pad_button
            .zip(time.as_deref())
            .is_some_and(|(button, time)| time.elapsed() < button.pressed_until)
            || keyboard.0.values().any(|&button| button == entity)
            || quick_click_hits.is_some_and(|hits| hits.contains_key(&entity))
            || pointers
                .as_deref()
                .zip(hover_map)
                .is_some_and(|(pointers, hits)| {
                    hits.iter().any(|(&pointer, hits)| {
                        hits.contains_key(&entity)
                            && (pointer != PointerId::Mouse
                                || mouse_press_targets.contains(&entity))
                            && pointers
                                .get(pointer, PointerButton::Primary)
                                .is_some_and(|state| state.pressing.contains_key(&entity))
                    })
                });
        let color = if pressed {
            theme.button_pressed_background
        } else if hovered.get() && mouse_in_window {
            theme.button_hovered_background
        } else if pad_button.is_some_and(|button| button.erase) {
            theme.puzzle_given_background
        } else {
            theme.button_normal_background
        };
        background.set_if_neq(color);
    }
}

fn activate_on_primary_press(
    mut press: On<PointerPress>,
    buttons: Query<Has<InteractionDisabled>, (With<ActionButton>, Without<ActivateOnRelease>)>,
    parents: Query<&ChildOf>,
    touch_scroll_areas: Query<(), With<TouchScrollArea>>,
    screen: Option<Res<State<ScreenState>>>,
    mut commands: Commands,
) {
    let Ok(disabled) = buttons.get(press.entity) else {
        return;
    };
    press.propagate(false);
    // Picking maps both left mouse presses and touch starts to Primary.
    if press.button == PointerButton::Primary
        && !disabled
        && screen.as_deref().map(State::get) != Some(&ScreenState::Game)
        && !(matches!(press.pointer.id, PointerId::Touch(_))
            && parents
                .iter_ancestors(press.entity)
                .any(|entity| touch_scroll_areas.contains(entity)))
    {
        commands.trigger(Activate {
            entity: press.entity,
        });
    }
}

fn activate_on_touch_tap(
    mut click: On<PointerClick>,
    areas: Query<&TouchScrollArea>,
    buttons: Query<Has<InteractionDisabled>, (With<ActionButton>, Without<ActivateOnRelease>)>,
    mut commands: Commands,
) {
    if click.button != PointerButton::Primary || !matches!(click.pointer.id, PointerId::Touch(_)) {
        return;
    }
    let Ok(area) = areas.get(click.entity) else {
        return;
    };
    let target = click.original_event_target();
    let Ok(false) = buttons.get(target) else {
        return;
    };
    click.propagate(false);
    if !area.was_dragged(click.pointer.id) {
        commands.trigger(Activate { entity: target });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::{
        common::{
            svg::icon_label,
            theme::{focus::focus_plugin, node::themed_node_plugin},
        },
        keyboard_navigation::keyboard_navigation_plugin,
        nav::nav_button_bundle,
    };
    use bevy::{
        input::{
            keyboard::{Key, KeyboardInput},
            mouse::MouseButtonInput,
            touch::{TouchInput, TouchPhase},
            ButtonState, InputPlugin,
        },
        input_focus::{FocusCause, InputFocus, InputFocusPlugin},
        picking::{
            backend::{HitData, PointerHits},
            DefaultPickingPlugins,
        },
        window::CursorLeft,
    };

    #[derive(Resource, Default)]
    struct ActivationCount(usize);

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn button_colors_follow_primary_pointer_and_theme() {
        let light = Theme::light(default(), default());
        let dark = Theme::dark(default(), default());
        for (theme, next_theme) in [(&light, &dark), (&dark, &light)] {
            let mut app = App::new();
            app.add_plugins((
                MinimalPlugins,
                InputPlugin,
                DefaultPickingPlugins,
                themed_node_plugin,
                themed_button_plugin,
            ))
            .init_resource::<InputFocus>()
            .insert_resource(theme.clone());
            let world = app.world_mut();
            let window = world.spawn((Window::default(), PrimaryWindow)).id();
            let button = world.spawn((ThemedButton, ThemedBackgroundColor)).id();
            let normal = theme.button_normal_background;
            let hovered = theme.button_hovered_background;
            let pressed = theme.button_pressed_background;
            let assert_color = |app: &App, color| {
                assert_eq!(*app.world().get::<BackgroundColor>(button).unwrap(), color);
            };
            let queue_hit = |world: &mut World, pointer| {
                world.write_message(PointerHits::new(
                    pointer,
                    vec![(button, HitData::new(window, 0.0, None, None))],
                    0.0,
                ));
            };
            let queue_mouse_buttons = |world: &mut World, inputs: &[_]| {
                for &(button, state) in inputs {
                    world.write_message(WindowEvent::MouseButtonInput(MouseButtonInput {
                        button,
                        state,
                        window,
                    }));
                }
            };
            app.update();
            assert_color(&app, normal);

            let mouse_step = |app: &mut App, within_window: bool, hit, inputs: &[_], color| {
                let world = app.world_mut();
                world
                    .get_mut::<Window>(window)
                    .unwrap()
                    .set_cursor_position(within_window.then_some(Vec2::ONE));
                if !within_window {
                    world.write_message(WindowEvent::CursorLeft(CursorLeft { window }));
                }
                if hit {
                    queue_hit(world, PointerId::Mouse);
                }
                queue_mouse_buttons(world, inputs);
                app.update();
                assert_color(app, color);
            };
            let down = [(MouseButton::Left, ButtonState::Pressed)];
            let up = [(MouseButton::Left, ButtonState::Released)];
            let click = [down[0], up[0]];
            let right_down = [(MouseButton::Right, ButtonState::Pressed)];
            for (within_window, hit, input, color) in [
                (true, true, &[][..], hovered),
                (true, true, &right_down[..], hovered),
                (true, true, &click[..], pressed),
                (true, true, &[], hovered),
                (true, false, &click, normal),
                (true, true, &down, pressed),
                (true, true, &up, hovered),
                (true, true, &down, pressed),
                (true, false, &[], normal),
                (true, false, &up, normal),
                (true, true, &[], hovered),
                (true, true, &down, pressed),
                (false, true, &[], normal),
                (true, true, &[], hovered),
                (true, false, &down, normal),
                (true, true, &[], hovered),
                (true, true, &up, hovered),
                (true, true, &down, pressed),
                (true, true, &up, hovered),
            ] {
                mouse_step(&mut app, within_window, hit, input, color);
            }
            // A leave and re-entry can arrive in the same update.
            mouse_step(&mut app, true, true, &down, pressed);
            app.world_mut()
                .write_message(WindowEvent::CursorLeft(CursorLeft { window }));
            mouse_step(&mut app, true, true, &[], hovered);
            mouse_step(&mut app, true, true, &up, hovered);
            queue_mouse_buttons(app.world_mut(), &click);
            app.world_mut()
                .write_message(WindowEvent::CursorLeft(CursorLeft { window }));
            mouse_step(&mut app, true, true, &[], hovered);

            mouse_step(&mut app, true, false, &[], normal);
            for (phase, hit, color) in [
                (TouchPhase::Started, false, normal),
                (TouchPhase::Moved, true, normal),
                (TouchPhase::Ended, true, normal),
                (TouchPhase::Started, true, pressed),
                (TouchPhase::Ended, true, normal),
                (TouchPhase::Started, true, pressed),
                (TouchPhase::Canceled, true, normal),
            ] {
                let world = app.world_mut();
                if hit {
                    queue_hit(world, PointerId::Touch(1));
                }
                let touch = TouchInput {
                    phase,
                    position: if hit { Vec2::ONE } else { Vec2::ZERO },
                    window,
                    force: None,
                    id: 1,
                };
                world.write_message(touch);
                world.write_message(WindowEvent::TouchInput(touch));
                app.update();
                assert_color(&app, color);
                let world = app.world_mut();
                let active = world
                    .query::<&PointerId>()
                    .iter(world)
                    .filter(|&&pointer| pointer == PointerId::Touch(touch.id))
                    .count();
                assert_eq!(
                    active,
                    usize::from(matches!(phase, TouchPhase::Started | TouchPhase::Moved))
                );
            }

            mouse_step(&mut app, true, true, &[], hovered);
            app.insert_resource(next_theme.clone());
            mouse_step(
                &mut app,
                true,
                true,
                &[],
                next_theme.button_hovered_background,
            );
        }
    }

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
            (
                &[Right][..],
                Some((KeyCode::NumpadEnter, Key::Enter)),
                false,
                1,
            ),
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
        app.update();

        for (entity, label) in [(start, "Start"), (back, "Back"), (copy_seed, "Copy seed")] {
            let node = app.world().get::<AccessibilityNode>(entity).unwrap();
            assert_eq!(node.role(), Role::Button);
            assert_eq!(node.label(), Some(label));
        }
    }
}
