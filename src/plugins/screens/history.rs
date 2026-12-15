use std::collections::HashSet;

use bevy::{
    input::touch::Touches,
    input_focus::{FocusCause, FocusGained, InputFocus, InputFocusSystems},
    picking::{
        events::{PointerClick, PointerDrag},
        pointer::{PointerButton, PointerId},
        Pickable,
    },
    prelude::*,
    text::LineBreak,
    ui::{InteractionDisabled, ScrollPosition},
    ui_widgets::{Activate, ScrollArea, ScrollIntoView},
};

use crate::{
    plugins::{
        common::scene::BundleScene,
        common::theme::{
            button::ActivateOnRelease,
            node::{
                ThemedBackgroundColor, ThemedBorderColor, ThemedBorderRadius, ThemedBorderRect,
            },
            text::{ThemedFontWeight, ThemedTextColor},
        },
        keyboard_navigation::MenuTarget,
        nav::{NAV_BUTTON_HEIGHT, NAV_BUTTON_INSET, NAV_BUTTON_WIDTH},
        puzzles::{ActiveGame, HistoryEntry, HistorySaves, PlaythroughPersistence},
    },
    puzzles::PlaythroughId,
};

use super::{ScreenState, MENU_CONTROL_MIN_HEIGHT};

const TOUCH_DRAG_THRESHOLD: f32 = 6.0;

pub(super) fn history_menu_plugin(app: &mut App) {
    app.add_systems(OnEnter(ScreenState::History), spawn_history)
        .add_systems(
            Update,
            (update_history, clear_finished_touches).run_if(in_state(ScreenState::History)),
        )
        .add_systems(
            PostUpdate,
            scroll_to_focused_row
                .after(InputFocusSystems::FocusChangeEvents)
                .run_if(in_state(ScreenState::History)),
        );
}

#[derive(Component, Clone, Default)]
struct HistoryStatus;

#[derive(Component, Default)]
struct HistoryList {
    rows: Vec<HistoryRowData>,
    dragged_touches: HashSet<u64>,
    reveal: Option<Entity>,
}

#[derive(PartialEq, Eq)]
struct HistoryRowData {
    entry: HistoryEntry,
    current: bool,
}

#[derive(Component, Clone, Copy)]
#[require(
    ActivateOnRelease,
    ThemedBackgroundColor,
    ThemedBorderColor,
    ThemedBorderRadius,
    ThemedBorderRect
)]
struct HistoryRow(PlaythroughId);

