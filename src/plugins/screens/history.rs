use std::collections::{HashMap, HashSet};

use bevy::{
    a11y::AccessibilityNode,
    input::touch::Touches,
    input_focus::{FocusCause, FocusGained, InputFocus, InputFocusSystems},
    picking::{
        events::{PointerClick, PointerDrag},
        pointer::{PointerButton, PointerId},
        Pickable,
    },
    prelude::*,
    text::{EditableText, LineBreak},
    ui::{InteractionDisabled, ScrollPosition, UiSystems},
    ui_widgets::{Activate, ScrollArea, ScrollIntoView},
};

use crate::{
    plugins::{
        common::{
            bundles::{
                copy_button::{copy_button, copy_button_status, CopyButton, CopyButtonLayout},
                text_input::{text_input_bundle, TextInputEdits},
            },
            scene::BundleScene,
            theme::{
                button::{ActionButton, ActivateOnRelease},
                focus::FocusOutline,
                node::{
                    ThemedBackgroundColor, ThemedBorderColor, ThemedBorderRadius, ThemedBorderRect,
                },
                text::{ThemedFontWeight, ThemedTextColor},
            },
        },
        keyboard_navigation::MenuTarget,
        nav::{NAV_BUTTON_HEIGHT, NAV_BUTTON_INSET, NAV_BUTTON_WIDTH},
        puzzles::{ActiveGame, HistoryEntry, HistorySaves, PlaythroughPersistence},
    },
    puzzles::PlaythroughId,
};

use super::{ScreenState, MENU_CONTROL_MIN_HEIGHT};

#[cfg(target_family = "wasm")]
mod browser_accessibility;
#[cfg(target_family = "wasm")]
mod browser_copy;
mod dates;

const TOUCH_DRAG_THRESHOLD: f32 = 6.0;
const SEARCH_LABEL: &str = "Search History";
const CLEAR_SEARCH_LABEL: &str = "Clear search";
const CLEAR_SEARCH_TARGET_SIZE: f32 = 44.0;

pub(super) fn history_menu_plugin(app: &mut App) {
    #[cfg(target_family = "wasm")]
    app.init_non_send::<Option<browser_accessibility::BrowserHistory>>()
        .add_systems(
            Update,
            browser_accessibility::sync_history.after(update_history),
        )
        .add_systems(
            First,
            (
                browser_copy::accept_results,
                browser_accessibility::accept_search_input,
            ),
        )
        .add_systems(
            PostUpdate,
            browser_copy::sync_targets
                .after(UiSystems::PostLayout)
                .after(UiSystems::Stack),
        );

    app.add_systems(OnEnter(ScreenState::History), spawn_history)
        .add_systems(
            Update,
            (update_history, sync_clear_search, clear_finished_touches)
                .run_if(in_state(ScreenState::History)),
        )
        .add_systems(
            PostUpdate,
            scroll_to_focused_action
                .after(InputFocusSystems::FocusChangeEvents)
                .after(UiSystems::Layout)
                .run_if(in_state(ScreenState::History)),
        );
}

#[derive(Component, Clone, Default)]
struct HistoryStatus;

#[derive(Component)]
#[require(MenuTarget::HistorySearch)]
#[cfg_attr(
    any(
        all(target_family = "wasm", feature = "browser-test-ui"),
        all(not(target_family = "wasm"), feature = "native-test-ui"),
    ),
    require(super::super::test_ui::UiControl::HistorySearch)
)]
struct HistorySearch;

#[derive(Component, Clone, Default)]
#[require(
    ActionButton,
    MenuTarget::HistoryClearSearch,
    InteractionDisabled,
    ThemedBackgroundColor,
    ThemedBorderColor,
    ThemedBorderRadius,
    ThemedBorderRect
)]
#[cfg_attr(
    any(
        all(target_family = "wasm", feature = "browser-test-ui"),
        all(not(target_family = "wasm"), feature = "native-test-ui"),
    ),
    require(super::super::test_ui::UiControl::HistoryClearSearch)
)]
struct ClearHistorySearch;

