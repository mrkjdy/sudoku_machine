use bevy::{
    camera::NormalizedRenderTarget,
    ecs::{message::MessageCursor, system::SystemParam},
    input::{
        keyboard::{Key, KeyboardInput},
        touch::TouchPhase,
        ButtonState, InputSystems,
    },
    input_focus::{process_recorded_focus_changes, FocusCause, InputFocus, InputFocusSystems},
    picking::{
        events::pointer_events,
        hover::{generate_hovermap, HoverMap},
        pointer::{PointerButton, PointerId, PointerInput},
        PickingSystems,
    },
    prelude::*,
    ui::InteractionDisabled,
    ui_widgets::{Activate, ImeSystems},
    window::{Ime, WindowEvent},
};

use super::{
    common::{
        bundles::{
            dropdown::DropdownNavigation,
            puzzle_cell::{PuzzleCell, PuzzleCellBoard, PuzzleCellPosition},
            text_input::{route_ime, TextInputKeyboard},
        },
        theme::{
            button::ActionButton,
            focus::{request_pointer_focus, EscapeNavigation},
        },
    },
    nav::{PauseButton, SeedButton},
    puzzles::ActiveGame,
    screens::ScreenState,
};

#[derive(Component, Clone, Default)]
pub(super) struct HomeMenu;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum MenuTarget {
    Home,
    Continue,
    Back,
    PuzzleType,
    Seed,
    Start,
}

