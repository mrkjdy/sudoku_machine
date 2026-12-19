use bevy::{
    camera::NormalizedRenderTarget,
    ecs::{message::MessageCursor, system::SystemParam},
    input::{
        keyboard::{Key, KeyboardInput},
        touch::TouchPhase,
        ButtonState, InputSystems,
    },
    input_focus::{
        process_recorded_focus_changes, AcquireFocus, FocusCause, InputFocus, InputFocusSystems,
    },
    picking::{
        events::pointer_events,
        hover::{generate_hovermap, HoverMap},
        pointer::{
            PointerAction, PointerButton, PointerId, PointerInput, PointerLocation, PointerMap,
        },
        Pickable, PickingSystems,
    },
    prelude::*,
    ui::{CalculatedClip, InteractionDisabled, UiGlobalTransform, UiStack},
    ui_widgets::{Activate, ImeSystems, ScrollIntoView},
    window::{Ime, WindowEvent},
};

use super::{
    common::{
        bundles::{
            dropdown::DropdownNavigation,
            puzzle_cell::{CellEntries, PuzzleCell, PuzzleCellBoard},
            text_input::{route_ime, TextInputKeyboard},
        },
        theme::{
            button::{ActionButton, KeyboardButtonPresses},
            focus::{request_pointer_focus, EscapeNavigation},
        },
    },
    nav::PauseButton,
    screens::{
        prepare_history_keyboard, NumberPadKey, PadMode, PuzzleInfoButton, PuzzleInfoDialog,
        ScreenState,
    },
};

#[derive(Component, Clone, Default)]
pub(super) struct HomeMenu;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum MenuTarget {
    Home,
    Continue,
    Back,
    HistorySearch,
    HistoryClearSearch,
    HistoryAction(usize),
    PuzzleType,
    Seed,
    Start,
}

impl MenuTarget {
    pub(super) fn order_on(self, screen: &ScreenState) -> Option<usize> {
        match (screen, self) {
            (ScreenState::History | ScreenState::NewPuzzle, Self::Back) => Some(0),
            (ScreenState::History, Self::HistorySearch) => Some(1),
            (ScreenState::History, Self::HistoryClearSearch) => Some(2),
            (ScreenState::History, Self::HistoryAction(index)) => Some(index + 3),
            (ScreenState::NewPuzzle, Self::PuzzleType) => Some(1),
            (ScreenState::NewPuzzle, Self::Seed) => Some(2),
            (ScreenState::NewPuzzle, Self::Start) => Some(3),
            _ => None,
        }
    }
}

pub(super) fn keyboard_navigation_plugin(app: &mut App) {
    if !app.is_plugin_added::<KeyboardNavigationPlugin>() {
        app.add_plugins(KeyboardNavigationPlugin);
    }
}

struct KeyboardNavigationPlugin;

impl Plugin for KeyboardNavigationPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<InputFocus>()
            .init_resource::<KeyboardButtonPresses>()
            .init_resource::<WindowInputBatch>()
            .add_message::<KeyboardInput>()
            .add_message::<Ime>()
            .add_message::<WindowEvent>()
            .add_message::<EscapeNavigation>()
            // The ordered router handles IME alongside keys, so each event is applied once.
            .configure_sets(PreUpdate, ImeSystems::HandleEvents.run_if(|| false))
            .add_systems(
                PreUpdate,
                (
                    prepare_window_input
                        .after(InputSystems)
                        .after(generate_hovermap)
                        .before(request_pointer_focus)
                        .before(pointer_events),
                    route_window_input
                        .after(prepare_window_input)
                        .after(PickingSystems::Last)
                        .before(InputFocusSystems::Dispatch),
                ),
            );
    }
}

const COPY_MODIFIERS: [KeyCode; 4] = [
    KeyCode::ControlLeft,
    KeyCode::ControlRight,
    KeyCode::SuperLeft,
    KeyCode::SuperRight,
];
const ALT_MODIFIERS: [KeyCode; 2] = [KeyCode::AltLeft, KeyCode::AltRight];
const SHIFT_MODIFIERS: [KeyCode; 2] = [KeyCode::ShiftLeft, KeyCode::ShiftRight];