#[derive(Component, Default)]
struct HistoryList {
    cards: Vec<HistoryCard>,
    query: String,
    dragged_touches: HashSet<u64>,
    reveal: Option<Entity>,
}

#[derive(PartialEq, Eq)]
struct HistoryCardData {
    entry: HistoryEntry,
    action: HistoryActionKind,
}

struct HistoryCard {
    data: HistoryCardData,
    container: Entity,
    title: Entity,
    current: Entity,
    elapsed: Entity,
    seed: Entity,
    dates: HistoryDates,
    retry: HistoryButton,
    primary: HistoryButton,
}

struct HistoryButton {
    entity: Entity,
    text: Entity,
    name: Entity,
    kind: HistoryActionKind,
}

struct HistoryDates {
    row: Entity,
    fields: [HistoryDate; 2],
}

struct HistoryDate {
    label: &'static str,
    column: Entity,
    text: Entity,
    value: Option<String>,
}

#[derive(Component, Clone, Copy)]
#[require(
    ActivateOnRelease,
    ThemedBackgroundColor,
    ThemedBorderColor,
    ThemedBorderRadius
)]
struct HistoryAction {
    id: PlaythroughId,
    kind: HistoryActionKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HistoryActionKind {
    CopySeed,
    Retry,
    Continue,
    Resume,
}

impl HistoryActionKind {
    fn label(self) -> &'static str {
        match self {
            Self::CopySeed => "Copy seed for",
            Self::Retry => "Retry",
            Self::Continue => "Continue",
            Self::Resume => "Resume",
        }
    }

    fn menu_target(self, index: usize) -> MenuTarget {
        let order = match self {
            Self::CopySeed => 0,
            Self::Retry => 1,
            Self::Continue | Self::Resume => 2,
        };
        MenuTarget::HistoryAction(3 * index + order)
    }

    #[cfg(any(
        all(target_family = "wasm", feature = "browser-test-ui"),
        all(not(target_family = "wasm"), feature = "native-test-ui"),
    ))]
    fn test_control(self, index: usize) -> crate::plugins::test_ui::UiControl {
        use crate::plugins::test_ui::UiControl;

        match self {
            Self::CopySeed => UiControl::HistoryCopySeed(index),
            Self::Retry => UiControl::HistoryRetry(index),
            Self::Continue | Self::Resume => UiControl::HistoryAction(index),
        }
    }
}