fn spawn_history(mut commands: Commands) {
    let list = BundleScene(HistoryList::default);
    #[cfg(any(
        all(target_family = "wasm", feature = "browser-test-ui"),
        all(not(target_family = "wasm"), feature = "native-test-ui"),
    ))]
    let list = {
        let control = crate::plugins::test_ui::UiControl::HistoryList;
        bsn! { @list control }
    };
    commands.spawn_scene(bsn! {
        ~{DespawnOnExit(ScreenState::History)}
        Node {
            width: percent(100.0),
            height: percent(100.0),
            align_items: AlignItems::Center,
            flex_direction: FlexDirection::Column,
            padding: UiRect::vertical(px(NAV_BUTTON_INSET)),
            row_gap: rem(0.65),
        }
        Children [
            Node {
                width: percent(100.0),
                min_height: px(NAV_BUTTON_HEIGHT),
                flex_shrink: 0.0,
                padding: UiRect::horizontal(px(NAV_BUTTON_INSET + NAV_BUTTON_WIDTH + 4.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
            }
            Children [
                Text("History")
                TextFont { font_size: FontSize::Rem(1.6) }
                TextLayout::justify(Justify::Center)
                ThemedFontWeight::Bold
                ThemedTextColor
            ]
            --
            HistoryStatus
            Text::default()
            TextLayout::new(Justify::Center, LineBreak::WordOrCharacter)
            ThemedFontWeight::Regular
            ThemedTextColor
            Node {
                display: Display::None,
                width: percent(92.0),
                max_width: rem(34.0),
                flex_shrink: 0.0,
            }
            --
            @list
            ScrollArea
            Pickable::default()
            Node {
                width: percent(92.0),
                max_width: rem(34.0),
                min_height: px(0.0),
                flex_basis: px(0.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Column,
                row_gap: rem(0.5),
                overflow: Overflow::scroll_y(),
            }
            on(drag_list)
        ]
    });
}

fn update_history(
    mut commands: Commands,
    list: Single<(Entity, &mut HistoryList)>,
    status: Single<(&mut Text, &mut Node), With<HistoryStatus>>,
    persistence: Option<Res<PlaythroughPersistence>>,
    active: Option<Res<ActiveGame>>,
) {
    let (entity, mut list) = list.into_inner();
    if !list.is_added()
        && !persistence.as_ref().is_some_and(|state| state.is_changed())
        && !active.as_ref().is_some_and(|game| game.is_changed())
    {
        return;
    }

    let saves = persistence.as_ref().map(|state| &state.history_saves);
    let loading = matches!(saves, Some(HistorySaves::Loading));
    let saved_entries = match saves {
        Some(HistorySaves::Ready(entries)) => entries.as_slice(),
        _ => &[],
    };
    let rows = if loading {
        Vec::new()
    } else {
        let active = active
            .as_deref()
            .filter(|game| game.definition().is_some())
            .map(|game| HistoryEntry::from(&game.0));
        history_rows(saved_entries, active)
    };
    let message = match persistence.as_deref() {
        Some(state) if state.switch_failed => {
            "Could not save the current puzzle. Try again or select Current to keep playing."
        }
        Some(state) if state.history_resume_failed => "Could not open that puzzle.",
        _ if loading => "Loading saved puzzles…",
        _ if matches!(saves, Some(HistorySaves::Unavailable)) => "Could not load saved puzzles.",
        _ if rows.is_empty() => "No saved puzzles yet.",
        _ => "",
    };
    let (mut text, mut node) = status.into_inner();
    if text.0 != message {
        text.0 = message.into();
        node.display = if message.is_empty() {
            Display::None
        } else {
            Display::Flex
        };
    }
    if list.rows != rows {
        commands.entity(entity).despawn_children();
        for (index, row) in rows.iter().enumerate() {
            commands
                .spawn_scene(history_row(index, row))
                .insert(ChildOf(entity));
        }
        list.rows = rows;
    }
}

fn history_rows(saved: &[HistoryEntry], active: Option<HistoryEntry>) -> Vec<HistoryRowData> {
    let current = active.or_else(|| saved.first().cloned());
    let current_id = current.as_ref().map(|entry| entry.id);
    current
        .into_iter()
        .map(|entry| HistoryRowData {
            entry,
            current: true,
        })
        .chain(
            saved
                .iter()
                .filter(|entry| Some(entry.id) != current_id)
                .cloned()
                .map(|entry| HistoryRowData {
                    entry,
                    current: false,
                }),
        )
        .collect()
}

fn history_row(index: usize, row: &HistoryRowData) -> impl Scene {
    let button = HistoryRow(row.entry.id);
    let target = MenuTarget::HistoryRow(index);
    let puzzle_type = row.entry.puzzle_type.title();
    let current = if row.current { " · Current" } else { "" };
    let label = format!("{puzzle_type}{current}\nSeed {}", row.entry.seed);
    let scene = bsn! {
        button
        target
        Node {
            width: percent(100.0),
            min_height: MENU_CONTROL_MIN_HEIGHT,
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            padding: UiRect::axes(rem(0.85), rem(0.55)),
        }
        on(click_row)
        on(activate_row)
        on(reveal_focused_row)
        Children [
            Text(label)
            TextFont { font_size: FontSize::Rem(1.0) }
            TextLayout::new(Justify::Left, LineBreak::WordOrCharacter)
            ThemedFontWeight::Regular
            ThemedTextColor
            ~{Pickable::IGNORE}
            Node { width: percent(100.0) }
        ]
    };

    #[cfg(any(
        all(target_family = "wasm", feature = "browser-test-ui"),
        all(not(target_family = "wasm"), feature = "native-test-ui"),
    ))]
    let scene = {
        let control = crate::plugins::test_ui::UiControl::HistoryRow(index);
        bsn! { @scene control }
    };

    scene
}

