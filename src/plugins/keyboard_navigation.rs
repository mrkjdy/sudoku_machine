use bevy::{
    ecs::system::SystemParam,
    input::{keyboard::KeyboardInput, ButtonState, InputSystems},
    input_focus::{FocusCause, InputFocus, InputFocusSystems},
    prelude::*,
};

use super::{
    common::{
        bundles::{
            dropdown::DropdownNavigation,
            puzzle_cell::{PuzzleCell, PuzzleCellBoard, PuzzleCellPosition},
            text_input::typing_system,
        },
        theme::focus::{pointer_focus_system, EscapeHandled},
    },
    nav::{PauseButton, SeedButton},
    screens::ScreenState,
};

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum MenuTarget {
    Home(usize),
    Back,
    PuzzleType,
    Seed,
    Start,
}

impl MenuTarget {
    fn order_on(self, screen: &ScreenState) -> Option<usize> {
        match (screen, self) {
            (ScreenState::Home, Self::Home(order)) => Some(order),
            (ScreenState::History | ScreenState::NewPuzzle, Self::Back) => Some(0),
            (ScreenState::NewPuzzle, Self::PuzzleType) => Some(1),
            (ScreenState::NewPuzzle, Self::Seed) => Some(2),
            (ScreenState::NewPuzzle, Self::Start) => Some(3),
            _ => None,
        }
    }
}

pub(super) fn keyboard_navigation_plugin(app: &mut App) {
    app.add_message::<EscapeHandled>().add_systems(
        PreUpdate,
        navigate
            .after(InputSystems)
            .after(pointer_focus_system)
            .after(typing_system)
            .before(InputFocusSystems::Dispatch),
    );
}

fn navigate(
    mut keyboard: MessageReader<KeyboardInput>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    screen: Res<State<ScreenState>>,
    mut focus: ResMut<InputFocus>,
    menu: Query<(Entity, &MenuTarget)>,
    mut dropdown: DropdownNavigation,
    mut game: GameNavigation,
) {
    let modified = keys.as_ref().is_some_and(|keys| {
        keys.any_pressed([
            KeyCode::ControlLeft,
            KeyCode::ControlRight,
            KeyCode::SuperLeft,
            KeyCode::SuperRight,
            KeyCode::AltLeft,
            KeyCode::AltRight,
        ])
    });
    let backward = keys
        .as_ref()
        .is_some_and(|keys| keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]));
    let screen = screen.get();

    for event in keyboard
        .read()
        .filter(|event| event.state == ButtonState::Pressed)
    {
        if *screen == ScreenState::NewPuzzle && dropdown.handle(event, &mut focus) {
            continue;
        }

        let current = focus.get();
        let next = match screen {
            ScreenState::Game => game.target(event, current, modified, backward),
            _ if !event.repeat => menu_target(&menu, screen, event.key_code, current, backward),
            _ => None,
        };
        if let Some(next) = next.filter(|next| Some(*next) != current) {
            focus.set(next, FocusCause::Navigated);
        }
    }
}

fn menu_target(
    menu: &Query<(Entity, &MenuTarget)>,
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
    let mut targets: Vec<_> = menu
        .iter()
        .filter_map(|(entity, target)| Some((target.order_on(screen)?, entity, *target)))
        .collect();
    targets.sort_unstable_by_key(|(order, _, _)| *order);
    let last = targets.len().checked_sub(1)?;
    let index = match targets
        .iter()
        .position(|(_, entity, _)| Some(*entity) == current)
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
        None if *screen == ScreenState::Home && !tab && !previous => 1.min(last),
        None if *screen == ScreenState::NewPuzzle
            && (key == KeyCode::ArrowUp || (tab && !previous)) =>
        {
            targets
                .iter()
                .position(|(_, _, target)| *target == MenuTarget::Seed)
                .unwrap_or(0)
        }
        None if *screen == ScreenState::NewPuzzle => last,
        None => 0,
    };
    Some(targets[index].1)
}

#[derive(SystemParam)]
struct GameNavigation<'w, 's> {
    pause: Option<Single<'w, 's, Entity, With<PauseButton>>>,
    seed: Option<Single<'w, 's, Entity, With<SeedButton>>>,
    cells: Query<'w, 's, (Entity, &'static PuzzleCellPosition), With<PuzzleCell>>,
    board: Option<ResMut<'w, PuzzleCellBoard>>,
}

impl GameNavigation<'_, '_> {
    fn target(
        &mut self,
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
        let board = self.board.as_deref_mut()?;
        if let Some((cell, position)) = current
            .or(board.last_focused_cell)
            .and_then(|entity| self.cells.get(entity).ok())
        {
            board.last_focused_cell = Some(cell);
            if current.is_some() && position.row == 0 && row_delta == -1 {
                return seed.or(pause);
            }
            let row = position.row.checked_add_signed(row_delta)?;
            let col = position.col.checked_add_signed(col_delta)?;
            if row >= board.rows || col >= board.cols {
                return None;
            }
            let next = self.cells.iter().find_map(|(entity, candidate)| {
                (candidate.row == row && candidate.col == col).then_some(entity)
            });
            if next.is_some() {
                board.last_focused_cell = next;
            }
            return next;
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