fn spawn_history(mut commands: Commands) {
    let back_button_space = px(NAV_BUTTON_INSET + NAV_BUTTON_WIDTH + 4.0);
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
            min_width: px(0.0),
            height: percent(100.0),
            align_items: AlignItems::Center,
            flex_direction: FlexDirection::Column,
            padding: UiRect::vertical(px(NAV_BUTTON_INSET)),
            row_gap: rem(0.65),
        }
        Children [
            Node {
                width: percent(100.0),
                min_width: px(0.0),
                min_height: px(NAV_BUTTON_HEIGHT),
                flex_shrink: 0.0,
                padding: UiRect::left(back_button_space),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
            }
            Children [
                Text("History")
                TextFont { font_size: FontSize::Rem(1.6) }
                TextLayout::new(Justify::Center, LineBreak::WordOrCharacter)
                ThemedFontWeight::Bold
                ThemedTextColor
                Node {
                    flex_shrink: 0.0,
                    max_width: percent(100.0),
                }
                --
                // Balance the Back button's space when the title fits.
                Node { flex_basis: back_button_space }
            ]
            --
            @history_search()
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
                min_width: px(0.0),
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

fn history_search() -> impl Scene {
    let heading =
        BundleScene(|| card_text(SEARCH_LABEL, 1.0, ThemedFontWeight::Bold, Justify::Left));
    let clear_icon = BundleScene(|| card_text("×", 1.25, ThemedFontWeight::Bold, Justify::Center));
    let input = BundleScene(|| {
        let mut accessible = accesskit::Node::new(accesskit::Role::TextInput);
        accessible.set_label(SEARCH_LABEL);
        (
            HistorySearch,
            AccessibilityNode(accessible),
            text_input_bundle(
                "Seed or puzzle type",
                FontSize::Rem(1.0),
                Node {
                    width: percent(100.0),
                    min_width: px(0.0),
                    min_height: px(CLEAR_SEARCH_TARGET_SIZE + 2.0),
                    padding: UiRect {
                        right: px(CLEAR_SEARCH_TARGET_SIZE + 8.0),
                        ..UiRect::axes(rem(0.5), rem(0.5))
                    },
                    ..default()
                },
            ),
        )
    });
    bsn! {
        Node {
            width: percent(92.0),
            max_width: rem(34.0),
            flex_direction: FlexDirection::Column,
            flex_shrink: 0.0,
            row_gap: rem(0.25),
        }
        Children [
            @heading
            --
            Node { width: percent(100.0) }
            Children [
                @input
                --
                ClearHistorySearch
                Node {
                    display: Display::None,
                    position_type: PositionType::Absolute,
                    right: px(1.0),
                    top: px(1.0),
                    bottom: px(1.0),
                    width: px(CLEAR_SEARCH_TARGET_SIZE),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                }
                ~{FocusOutline::transparent()}
                on(clear_search)
                Children [
                    @clear_icon
                    --
                    Text(CLEAR_SEARCH_LABEL)
                    Node { display: Display::None }
                ]
            ]
        ]
    }
}

fn sync_clear_search(
    input: Single<&EditableText, With<HistorySearch>>,
    button: Single<(Entity, &mut Node, Has<InteractionDisabled>), With<ClearHistorySearch>>,
    mut commands: Commands,
) {
    let (entity, mut node, disabled) = button.into_inner();
    if input.value() != "" {
        if disabled {
            node.display = Display::Flex;
            commands.entity(entity).remove::<InteractionDisabled>();
        }
    } else if !disabled {
        node.display = Display::None;
        commands.entity(entity).insert(InteractionDisabled);
    }
}

fn clear_search(
    _: On<Activate>,
    input: Single<(Entity, &mut EditableText), With<HistorySearch>>,
    mut focus: ResMut<InputFocus>,
) {
    let (entity, mut input) = input.into_inner();
    input.clear();
    focus.set(entity, FocusCause::Navigated);
}

pub(in crate::plugins) fn prepare_history_keyboard(world: &mut World) -> bool {
    let (query_changed, edits_applied) = world
        .run_system_cached(apply_search_edits)
        .expect("History search edits have valid system parameters");
    if query_changed {
        world
            .run_system_cached(update_history)
            .expect("History controls have valid system parameters");
        world
            .run_system_cached(sync_clear_search)
            .expect("History clear button has valid system parameters");
    }
    edits_applied
}

fn apply_search_edits(
    list: Option<Single<&HistoryList>>,
    search: Option<Single<&mut EditableText, With<HistorySearch>>>,
    edits: Option<TextInputEdits>,
) -> (bool, bool) {
    let (Some(list), Some(search)) = (list, search) else {
        return (false, true);
    };
    let mut search = search.into_inner();
    let edits_applied = (search.pending_edits.is_empty() && search.pending_paste.is_none())
        || edits.is_some_and(|mut edits| edits.apply(&mut search));
    (search.value() != list.query.as_str(), edits_applied)
}

fn update_history(
    mut commands: Commands,
    list: Single<(Entity, &mut HistoryList, &mut ScrollPosition)>,
    search: Single<&EditableText, With<HistorySearch>>,
    status: Single<(&mut Text, &mut Node), With<HistoryStatus>>,
    persistence: Option<Res<PlaythroughPersistence>>,
    active: Option<Res<ActiveGame>>,
    focus: Res<InputFocus>,
) {
    let (entity, mut list, mut scroll) = list.into_inner();
    let query = search.value();
    let query_changed = query != list.query.as_str();
    if !list.is_added()
        && !query_changed
        && !persistence.as_ref().is_some_and(|state| state.is_changed())
        && !active.as_ref().is_some_and(|game| game.is_changed())
    {
        return;
    }
    if query_changed {
        list.query = query.to_string();
        scroll.y = 0.0;
    }

    let saves = persistence.as_ref().map(|state| &state.history_saves);
    let loading = matches!(saves, Some(HistorySaves::Loading));
    let saved_entries = match saves {
        Some(HistorySaves::Ready(entries)) => entries.as_slice(),
        _ => &[],
    };
    let active = active
        .as_deref()
        .filter(|game| game.definition().is_some())
        .map(|game| HistoryEntry::from(&game.0));
    let has_history = active.is_some() || !saved_entries.is_empty();
    let cards = if loading {
        Vec::new()
    } else {
        history_cards(saved_entries, active, &list.query)
    };
    let message = match persistence.as_deref() {
        Some(state) if state.switch_failed => {
            "Could not save the current puzzle. Try again or choose Continue to keep playing."
        }
        Some(state) if state.history_open_failed => "Could not open that puzzle.",
        _ if loading => "Loading saved puzzles…",
        _ if matches!(saves, Some(HistorySaves::Unavailable)) => "Could not load saved puzzles.",
        _ if cards.is_empty() && has_history => "No matching puzzles.",
        _ if cards.is_empty() => "No saved puzzles yet.",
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
    if !list.cards.iter().map(|card| &card.data).eq(&cards) {
        reconcile_cards(&mut commands, entity, &mut list, cards, focus.get());
    }
}

fn reconcile_cards(
    commands: &mut Commands,
    entity: Entity,
    list: &mut HistoryList,
    cards: Vec<HistoryCardData>,
    focused: Option<Entity>,
) {
    let mut previous: HashMap<_, _> = list
        .cards
        .drain(..)
        .enumerate()
        .map(|(index, card)| (card.data.entry.id, (index, card)))
        .collect();
    let mut order_changed = previous.len() != cards.len();
    for (index, data) in cards.into_iter().enumerate() {
        let card = if let Some((old_index, mut card)) = previous.remove(&data.entry.id) {
            if old_index != index {
                order_changed = true;
                if card
                    .controls()
                    .iter()
                    .any(|(entity, _)| Some(*entity) == focused)
                {
                    list.reveal = focused;
                }
            }
            card.update(commands, data, old_index, index);
            card
        } else {
            order_changed = true;
            HistoryCard::spawn(commands, data, index)
        };
        list.cards.push(card);
    }
    for (_, card) in previous.into_values() {
        commands.entity(card.container).despawn();
    }
    if order_changed {
        let children: Vec<_> = list.cards.iter().map(|card| card.container).collect();
        commands.entity(entity).replace_children(&children);
    }
}

fn history_cards(
    saved: &[HistoryEntry],
    active: Option<HistoryEntry>,
    query: &str,
) -> Vec<HistoryCardData> {
    let current = active.or_else(|| saved.first().cloned());
    let current_id = current.as_ref().map(|entry| entry.id);
    let type_query = query.to_ascii_lowercase();
    let matches = |entry: &HistoryEntry| {
        entry.seed.contains(query)
            || entry
                .puzzle_type
                .title()
                .to_ascii_lowercase()
                .contains(&type_query)
    };
    current
        .into_iter()
        .filter(matches)
        .map(|entry| HistoryCardData {
            entry,
            action: HistoryActionKind::Continue,
        })
        .chain(
            saved
                .iter()
                .filter(|entry| Some(entry.id) != current_id && matches(entry))
                .cloned()
                .map(|entry| HistoryCardData {
                    entry,
                    action: HistoryActionKind::Resume,
                }),
        )
        .collect()
}

impl HistoryCard {
    fn controls(&self) -> [(Entity, HistoryActionKind); 3] {
        [
            (self.seed, HistoryActionKind::CopySeed),
            (self.retry.entity, self.retry.kind),
            (self.primary.entity, self.primary.kind),
        ]
    }

    fn buttons(&self) -> [&HistoryButton; 2] {
        [&self.retry, &self.primary]
    }

    fn spawn(commands: &mut Commands, data: HistoryCardData, index: usize) -> Self {
        use ThemedFontWeight::{Bold, Regular};

        let title = commands
            .spawn(card_text(
                data.entry.puzzle_type.title(),
                1.1,
                Bold,
                Justify::Left,
            ))
            .id();
        let current = commands
            .spawn((
                card_text("Current", 0.9, Regular, Justify::Left),
                current_node(data.action == HistoryActionKind::Continue),
            ))
            .id();
        let elapsed = commands
            .spawn(card_text(
                elapsed_label(data.entry.elapsed.as_secs()),
                0.9,
                Regular,
                Justify::Right,
            ))
            .id();
        // Constrain the flex item separately so the text keeps its natural width when it fits.
        let elapsed_slot = commands
            .spawn((
                Node {
                    min_width: px(0.0),
                    max_width: percent(100.0),
                    flex_direction: FlexDirection::Column,
                    flex_shrink: 0.0,
                    margin: UiRect::left(Val::Auto),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .add_child(elapsed)
            .id();
        let heading = commands
            .spawn((header_row(), Pickable::IGNORE))
            .add_children(&[title, current])
            .id();
        let header = commands
            .spawn((header_row(), Pickable::IGNORE))
            .add_children(&[heading, elapsed_slot])
            .id();
        let kind = HistoryActionKind::CopySeed;
        let seed = commands
            .spawn((
                HistoryAction {
                    id: data.entry.id,
                    kind,
                },
                kind.menu_target(index),
            ))
            .apply_scene(copy_button(
                history_seed_button(&data, index),
                CopyButtonLayout::Wrap,
            ))
            .observe(click_action)
            .observe(reveal_focused_action)
            .id();
        #[cfg(any(
            all(target_family = "wasm", feature = "browser-test-ui"),
            all(not(target_family = "wasm"), feature = "native-test-ui"),
        ))]
        commands.entity(seed).insert(kind.test_control(index));
        let seed_label = commands
            .spawn(card_text("Seed", 0.9, Regular, Justify::Left))
            .id();
        let copy_status = commands
            .spawn_empty()
            .apply_scene(copy_button_status(seed))
            .id();
        let seed_heading = commands
            .spawn((
                Node {
                    width: percent(100.0),
                    min_width: px(0.0),
                    align_items: AlignItems::Center,
                    column_gap: rem(0.5),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .add_children(&[seed_label, copy_status])
            .id();
        let dates = HistoryDates::spawn(commands, &data.entry);
        let metadata = commands
            .spawn((
                Node {
                    min_width: px(0.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexStart,
                    row_gap: rem(0.25),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .add_children(&[seed_heading, seed, dates.row])
            .id();

        let retry = HistoryButton::spawn(commands, &data, HistoryActionKind::Retry, index);
        let primary = HistoryButton::spawn(commands, &data, data.action, index);
        let actions = commands
            .spawn((
                Node {
                    flex_wrap: FlexWrap::Wrap,
                    justify_content: JustifyContent::FlexEnd,
                    row_gap: rem(0.4),
                    column_gap: rem(0.4),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .add_children(&[retry.entity, primary.entity])
            .id();
        let container = commands
            .spawn((
                Node {
                    width: percent(100.0),
                    min_width: px(0.0),
                    flex_shrink: 0.0,
                    flex_direction: FlexDirection::Column,
                    border: UiRect::all(px(1.0)),
                    padding: UiRect::axes(rem(0.75), rem(0.5)),
                    row_gap: rem(0.4),
                    ..default()
                },
                ThemedBorderColor,
                ThemedBorderRadius,
                Pickable::IGNORE,
            ))
            .add_children(&[header, metadata, actions])
            .id();

        Self {
            data,
            container,
            title,
            current,
            elapsed,
            seed,
            dates,
            retry,
            primary,
        }
    }

    fn update(
        &mut self,
        commands: &mut Commands,
        data: HistoryCardData,
        old_index: usize,
        index: usize,
    ) {
        let previous = &self.data;
        if previous.entry.puzzle_type != data.entry.puzzle_type {
            commands
                .entity(self.title)
                .insert(Text::new(data.entry.puzzle_type.title()));
        }
        if old_index != index
            || previous.entry.seed != data.entry.seed
            || previous.entry.puzzle_type != data.entry.puzzle_type
        {
            commands
                .entity(self.seed)
                .insert(history_seed_button(&data, index));
        }
        if old_index != index {
            let kind = HistoryActionKind::CopySeed;
            commands.entity(self.seed).insert(kind.menu_target(index));
            #[cfg(any(
                all(target_family = "wasm", feature = "browser-test-ui"),
                all(not(target_family = "wasm"), feature = "native-test-ui"),
            ))]
            commands.entity(self.seed).insert(kind.test_control(index));
        }
        if previous.entry.elapsed.as_secs() != data.entry.elapsed.as_secs() {
            commands
                .entity(self.elapsed)
                .insert(Text::new(elapsed_label(data.entry.elapsed.as_secs())));
        }
        self.dates.update(commands, &previous.entry, &data.entry);
        if previous.action != data.action {
            commands
                .entity(self.current)
                .insert(current_node(data.action == HistoryActionKind::Continue));
            commands
                .entity(self.primary.text)
                .insert(Text::new(data.action.label()));
            commands.entity(self.primary.entity).insert(HistoryAction {
                id: data.entry.id,
                kind: data.action,
            });
            self.primary.kind = data.action;
        }
        for button in self.buttons() {
            if old_index != index {
                button.set_order(commands, index);
            }
            if old_index != index
                || (button.kind != HistoryActionKind::Retry && previous.action != data.action)
                || previous.entry.puzzle_type != data.entry.puzzle_type
                || previous.entry.seed != data.entry.seed
            {
                commands.entity(button.name).insert(Text::new(action_name(
                    &data,
                    button.kind,
                    index,
                )));
            }
        }
        self.data = data;
    }
}

impl HistoryDates {
    fn spawn(commands: &mut Commands, entry: &HistoryEntry) -> Self {
        let fields = [
            HistoryDate::spawn(commands, "Created", entry.created_at_ms),
            HistoryDate::spawn(commands, "Last played", entry.last_played_at_ms),
        ];
        let row = commands
            .spawn((Self::node(Self::visible(&fields)), Pickable::IGNORE))
            .add_children(&fields.each_ref().map(|field| field.column))
            .id();
        Self { row, fields }
    }

    fn update(&mut self, commands: &mut Commands, previous: &HistoryEntry, next: &HistoryEntry) {
        let was_visible = Self::visible(&self.fields);
        if previous.created_at_ms != next.created_at_ms {
            self.fields[0].update(commands, next.created_at_ms);
        }
        if previous.last_played_at_ms != next.last_played_at_ms {
            self.fields[1].update(commands, next.last_played_at_ms);
        }
        let visible = Self::visible(&self.fields);
        if visible != was_visible {
            commands.entity(self.row).insert(Self::node(visible));
        }
    }

    fn visible(fields: &[HistoryDate; 2]) -> bool {
        fields.iter().any(|field| field.value.is_some())
    }

    fn node(visible: bool) -> Node {
        Node {
            display: if visible {
                Display::Flex
            } else {
                Display::None
            },
            width: percent(100.0),
            flex_wrap: FlexWrap::Wrap,
            column_gap: rem(0.75),
            row_gap: rem(0.25),
            ..default()
        }
    }
}

impl HistoryDate {
    fn spawn(commands: &mut Commands, label: &'static str, timestamp_ms: u64) -> Self {
        use ThemedFontWeight::{Bold, Regular};

        let heading = commands
            .spawn(card_text(label, 0.9, Bold, Justify::Left))
            .id();
        let text = commands
            .spawn(card_text("", 0.9, Regular, Justify::Left))
            .id();
        let column = commands
            .spawn((Self::node(false), Pickable::IGNORE))
            .add_children(&[heading, text])
            .id();
        let mut date = Self {
            label,
            column,
            text,
            value: None,
        };
        date.update(commands, timestamp_ms);
        date
    }

    fn update(&mut self, commands: &mut Commands, timestamp_ms: u64) {
        let value = dates::format_timestamp(timestamp_ms);
        if self.value == value {
            return;
        }
        commands
            .entity(self.text)
            .insert(Text::new(value.as_deref().unwrap_or_default()));
        self.value = value;
        let mut column = commands.entity(self.column);
        column.insert(Self::node(self.value.is_some()));
        #[cfg(not(target_family = "wasm"))]
        if let Some(description) = self.description() {
            let mut node = accesskit::Node::new(accesskit::Role::Label);
            node.set_label(description);
            column.insert(bevy::a11y::AccessibilityNode(node));
        } else {
            column.remove::<bevy::a11y::AccessibilityNode>();
        }
    }

    fn description(&self) -> Option<String> {
        self.value
            .as_ref()
            .map(|value| format!("{} {value}", self.label))
    }

    fn node(visible: bool) -> Node {
        Node {
            display: if visible {
                Display::Flex
            } else {
                Display::None
            },
            width: rem(12.0),
            max_width: percent(100.0),
            min_width: px(0.0),
            flex_grow: 1.0,
            flex_direction: FlexDirection::Column,
            ..default()
        }
    }
}

impl HistoryButton {
    fn spawn(
        commands: &mut Commands,
        data: &HistoryCardData,
        kind: HistoryActionKind,
        index: usize,
    ) -> Self {
        let secondary = kind == HistoryActionKind::Retry;
        let weight = if secondary {
            ThemedFontWeight::Regular
        } else {
            ThemedFontWeight::Bold
        };
        let text = commands
            .spawn(card_text(kind.label(), 1.0, weight, Justify::Center))
            .id();
        // The themed button uses the last text child as its accessible name.
        let name = commands
            .spawn((
                Text::new(action_name(data, kind, index)),
                Node {
                    display: Display::None,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .id();
        let mut button = commands.spawn((
            HistoryAction {
                id: data.entry.id,
                kind,
            },
            Node {
                width: percent(100.0),
                min_width: px(0.0),
                max_width: rem(9.0),
                min_height: MENU_CONTROL_MIN_HEIGHT,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(px(1.0)),
                padding: UiRect::axes(rem(0.5), rem(0.25)),
                ..default()
            },
        ));
        if !secondary {
            button.insert(ThemedBorderRect);
        }
        let entity = button
            .observe(click_action)
            .observe(activate_action)
            .observe(reveal_focused_action)
            .add_children(&[text, name])
            .id();
        let button = Self {
            entity,
            text,
            name,
            kind,
        };
        button.set_order(commands, index);
        button
    }

    fn set_order(&self, commands: &mut Commands, index: usize) {
        let mut entity = commands.entity(self.entity);
        entity.insert(self.kind.menu_target(index));
        #[cfg(any(
            all(target_family = "wasm", feature = "browser-test-ui"),
            all(not(target_family = "wasm"), feature = "native-test-ui"),
        ))]
        entity.insert(self.kind.test_control(index));
    }
}

fn header_row() -> Node {
    Node {
        min_width: px(0.0),
        max_width: percent(100.0),
        flex_shrink: 0.0,
        align_items: AlignItems::Baseline,
        flex_wrap: FlexWrap::Wrap,
        column_gap: rem(0.5),
        row_gap: rem(0.15),
        ..default()
    }
}

fn card_text(
    text: impl Into<String>,
    size: f32,
    weight: ThemedFontWeight,
    justify: Justify,
) -> impl Bundle {
    (
        Text::new(text),
        TextFont {
            font_size: FontSize::Rem(size),
            ..default()
        },
        TextLayout::new(justify, LineBreak::WordOrCharacter),
        weight,
        ThemedTextColor,
        Pickable::IGNORE,
    )
}

fn current_node(is_current: bool) -> Node {
    Node {
        display: if is_current {
            Display::Flex
        } else {
            Display::None
        },
        ..default()
    }
}

fn elapsed_label(total_seconds: u64) -> String {
    let hours = total_seconds / 3600;
    let minutes = total_seconds / 60 % 60;
    let seconds = total_seconds % 60;
    match (hours, minutes) {
        (0, 0) => format!("{seconds}s"),
        (0, _) => format!("{minutes}m {seconds:02}s"),
        _ => format!("{hours}h {minutes:02}m {seconds:02}s"),
    }
}

fn action_name(data: &HistoryCardData, kind: HistoryActionKind, index: usize) -> String {
    format!(
        "{} {}, seed {}, History entry {}",
        kind.label(),
        data.entry.puzzle_type.title(),
        data.entry.seed,
        index + 1,
    )
}

fn history_seed_button(data: &HistoryCardData, index: usize) -> CopyButton {
    CopyButton::new(
        data.entry.seed.clone(),
        action_name(data, HistoryActionKind::CopySeed, index),
    )
}

fn click_action(
    click: On<PointerClick>,
    actions: Query<&HistoryAction, Without<InteractionDisabled>>,
    #[cfg(target_family = "wasm")] browser: NonSend<Option<browser_accessibility::BrowserHistory>>,
    parents: Query<&ChildOf>,
    lists: Query<&HistoryList>,
    mut commands: Commands,
) {
    if click.button != PointerButton::Primary {
        return;
    }
    let Ok(action) = actions.get(click.entity) else {
        return;
    };
    #[cfg(target_family = "wasm")]
    if action.kind == HistoryActionKind::CopySeed && browser.is_some() {
        // The canvas listener handles this while the release still has user activation.
        return;
    }
    #[cfg(not(target_family = "wasm"))]
    let _ = action;
    if let PointerId::Touch(id) = click.pointer.id {
        if parents
            .iter_ancestors(click.entity)
            .find_map(|parent| lists.get(parent).ok())
            .is_some_and(|list| list.dragged_touches.contains(&id))
        {
            return;
        }
    }
    commands.trigger(Activate {
        entity: click.entity,
    });
}

fn activate_action(
    activation: On<Activate>,
    actions: Query<&HistoryAction, Without<InteractionDisabled>>,
    screen: Res<State<ScreenState>>,
    mut next: ResMut<NextState<ScreenState>>,
    persistence: Option<ResMut<PlaythroughPersistence>>,
    active: Option<Res<ActiveGame>>,
) {
    if *screen.get() != ScreenState::History || !matches!(*next, NextState::Unchanged) {
        return;
    }
    let Ok(action) = actions.get(activation.entity) else {
        return;
    };
    if let Some(mut persistence) = persistence {
        match action.kind {
            HistoryActionKind::CopySeed => {}
            HistoryActionKind::Retry => persistence.request_retry(action.id),
            HistoryActionKind::Continue | HistoryActionKind::Resume => {
                persistence.request_resume(action.id);
            }
        }
    } else if action.kind == HistoryActionKind::Continue
        && active.is_some_and(|game| game.playthrough_id() == action.id)
    {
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

fn reveal_focused_action(focus: On<FocusGained>, list: Single<&mut HistoryList>) {
    if focus.cause == FocusCause::Navigated {
        list.into_inner().reveal = Some(focus.entity);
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

fn scroll_to_focused_action(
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