#[derive(Resource, Default)]
struct WindowInputBatch {
    events: Vec<WindowEvent>,
    keys: ButtonInput<KeyCode>,
}

fn prepare_window_input(
    world: &mut World,
    mut window_cursor: Local<MessageCursor<WindowEvent>>,
    mut keyboard_cursor: Local<MessageCursor<KeyboardInput>>,
    mut ime_cursor: Local<MessageCursor<Ime>>,
    mut pointer_cursor: Local<MessageCursor<PointerInput>>,
) {
    let mut events: Vec<_> = window_cursor
        .read(world.resource::<Messages<WindowEvent>>())
        .filter(|event| {
            matches!(event, WindowEvent::KeyboardInput(_) | WindowEvent::Ime(_))
                || window_pointer_press(event).is_some()
        })
        .cloned()
        .collect();
    // Winit mirrors input into the typed channels. Read those channels only
    // when a caller supplies input directly, as in the headless tests.
    let keyboard_messages = world.resource::<Messages<KeyboardInput>>();
    if events
        .iter()
        .any(|event| matches!(event, WindowEvent::KeyboardInput(_)))
    {
        keyboard_cursor.clear(keyboard_messages);
    } else {
        events.extend(
            keyboard_cursor
                .read(keyboard_messages)
                .cloned()
                .map(WindowEvent::KeyboardInput),
        );
    }
    let ime_messages = world.resource::<Messages<Ime>>();
    if events
        .iter()
        .any(|event| matches!(event, WindowEvent::Ime(_)))
    {
        ime_cursor.clear(ime_messages);
    } else {
        events.splice(
            ..0,
            ime_cursor.read(ime_messages).cloned().map(WindowEvent::Ime),
        );
    }
    let presses: Vec<_> = world
        .get_resource::<Messages<PointerInput>>()
        .map(|messages| {
            pointer_cursor
                .read(messages)
                .filter(|input| matches!(input.action, PointerAction::Press(_)))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    if (events.is_empty() && presses.is_empty()) || screen_transition_pending(world) {
        return;
    }

    // InputPlugin has already applied the full batch. Rewind modifier changes so
    // each event sees the modifiers held at that point in the batch.
    let mut keys = world
        .get_resource::<ButtonInput<KeyCode>>()
        .cloned()
        .unwrap_or_default();
    for event in events.iter().rev().filter_map(|event| match event {
        WindowEvent::KeyboardInput(key) if !key.repeat => Some(key),
        _ => None,
    }) {
        if COPY_MODIFIERS.contains(&event.key_code)
            || ALT_MODIFIERS.contains(&event.key_code)
            || SHIFT_MODIFIERS.contains(&event.key_code)
        {
            match event.state {
                ButtonState::Pressed => keys.release(event.key_code),
                ButtonState::Released => keys.press(event.key_code),
            }
        }
    }

    if world.get_resource::<State<ScreenState>>().map(State::get) == Some(&ScreenState::Game) {
        let mut presses = game_pointer_presses(world, &presses);
        route_window_events(world, events, &mut keys, &mut presses);
        return;
    }

    if let Some(index) = start_press_boundary(world, &events, &presses) {
        // Start activates during picking. Apply preceding input before the seed is submitted.
        let remaining = events.split_off(index);
        events = if route_window_events(world, events, &mut keys, &mut Vec::new()) {
            Vec::new()
        } else {
            remaining
        };
    }
    *world.resource_mut::<WindowInputBatch>() = WindowInputBatch { events, keys };
}

type PointerPressKey = (PointerId, Entity, PointerButton);

fn window_pointer_press(event: &WindowEvent) -> Option<PointerPressKey> {
    match event {
        WindowEvent::MouseButtonInput(input) if input.state.is_pressed() => {
            let button = match input.button {
                MouseButton::Left => PointerButton::Primary,
                MouseButton::Right => PointerButton::Secondary,
                MouseButton::Middle => PointerButton::Middle,
                _ => return None,
            };
            Some((PointerId::Mouse, input.window, button))
        }
        WindowEvent::TouchInput(input) if input.phase == TouchPhase::Started => Some((
            PointerId::Touch(input.id),
            input.window,
            PointerButton::Primary,
        )),
        _ => None,
    }
}

fn start_press_boundary(
    world: &World,
    events: &[WindowEvent],
    presses: &[PointerInput],
) -> Option<usize> {
    let hovered = world.get_resource::<HoverMap>()?;
    let start_pointers: Vec<_> = presses
        .iter()
        .filter(|input| input.button_just_pressed(PointerButton::Primary))
        .filter_map(|input| {
            let NormalizedRenderTarget::Window(window) = input.location.target else {
                return None;
            };
            let hits = hovered.0.get(&input.pointer_id)?;
            hits.keys()
                .any(|entity| world.get::<MenuTarget>(*entity) == Some(&MenuTarget::Start))
                .then_some((input.pointer_id, window.entity(), PointerButton::Primary))
        })
        .collect();
    if start_pointers.is_empty() {
        return None;
    }
    // Synthetic picking input may have no matching window event. Treat the
    // standalone keyboard and IME messages as preceding that press.
    Some(
        events
            .iter()
            .position(|event| {
                window_pointer_press(event).is_some_and(|press| start_pointers.contains(&press))
            })
            .unwrap_or(events.len()),
    )
}

struct GamePointerPress {
    key: PointerPressKey,
    target: Entity,
}

fn game_pointer_presses(world: &World, presses: &[PointerInput]) -> Vec<GamePointerPress> {
    presses
        .iter()
        .filter_map(|input| {
            let (PointerAction::Press(button), NormalizedRenderTarget::Window(window)) =
                (&input.action, &input.location.target)
            else {
                return None;
            };
            let window = window.entity();
            let latest = world
                .get_resource::<PointerMap>()
                .and_then(|pointers| pointers.get_entity(input.pointer_id))
                .and_then(|entity| world.get::<PointerLocation>(entity))
                .and_then(PointerLocation::location);
            let hit = if latest.is_none_or(|location| location == &input.location) {
                world
                    .get_resource::<HoverMap>()
                    .and_then(|hovered| hovered.get(&input.pointer_id))
                    .and_then(|hits| {
                        hits.iter()
                            .filter(|(entity, _)| **entity != window)
                            .min_by(|(_, a), (_, b)| a.depth.total_cmp(&b.depth))
                            .map(|(entity, _)| *entity)
                    })
            } else {
                // Bevy's hover map describes the latest position, not every press in the frame.
                game_ui_hit(world, window, input.location.position)
            };
            Some(GamePointerPress {
                key: (input.pointer_id, window, *button),
                target: hit.unwrap_or(window),
            })
        })
        .collect()
}

fn game_ui_hit(world: &World, window: Entity, position: Vec2) -> Option<Entity> {
    // The Game UI is laid out in physical pixels in the full-window camera.
    let position = position * world.get::<Window>(window)?.scale_factor();
    let stack = world.get_resource::<UiStack>()?;
    for &entity in stack.uinodes.iter().rev() {
        let Some(node) = world.get::<ComputedNode>(entity) else {
            continue;
        };
        let Some(transform) = world.get::<UiGlobalTransform>(entity) else {
            continue;
        };
        if !world
            .get::<InheritedVisibility>(entity)
            .is_some_and(|visible| visible.get())
            || node.is_empty()
            || !node.contains_point(*transform, position)
            || world
                .get::<CalculatedClip>(entity)
                .is_some_and(|clip| !clip.contains_point(position))
        {
            continue;
        }
        let pickable = world.get::<Pickable>(entity).copied().unwrap_or_default();
        if pickable.is_hoverable {
            return Some(entity);
        }
        if pickable.should_block_lower {
            break;
        }
    }
    None
}

fn route_game_pointer_press(world: &mut World, press: GamePointerPress) {
    let (pointer, window, button) = press.key;
    let target = press.target;
    if world
        .get_resource::<PuzzleInfoDialog>()
        .is_some_and(|dialog| {
            button != PointerButton::Primary || (target != dialog.close && target != dialog.copy)
        })
    {
        return;
    }
    // Check the selected cell in the observer, after any earlier press in this batch.
    if world.get::<NumberPadKey>(target).is_some() {
        if button == PointerButton::Primary {
            world.trigger(Activate { entity: target });
            world.flush();
        }
        return;
    }
    if world.get::<InteractionDisabled>(target).is_some() {
        return;
    }
    if button == PointerButton::Primary {
        let selected = world.resource::<InputFocus>().get();
        if let Some(cell) = selected.filter(|cell| world.get::<PuzzleCell>(*cell).is_some()) {
            if let Some(mut board) = world.get_resource_mut::<PuzzleCellBoard>() {
                board.last_focused_cell = Some(cell);
            }
        }
        world.trigger(AcquireFocus {
            focused_entity: target,
            window,
        });
        // Browser dialog buttons wait for the click so a touch can finish before focus moves.
        let browser_activates =
            cfg!(target_family = "wasm") && world.contains_resource::<PuzzleInfoDialog>();
        if world.get::<ActionButton>(target).is_some()
            && !browser_activates
            && world.get::<InteractionDisabled>(target).is_none()
        {
            world.trigger(Activate { entity: target });
        }
        world.flush();
    } else if pointer == PointerId::Mouse
        && (world.resource::<InputFocus>().get() != Some(target)
            || world.get::<ActionButton>(target).is_none())
    {
        world.trigger(AcquireFocus {
            focused_entity: window,
            window,
        });
        world.flush();
    }
}

fn screen_transition_pending(world: &World) -> bool {
    world
        .get_resource::<NextState<ScreenState>>()
        .is_some_and(|state| !matches!(state, NextState::Unchanged))
}

fn route_window_input(world: &mut World) {
    let WindowInputBatch { events, mut keys } =
        std::mem::take(&mut *world.resource_mut::<WindowInputBatch>());
    if !screen_transition_pending(world) {
        route_window_events(world, events, &mut keys, &mut Vec::new());
    }
}

fn route_window_events(
    world: &mut World,
    events: Vec<WindowEvent>,
    keys: &mut ButtonInput<KeyCode>,
    presses: &mut Vec<GamePointerPress>,
) -> bool {
    let in_history =
        world.get_resource::<State<ScreenState>>().map(State::get) == Some(&ScreenState::History);
    // Direct picking input has no window event to order against. Handle those presses first.
    for press in presses.extract_if(.., |press| {
        !events
            .iter()
            .any(|event| window_pointer_press(event) == Some(press.key))
    }) {
        route_game_pointer_press(world, press);
        if screen_transition_pending(world) {
            return true;
        }
    }
    for event in events {
        // Deliver focus cleanup before the next event can edit or select text.
        world
            .run_system_cached(process_recorded_focus_changes)
            .expect("focus changes have valid system parameters");
        let event = match event {
            WindowEvent::Ime(ime) => {
                world
                    .run_system_cached_with(route_ime, ime)
                    .expect("IME controls have valid system parameters");
                continue;
            }
            WindowEvent::KeyboardInput(key) => key,
            _ => {
                if let Some(index) = window_pointer_press(&event)
                    .and_then(|key| presses.iter().position(|press| press.key == key))
                {
                    route_game_pointer_press(world, presses.remove(index));
                    if screen_transition_pending(world) {
                        return true;
                    }
                }
                continue;
            }
        };
        match event.state {
            ButtonState::Pressed => keys.press(event.key_code),
            ButtonState::Released => {
                keys.release(event.key_code);
                continue;
            }
        }
        if in_history
            && (matches!(
                event.key_code,
                KeyCode::ArrowUp
                    | KeyCode::ArrowDown
                    | KeyCode::Tab
                    | KeyCode::Enter
                    | KeyCode::NumpadEnter
            ) || event.key_code == KeyCode::Space
                && world
                    .resource::<InputFocus>()
                    .get()
                    .is_some_and(|entity| world.get::<ActionButton>(entity).is_some()))
            && !prepare_history_keyboard(world)
        {
            // A browser paste can still be pending. Avoid acting on stale results.
            continue;
        }
        // Running the handler separately applies its queued activation before
        // the next key can change focus or a control's state.
        let key = OrderedKey {
            event,
            copy_modifier: keys.any_pressed(COPY_MODIFIERS),
            alt: keys.any_pressed(ALT_MODIFIERS),
            shift: keys.any_pressed(SHIFT_MODIFIERS),
        };
        let navigating_back = world
            .run_system_cached_with(route_key, key)
            .expect("keyboard controls have valid system parameters");
        if navigating_back || screen_transition_pending(world) {
            return true;
        }
    }
    false
}

#[derive(SystemParam)]
struct KeyboardControls<'w, 's> {
    home_menu: Query<'w, 's, &'static Children, With<HomeMenu>>,
    menu: Query<'w, 's, (Entity, &'static MenuTarget), Without<InteractionDisabled>>,
    dropdown: DropdownNavigation<'w, 's>,
    game: GameNavigation<'w, 's>,
    puzzle_info: Option<Res<'w, PuzzleInfoDialog>>,
    text: TextInputKeyboard<'w, 's>,
    buttons: Query<'w, 's, (), (With<ActionButton>, Without<InteractionDisabled>)>,
    windows: Query<'w, 's, (), With<Window>>,
}

struct OrderedKey {
    event: KeyboardInput,
    copy_modifier: bool,
    alt: bool,
    shift: bool,
}

fn route_key(
    In(key): In<OrderedKey>,
    screen: Option<Res<State<ScreenState>>>,
    mut focus: ResMut<InputFocus>,
    mut controls: KeyboardControls,
    mut commands: Commands,
    mut escape: MessageWriter<EscapeNavigation>,
) -> bool {
    let screen = screen.as_deref().map(State::get);
    let event = &key.event;
    let current = focus.get();
    if let Some(dialog) = controls.puzzle_info.as_deref() {
        if !event.repeat {
            match event.key_code {
                KeyCode::Escape => commands.trigger(Activate {
                    entity: dialog.close,
                }),
                KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                    if let Some(entity) =
                        current.filter(|entity| *entity == dialog.close || *entity == dialog.copy)
                    {
                        commands.trigger(Activate { entity });
                    }
                }
                _ => {
                    let navigate =
                        matches!(
                            event.key_code,
                            KeyCode::ArrowUp
                                | KeyCode::ArrowDown
                                | KeyCode::ArrowLeft
                                | KeyCode::ArrowRight
                        ) || (event.key_code == KeyCode::Tab && !key.copy_modifier && !key.alt);
                    if navigate {
                        let next = if current == Some(dialog.close) {
                            dialog.copy
                        } else {
                            dialog.close
                        };
                        focus.set(next, FocusCause::Navigated);
                        commands.trigger(ScrollIntoView { entity: next });
                    }
                }
            }
        }
        return false;
    }
    if current.is_some_and(|entity| controls.text.is_composing(entity)) {
        return false;
    }
    if let (Some(cell), Some(board)) = (
        current.filter(|entity| controls.game.entries.cells.contains(*entity)),
        controls.game.board.as_deref_mut(),
    ) {
        board.last_focused_cell = Some(cell);
    }

    // Match Bevy's headless button keyboard behavior, using focus for this key.
    if !event.repeat
        && matches!(
            event.key_code,
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space
        )
    {
        if let Some(entity) = current.filter(|entity| controls.buttons.contains(*entity)) {
            commands.trigger(Activate { entity });
            return false;
        }
    }
    if (screen.is_none() || screen == Some(&ScreenState::NewPuzzle))
        && controls.dropdown.handle(event, &mut focus)
    {
        return false;
    }

    if event.key_code == KeyCode::Escape {
        if event.repeat {
            return false;
        }
        if focus
            .get()
            .is_some_and(|entity| !controls.windows.contains(entity))
        {
            focus.clear();
        } else {
            escape.write_default();
            return true;
        }
        return false;
    }

    let current = focus.get();
    let control_pressed = key.copy_modifier;
    if screen == Some(&ScreenState::Game)
        && event.key_code == KeyCode::Space
        && !control_pressed
        && !key.alt
        && !key.shift
    {
        if !event.repeat {
            if let Some(toggle) = controls.game.pad_button(NumberPadKey::ToggleMode) {
                controls.game.keyboard_buttons.press(event.key_code, toggle);
                commands.trigger(Activate { entity: toggle });
            }
        }
        return false;
    }
    let next = match screen {
        Some(ScreenState::Game) => {
            controls
                .game
                .target(event, current, control_pressed || key.alt, key.shift)
        }
        Some(screen)
            if !event.repeat
                || (*screen == ScreenState::History
                    && matches!(event.key_code, KeyCode::ArrowUp | KeyCode::ArrowDown)) =>
        {
            menu_target(&controls, screen, event.key_code, current, key.shift)
        }
        _ => None,
    };
    if let Some(next) = next {
        if Some(next) != current {
            focus.set(next, FocusCause::Navigated);
        }
        return false;
    }

    if screen == Some(&ScreenState::Game) && !control_pressed {
        let last = controls
            .game
            .board
            .as_deref()
            .and_then(|board| board.last_focused_cell);
        if let Some(cell) = controls
            .game
            .edit_cell(current, last, event)
            .filter(|_| current.is_none())
        {
            focus.set(cell, FocusCause::Navigated);
        }
    }
    if let Some(entity) = current {
        controls
            .text
            .handle(entity, event, control_pressed, key.alt, key.shift);
    }
    false
}

fn menu_target(
    controls: &KeyboardControls,
    screen: &ScreenState,
    key: KeyCode,
    current: Option<Entity>,
    backward: bool,
) -> Option<Entity> {
    let (previous, tab) = match key {
        KeyCode::ArrowUp => (true, false),
        KeyCode::ArrowDown => (false, false),
        // The browser owns Tab so the canvas can release DOM focus.
        KeyCode::Tab if cfg!(not(target_family = "wasm")) => (backward, true),
        _ => return None,
    };
    let targets: Vec<_> = if *screen == ScreenState::Home {
        controls
            .home_menu
            .single()
            .ok()?
            .iter()
            .filter_map(|child| controls.menu.get(child).ok())
            .collect()
    } else {
        let mut targets: Vec<_> = controls
            .menu
            .iter()
            .filter(|(_, target)| target.order_on(screen).is_some())
            .collect();
        targets.sort_unstable_by_key(|(_, target)| target.order_on(screen));
        targets
    };
    if *screen == ScreenState::History && !tab {
        return history_arrow_target(targets.iter().map(|(entity, _)| *entity), current, previous);
    }
    let last = targets.len().checked_sub(1)?;
    let index = match targets
        .iter()
        .position(|(entity, _)| Some(*entity) == current)
    {
        Some(index) if tab || *screen == ScreenState::Home => {
            if previous {
                (index + last) % targets.len()
            } else {
                (index + 1) % targets.len()
            }
        }
        Some(index) if previous => index.saturating_sub(1),
        Some(index) => (index + 1).min(last),
        None if *screen == ScreenState::Home && tab && previous => last,
        None if *screen == ScreenState::Home && !tab && !previous => targets
            .iter()
            .position(|(_, target)| **target != MenuTarget::Continue)
            .unwrap_or(0),
        None if *screen == ScreenState::NewPuzzle
            && (key == KeyCode::ArrowUp || (tab && !previous)) =>
        {
            targets
                .iter()
                .position(|(_, target)| **target == MenuTarget::Seed)
                .unwrap_or(0)
        }
        None if *screen == ScreenState::NewPuzzle => last,
        None => 0,
    };
    Some(targets[index].0)
}

pub(super) fn history_arrow_target(
    mut controls: impl ExactSizeIterator<Item = Entity> + Clone,
    focused: Option<Entity>,
    previous: bool,
) -> Option<Entity> {
    let last = controls.len().checked_sub(1)?;
    let index = match controls.clone().position(|entity| Some(entity) == focused) {
        Some(index) if previous => index.saturating_sub(1),
        Some(index) => (index + 1).min(last),
        None => 0,
    };
    controls.nth(index)
}

#[derive(SystemParam)]
struct GameNavigation<'w, 's> {
    pause: Option<Single<'w, 's, Entity, With<PauseButton>>>,
    info: Option<Single<'w, 's, Entity, With<PuzzleInfoButton>>>,
    entries: CellEntries<'w, 's>,
    board: Option<ResMut<'w, PuzzleCellBoard>>,
    pad_mode: Option<Res<'w, PadMode>>,
    pad_keys: Query<'w, 's, (Entity, &'static NumberPadKey)>,
    keyboard_buttons: ResMut<'w, KeyboardButtonPresses>,
}

impl GameNavigation<'_, '_> {
    fn pad_button(&self, key: NumberPadKey) -> Option<Entity> {
        self.pad_keys
            .iter()
            .find_map(|(button, pad_key)| (*pad_key == key).then_some(button))
    }

    fn edit_cell(
        &mut self,
        current: Option<Entity>,
        last_cell: Option<Entity>,
        event: &KeyboardInput,
    ) -> Option<Entity> {
        let (key, value) = match &event.logical_key {
            Key::Character(text) => {
                let mut chars = text.chars();
                match (chars.next().and_then(|ch| ch.to_digit(10)), chars.next()) {
                    (Some(digit @ 1..=9), None) => {
                        (NumberPadKey::Digit(digit as u8), Some(digit as u8))
                    }
                    _ => return None,
                }
            }
            Key::Backspace | Key::Delete => (NumberPadKey::Erase, None),
            _ => return None,
        };
        if !event.repeat {
            if let Some(button) = self.pad_button(key) {
                self.keyboard_buttons.press(event.key_code, button);
            }
        }
        let mode = self.pad_mode.as_deref().copied().unwrap_or_default();
        if mode == PadMode::Candidates && event.repeat && value.is_some() {
            return None;
        }
        let cell = if value.is_some() {
            current.or(last_cell)
        } else {
            current
        };
        cell.filter(|&cell| mode.edit(&mut self.entries, cell, value))
    }

    fn target(
        &self,
        event: &KeyboardInput,
        current: Option<Entity>,
        modified: bool,
        backward: bool,
    ) -> Option<Entity> {
        let pause = self.pause.as_deref().copied();
        let info = self.info.as_deref().copied();
        if !modified && !event.repeat {
            match event.key_code {
                KeyCode::KeyP => return pause,
                KeyCode::KeyC => return info,
                KeyCode::Tab if cfg!(not(target_family = "wasm")) => {
                    return if current == pause || (backward && current != info) {
                        info.or(pause)
                    } else {
                        pause
                    };
                }
                _ => {}
            }
        }

        let (row_delta, col_delta) = match event.key_code {
            KeyCode::ArrowUp => (-1, 0),
            KeyCode::ArrowDown => (1, 0),
            KeyCode::ArrowLeft => (0, -1),
            KeyCode::ArrowRight => (0, 1),
            _ => return None,
        };
        let Some(board) = self.board.as_deref() else {
            return if event.repeat { None } else { pause.or(info) };
        };
        if let Some((_, position)) = current
            .or(board.last_focused_cell)
            .and_then(|entity| self.entries.cells.get(entity).ok())
        {
            if current.is_some() && position.row == 0 && row_delta == -1 {
                return info.or(pause);
            }
            let row = position.row.checked_add_signed(row_delta)?;
            let col = position.col.checked_add_signed(col_delta)?;
            if row >= board.rows || col >= board.cols {
                return None;
            }
            return self.entries.cells.iter().find_map(|(entity, candidate)| {
                (candidate.row == row && candidate.col == col).then_some(entity)
            });
        }
        if event.repeat {
            return None;
        }

        match event.key_code {
            KeyCode::ArrowLeft => pause,
            KeyCode::ArrowRight => info,
            KeyCode::ArrowUp if current != pause && current != info => info.or(pause),
            KeyCode::ArrowDown => board
                .last_focused_cell
                .filter(|cell| self.entries.cells.contains(*cell))
                .or_else(|| {
                    self.entries.cells.iter().find_map(|(cell, position)| {
                        (position.row == 0 && position.col == 0).then_some(cell)
                    })
                }),
            _ => None,
        }
    }
}