impl MenuTarget {
    fn order_on(self, screen: &ScreenState) -> Option<usize> {
        match (screen, self) {
            (ScreenState::History | ScreenState::NewPuzzle, Self::Back) => Some(0),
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
                || primary_pointer_press(event).is_some()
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
    let screen_press = screen_press_boundary(world, &events, &mut pointer_cursor);
    if events.is_empty() || screen_transition_pending(world) {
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

    if let Some(index) = screen_press {
        // Start and Pause activate during picking. Apply preceding input while
        // its original controls still have focus, before the screen changes.
        let remaining = events.split_off(index);
        events = if route_window_events(world, events, &mut keys) {
            Vec::new()
        } else {
            remaining
        };
    }
    *world.resource_mut::<WindowInputBatch>() = WindowInputBatch { events, keys };
}

fn primary_pointer_press(event: &WindowEvent) -> Option<(PointerId, Entity)> {
    match event {
        WindowEvent::MouseButtonInput(input)
            if input.state.is_pressed() && input.button == MouseButton::Left =>
        {
            Some((PointerId::Mouse, input.window))
        }
        WindowEvent::TouchInput(input) if input.phase == TouchPhase::Started => {
            Some((PointerId::Touch(input.id), input.window))
        }
        _ => None,
    }
}

fn screen_press_boundary(
    world: &World,
    events: &[WindowEvent],
    pointer_cursor: &mut MessageCursor<PointerInput>,
) -> Option<usize> {
    let hovered = world.get_resource::<HoverMap>()?;
    let pointer_inputs = world.get_resource::<Messages<PointerInput>>()?;
    let screen_pointers: Vec<_> = pointer_cursor
        .read(pointer_inputs)
        .filter(|input| input.button_just_pressed(PointerButton::Primary))
        .filter_map(|input| {
            let NormalizedRenderTarget::Window(window) = input.location.target else {
                return None;
            };
            let hits = hovered.0.get(&input.pointer_id)?;
            hits.keys()
                .any(|entity| {
                    world.get::<MenuTarget>(*entity) == Some(&MenuTarget::Start)
                        || world.get::<PauseButton>(*entity).is_some()
                })
                .then_some((input.pointer_id, window.entity()))
        })
        .collect();
    if screen_pointers.is_empty() {
        return None;
    }
    // Synthetic picking input may have no matching window event. Treat the
    // standalone keyboard and IME messages as preceding that press.
    Some(
        events
            .iter()
            .position(|event| {
                primary_pointer_press(event).is_some_and(|press| screen_pointers.contains(&press))
            })
            .unwrap_or(events.len()),
    )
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
        route_window_events(world, events, &mut keys);
    }
}

fn route_window_events(
    world: &mut World,
    events: Vec<WindowEvent>,
    keys: &mut ButtonInput<KeyCode>,
) -> bool {
    for event in events
        .into_iter()
        .filter(|event| matches!(event, WindowEvent::KeyboardInput(_) | WindowEvent::Ime(_)))
    {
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
            _ => unreachable!("only keyboard and IME events are routed here"),
        };
        match event.state {
            ButtonState::Pressed => keys.press(event.key_code),
            ButtonState::Released => {
                keys.release(event.key_code);
                continue;
            }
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
    if current.is_some_and(|entity| controls.text.is_composing(entity)) {
        return false;
    }
    if let (Some(cell), Some(board)) = (
        current.filter(|entity| controls.game.cells.contains(*entity)),
        controls.game.board.as_deref_mut(),
    ) {
        board.last_focused_cell = Some(cell);
    }

    // Match Bevy's headless button keyboard behavior, using focus for this key.
    if !event.repeat && matches!(event.key_code, KeyCode::Enter | KeyCode::Space) {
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
    let next = match screen {
        Some(ScreenState::Game) => {
            controls
                .game
                .target(event, current, control_pressed || key.alt, key.shift)
        }
        Some(screen) if !event.repeat => {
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
        if let Some(cell) = current.or(last) {
            if controls.game.edit_cell(cell, &event.logical_key) && current.is_none() {
                focus.set(cell, FocusCause::Navigated);
            }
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

#[derive(SystemParam)]
struct GameNavigation<'w, 's> {
    pause: Option<Single<'w, 's, Entity, With<PauseButton>>>,
    seed: Option<Single<'w, 's, Entity, With<SeedButton>>>,
    cells: Query<'w, 's, (Entity, &'static PuzzleCellPosition), With<PuzzleCell>>,
    board: Option<ResMut<'w, PuzzleCellBoard>>,
    session: Option<ResMut<'w, ActiveGame>>,
}

impl GameNavigation<'_, '_> {
    fn edit_cell(&mut self, cell: Entity, key: &Key) -> bool {
        let value = match key {
            Key::Character(text) => {
                let mut chars = text.chars();
                match (chars.next().and_then(|ch| ch.to_digit(10)), chars.next()) {
                    (Some(digit), None) => Some(digit as u8),
                    _ => return false,
                }
            }
            Key::Backspace | Key::Delete => None,
            _ => return false,
        };
        let (Some(session), Ok((_, position))) =
            (self.session.as_deref_mut(), self.cells.get(cell))
        else {
            return false;
        };
        session.set_entry(position.row, position.col, value)
    }

    fn target(
        &self,
        event: &KeyboardInput,
        current: Option<Entity>,
        modified: bool,
        backward: bool,
    ) -> Option<Entity> {
        let pause = self.pause.as_deref().copied();
        let seed = self.seed.as_deref().copied();
        if !modified && !event.repeat {
            match event.key_code {
                KeyCode::KeyP => return pause,
                KeyCode::KeyC => return seed,
                KeyCode::Tab if cfg!(not(target_family = "wasm")) => {
                    return if current == pause || (backward && current != seed) {
                        seed.or(pause)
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
            return if event.repeat { None } else { pause.or(seed) };
        };
        if let Some((_, position)) = current
            .or(board.last_focused_cell)
            .and_then(|entity| self.cells.get(entity).ok())
        {
            if current.is_some() && position.row == 0 && row_delta == -1 {
                return seed.or(pause);
            }
            let row = position.row.checked_add_signed(row_delta)?;
            let col = position.col.checked_add_signed(col_delta)?;
            if row >= board.rows || col >= board.cols {
                return None;
            }
            return self.cells.iter().find_map(|(entity, candidate)| {
                (candidate.row == row && candidate.col == col).then_some(entity)
            });
        }
        if event.repeat {
            return None;
        }

        match event.key_code {
            KeyCode::ArrowLeft => pause,
            KeyCode::ArrowRight => seed,
            KeyCode::ArrowUp if current != pause && current != seed => seed.or(pause),
            KeyCode::ArrowDown => board
                .last_focused_cell
                .filter(|cell| self.cells.contains(*cell))
                .or_else(|| {
                    self.cells.iter().find_map(|(cell, position)| {
                        (position.row == 0 && position.col == 0).then_some(cell)
                    })
                }),
            _ => None,
        }
    }
}