fn click_row(
    click: On<PointerClick>,
    rows: Query<(&ChildOf, Has<InteractionDisabled>), With<HistoryRow>>,
    lists: Query<&HistoryList>,
    mut commands: Commands,
) {
    let Ok((parent, false)) = rows.get(click.entity) else {
        return;
    };
    if click.button != PointerButton::Primary {
        return;
    }
    if let PointerId::Touch(id) = click.pointer.id {
        if lists
            .get(parent.parent())
            .is_ok_and(|list| list.dragged_touches.contains(&id))
        {
            return;
        }
    }
    commands.trigger(Activate {
        entity: click.entity,
    });
}

fn activate_row(
    activation: On<Activate>,
    rows: Query<&HistoryRow>,
    screen: Res<State<ScreenState>>,
    mut next: ResMut<NextState<ScreenState>>,
    persistence: Option<ResMut<PlaythroughPersistence>>,
    active: Option<Res<ActiveGame>>,
) {
    if *screen.get() != ScreenState::History || !matches!(*next, NextState::Unchanged) {
        return;
    }
    let Ok(row) = rows.get(activation.entity) else {
        return;
    };
    if let Some(mut persistence) = persistence {
        persistence.request_resume(row.0);
    } else if active.is_some_and(|game| game.playthrough_id() == row.0) {
        next.set(ScreenState::Game);
    }
}

fn drag_list(
    mut drag: On<PointerDrag>,
    mut lists: Query<(&mut HistoryList, &ComputedNode, &mut ScrollPosition)>,
) {
    let PointerId::Touch(id) = drag.pointer.id else {
        return;
    };
    let Ok((mut list, layout, mut scroll)) = lists.get_mut(drag.entity) else {
        return;
    };
    if drag.button != PointerButton::Primary {
        return;
    }
    drag.propagate(false);
    let delta = if list.dragged_touches.contains(&id) {
        drag.delta.y
    } else if drag.distance.length_squared() >= TOUCH_DRAG_THRESHOLD.powi(2) {
        list.dragged_touches.insert(id);
        drag.distance.y
    } else {
        return;
    };
    let max = (layout.content_size().y - layout.size().y) * layout.inverse_scale_factor();
    scroll.y = (scroll.y - delta).clamp(0.0, max.max(0.0));
}

fn reveal_focused_row(
    focus: On<FocusGained>,
    parents: Query<&ChildOf, With<HistoryRow>>,
    mut lists: Query<&mut HistoryList>,
) {
    if focus.cause != FocusCause::Navigated {
        return;
    }
    if let Ok(parent) = parents.get(focus.entity) {
        if let Ok(mut list) = lists.get_mut(parent.parent()) {
            list.reveal = Some(focus.entity);
        }
    }
}

fn clear_finished_touches(list: Single<&mut HistoryList>, touches: Option<Res<Touches>>) {
    let mut list = list.into_inner();
    if !list.dragged_touches.is_empty() {
        if let Some(touches) = touches {
            list.dragged_touches
                .retain(|&id| touches.get_pressed(id).is_some());
        }
    }
}

fn scroll_to_focused_row(
    list: Single<&mut HistoryList>,
    focus: Res<InputFocus>,
    mut commands: Commands,
) {
    let mut list = list.into_inner();
    if list.reveal.is_some() {
        if let Some(entity) = list
            .reveal
            .take()
            .filter(|&entity| focus.get() == Some(entity))
        {
            commands.trigger(ScrollIntoView { entity });
        }
    }
}

#[cfg(test)]
mod tests;
