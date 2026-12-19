use std::time::Duration;

use bevy::{
    a11y::{AccessibilityNode, AccessibilityPlugin},
    asset::{AssetApp, AssetPlugin},
    camera::{ComputedCameraValues, NormalizedRenderTarget, RenderTargetInfo},
    ecs::system::RunSystemOnce,
    input::{
        keyboard::{Key, KeyboardInput},
        mouse::MouseScrollUnit,
        touch::{TouchInput, TouchPhase},
        ButtonState, InputPlugin,
    },
    input_focus::InputFocusPlugin,
    picking::{
        backend::{HitData, PointerHits},
        events::{Pointer, PointerScroll},
        pointer::{Location, PointerId},
        DefaultPickingPlugins,
    },
    scene::ScenePlugin,
    state::app::StatesPlugin,
    text::{EditableTextSystems, RemSize, TextLayoutInfo, TextPlugin},
    ui::{widget::update_editable_text_styles, UiGlobalTransform, UiPlugin, UiScale},
    ui_widgets::{ScrollAreaPlugin, TextInputPlugin},
    window::{Ime, PrimaryWindow, WindowEvent, WindowRef},
};

use super::*;
use crate::{
    plugins::{
        common::bundles::{
            copy_button::copy_button_plugin, text_input::text_input_plugin,
            touch_scroll::touch_scroll_plugin,
        },
        common::theme::{
            button::{themed_button_plugin, ActionButton},
            focus::focus_plugin,
            node::themed_node_plugin,
            Theme,
        },
        nav::nav_plugin,
    },
    puzzles::{GameSession, PuzzleType},
};

const TEST_CREATED_AT_MS: u64 = 1_797_298_920_000;

fn history_app() -> (App, Entity, Entity) {
    let (mut app, window, list) = history_app_with(|_| {});
    app.world_mut()
        .entity_mut(list)
        .insert(layout(Vec2::new(100.0, 50.0), 100.0, 200.0));
    (app, window, list)
}

fn history_app_with(configure: impl FnOnce(&mut App)) -> (App, Entity, Entity) {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin::default(),
        ScenePlugin,
        TextPlugin,
        TextInputPlugin,
        StatesPlugin,
        InputPlugin,
        InputFocusPlugin,
        DefaultPickingPlugins,
        ScrollAreaPlugin,
        focus_plugin,
        themed_button_plugin,
        themed_node_plugin,
        nav_plugin,
    ))
    .add_plugins((history_menu_plugin, copy_button_plugin, touch_scroll_plugin))
    .init_resource::<Theme>()
    .init_resource::<UiScale>()
    .insert_state(ScreenState::History);
    configure(&mut app);
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    app.update();
    let world = app.world_mut();
    let list = world
        .query_filtered::<Entity, With<HistoryList>>()
        .single(world)
        .unwrap();
    (app, window, list)
}

fn control<T: Component>(app: &mut App) -> Entity {
    let world = app.world_mut();
    world
        .query_filtered::<Entity, With<T>>()
        .single(world)
        .unwrap()
}

fn layout(center: Vec2, height: f32, content_height: f32) -> (ComputedNode, UiGlobalTransform) {
    (
        ComputedNode {
            size: Vec2::new(200.0, height),
            content_size: Vec2::new(200.0, content_height),
            inverse_scale_factor: 1.0,
            ..default()
        },
        UiGlobalTransform::from_translation(center),
    )
}

fn entry(id: u8) -> HistoryEntry {
    HistoryEntry {
        id: [id; 16],
        puzzle_type: PuzzleType::Classic,
        seed: "same seed".into(),
        elapsed: Duration::from_secs(u64::from(id) * 61),
        created_at_ms: TEST_CREATED_AT_MS + u64::from(id) * 86_400_000,
        last_played_at_ms: TEST_CREATED_AT_MS + u64::from(id + 1) * 86_400_000,
    }
}

#[cfg_attr(not(target_family = "wasm"), test)]
#[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
fn current_appears_once_and_the_other_cards_keep_save_order() {
    let saved = [entry(3), entry(2), entry(1)];
    for (active, expected) in [
        (Some(entry(2)), vec![2, 3, 1]),
        (None, vec![3, 2, 1]),
        (Some(entry(4)), vec![4, 3, 2, 1]),
    ] {
        let rows = history_cards(&saved, active, "");
        assert_eq!(
            rows.iter().map(|row| row.entry.id[0]).collect::<Vec<_>>(),
            expected
        );
        assert_eq!(rows[0].action, HistoryActionKind::Continue);
        assert!(rows[1..]
            .iter()
            .all(|card| card.action == HistoryActionKind::Resume));
    }
    assert!(history_cards(&[], None, "").is_empty());
}

#[cfg_attr(not(target_family = "wasm"), test)]
#[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
fn search_matches_seeds_and_puzzle_types_without_promoting_a_past_attempt() {
    let mut saved = [entry(3), entry(2), entry(1)];
    saved[0].seed = "another seed".into();
    let (mut app, _, list) = history_app();

    let matching = history_cards(&saved, None, "ame se");
    assert_eq!(
        matching
            .iter()
            .map(|card| card.entry.id[0])
            .collect::<Vec<_>>(),
        [2, 1]
    );
    assert!(matching
        .iter()
        .all(|card| card.action == HistoryActionKind::Resume));
    show_cards(&mut app, matching);
    let world = app.world();
    let cards = &world.get::<HistoryList>(list).unwrap().cards;
    for (index, (card, entry)) in cards.iter().zip(&saved[1..]).enumerate() {
        for (entity, kind) in card.controls() {
            let action = world.get::<HistoryAction>(entity).unwrap();
            assert_eq!(action.id, entry.id);
            assert_eq!(action.kind, kind);
            assert!(*world.get::<MenuTarget>(entity).unwrap() == kind.menu_target(index));
        }
    }

    let matching = history_cards(&saved, Some(saved[2].clone()), "cLaSsiC");
    assert_eq!(
        matching
            .iter()
            .map(|card| card.entry.id[0])
            .collect::<Vec<_>>(),
        [1, 3, 2]
    );
    assert_eq!(matching[0].action, HistoryActionKind::Continue);
    assert!(history_cards(&saved, None, "missing").is_empty());
}

#[cfg_attr(not(target_family = "wasm"), test)]
#[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
fn typing_filters_history_without_moving_focus_and_clearing_restores_the_list() {
    let (mut app, window, list) = history_app_with(|app| {
        app.add_plugins(text_input_plugin).add_systems(
            PostUpdate,
            update_editable_text_styles.before(EditableTextSystems),
        );
    });
    app.insert_resource(ActiveGame(GameSession::from_seed(
        PuzzleType::Classic,
        "stone-garden".into(),
    )));
    let input = control::<HistorySearch>(&mut app);
    let clear = control::<ClearHistorySearch>(&mut app);
    let status = control::<HistoryStatus>(&mut app);
    assert_eq!(
        app.world().get::<Node>(clear).unwrap().display,
        Display::None
    );
    assert!(app.world().get::<InteractionDisabled>(clear).is_some());
    let press = |app: &mut App, key_code, logical_key| {
        app.world_mut().write_message(KeyboardInput {
            key_code,
            logical_key,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        });
        app.update();
        app.update();
    };
    press(&mut app, KeyCode::ArrowDown, Key::ArrowDown);
    press(&mut app, KeyCode::ArrowDown, Key::ArrowDown);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(input));

    app.world_mut().get_mut::<ScrollPosition>(list).unwrap().y = 50.0;
    press(&mut app, KeyCode::KeyX, Key::Character("missing".into()));
    let world = app.world();
    assert_eq!(world.resource::<InputFocus>().get(), Some(input));
    assert_eq!(world.get::<EditableText>(input).unwrap().value(), "missing");
    assert_eq!(world.get::<Node>(clear).unwrap().display, Display::Flex);
    assert_eq!(
        world.get::<AccessibilityNode>(clear).unwrap().label(),
        Some(CLEAR_SEARCH_LABEL)
    );
    assert_eq!(world.get::<Text>(status).unwrap().0, "No matching puzzles.");
    assert!(world.get::<HistoryList>(list).unwrap().cards.is_empty());
    assert_eq!(world.get::<ScrollPosition>(list).unwrap().y, 50.0);

    press(&mut app, KeyCode::ArrowDown, Key::ArrowDown);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(clear));
    press(&mut app, KeyCode::Enter, Key::Enter);
    let world = app.world();
    assert_eq!(world.resource::<InputFocus>().get(), Some(input));
    assert_eq!(world.get::<EditableText>(input).unwrap().value(), "");
    assert_eq!(world.get::<Node>(clear).unwrap().display, Display::None);
    assert!(world.get::<InteractionDisabled>(clear).is_some());
    assert_eq!(world.get::<Node>(status).unwrap().display, Display::None);
    let cards = &world.get::<HistoryList>(list).unwrap().cards;
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].data.action, HistoryActionKind::Continue);
}

#[cfg_attr(not(target_family = "wasm"), test)]
#[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
fn keyboard_navigation_uses_search_edits_in_the_same_or_next_frame() {
    for split_batch in [false, true] {
        let (mut app, window, _) = history_app_with(|app| {
            app.add_plugins(text_input_plugin).add_systems(
                PostUpdate,
                update_editable_text_styles.before(EditableTextSystems),
            );
        });
        app.insert_resource(ActiveGame(GameSession::from_seed(
            PuzzleType::Classic,
            "stone-garden".into(),
        )));
        app.update();
        let search = control::<HistorySearch>(&mut app);
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(search, FocusCause::Navigated);
        let key = |key_code, logical_key| {
            WindowEvent::KeyboardInput(KeyboardInput {
                key_code,
                logical_key,
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window,
            })
        };
        for edit in [
            key(KeyCode::KeyX, Key::Character("miss".into())),
            WindowEvent::Ime(Ime::Commit {
                window,
                value: "ing".into(),
            }),
        ] {
            app.world_mut().write_message(edit);
        }
        if split_batch {
            app.update();
        }
        for _ in 0..3 {
            app.world_mut()
                .write_message(key(KeyCode::ArrowDown, Key::ArrowDown));
        }
        app.world_mut()
            .write_message(key(KeyCode::Enter, Key::Enter));
        app.update();
        app.update();

        // Enter should activate Clear, the only control below Search for this query.
        let world = app.world();
        assert_eq!(
            world.resource::<State<ScreenState>>().get(),
            &ScreenState::History
        );
        assert_eq!(world.resource::<InputFocus>().get(), Some(search));
        assert_eq!(world.get::<EditableText>(search).unwrap().value(), "");
    }
}

#[cfg_attr(not(target_family = "wasm"), test)]
#[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
fn history_arrows_scroll_the_focused_action_into_view() {
    let (mut app, window, list) = history_app();
    let search = control::<HistorySearch>(&mut app);
    show_cards(
        &mut app,
        history_cards(&[entry(1), entry(2), entry(3)], None, ""),
    );
    let actions: Vec<_> = app
        .world()
        .get::<HistoryList>(list)
        .unwrap()
        .cards
        .iter()
        .flat_map(HistoryCard::controls)
        .map(|(entity, _)| entity)
        .collect();
    for (index, &action) in actions.iter().enumerate() {
        app.world_mut().entity_mut(action).insert(layout(
            Vec2::new(100.0, 25.0 + 50.0 * index as f32),
            50.0,
            50.0,
        ));
    }
    let mut down = |repeat| {
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::ArrowDown,
            logical_key: Key::ArrowDown,
            state: ButtonState::Pressed,
            text: None,
            repeat,
            window,
        });
        app.update();
        app.world().resource::<InputFocus>().get()
    };
    down(false); // Back is first.
    assert_eq!(down(false), Some(search));
    assert_eq!(down(false), Some(actions[0]));
    assert_eq!(down(false), Some(actions[1]));
    assert_eq!(down(true), Some(actions[2]));
    assert_eq!(app.world().get::<ScrollPosition>(list).unwrap().y, 50.0);
}

#[cfg_attr(not(target_family = "wasm"), test)]
#[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
fn idle_history_preserves_the_list_change_tick() {
    let (mut app, _, list) = history_app();
    app.update(); // Record the viewport size from the fixture.
    let changed = app
        .world()
        .entity(list)
        .get_ref::<HistoryList>()
        .unwrap()
        .last_changed();
    app.update();
    assert_eq!(
        app.world()
            .entity(list)
            .get_ref::<HistoryList>()
            .unwrap()
            .last_changed(),
        changed,
    );
}

#[cfg_attr(not(target_family = "wasm"), test)]
#[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
fn history_wheel_and_touch_drag_scroll_without_activating_an_action() {
    let (mut app, window, list) = history_app();
    let world = app.world_mut();
    let mut statuses = world.query_filtered::<&Text, With<HistoryStatus>>();
    assert_eq!(statuses.single(world).unwrap().0, "No saved puzzles yet.");

    app.insert_resource(ActiveGame(GameSession::from_seed(
        PuzzleType::Classic,
        "test".into(),
    )));
    app.update();
    let card = &app.world().get::<HistoryList>(list).unwrap().cards[0];
    let (container, copy, retry, primary) = (
        card.container,
        card.seed,
        card.retry.entity,
        card.primary.entity,
    );
    #[derive(Resource, Default)]
    struct Activations(u32);
    app.init_resource::<Activations>();
    for control in [copy, retry] {
        app.world_mut()
            .entity_mut(control)
            .observe(|_: On<Activate>, mut activations: ResMut<Activations>| activations.0 += 1);
    }

    let position = Vec2::new(50.0, 65.0);
    let target = NormalizedRenderTarget::Window(WindowRef::Entity(window).normalize(None).unwrap());
    app.world_mut().trigger(PointerScroll {
        entity: container,
        pointer: Pointer::new(PointerId::Mouse, Location { target, position }),
        unit: MouseScrollUnit::Pixel,
        x: 0.0,
        y: -30.0,
        hit: HitData::new(window, 0.0, None, None),
        phase: TouchPhase::Moved,
    });
    assert_eq!(app.world().get::<ScrollPosition>(list).unwrap().y, 30.0);

    let touch = |app: &mut App, hit, phase, position| {
        let world = app.world_mut();
        let id = 1;
        let touch = TouchInput {
            phase,
            position,
            window,
            force: None,
            id,
        };
        world.write_message(touch);
        world.write_message(WindowEvent::TouchInput(touch));
        world.write_message(PointerHits::new(
            PointerId::Touch(id),
            vec![(hit, HitData::new(window, 0.0, None, None))],
            0.0,
        ));
        app.update();
    };
    let moved = position - Vec2::Y * 20.0;
    touch(&mut app, copy, TouchPhase::Started, position);
    assert_eq!(
        app.world().resource::<State<ScreenState>>().get(),
        &ScreenState::History
    );
    touch(&mut app, copy, TouchPhase::Moved, moved);
    assert_eq!(app.world().get::<ScrollPosition>(list).unwrap().y, 50.0);
    touch(&mut app, copy, TouchPhase::Ended, moved);
    assert_eq!(
        app.world().resource::<State<ScreenState>>().get(),
        &ScreenState::History
    );
    touch(&mut app, retry, TouchPhase::Started, position);
    touch(&mut app, retry, TouchPhase::Moved, moved);
    touch(&mut app, retry, TouchPhase::Ended, moved);
    assert_eq!(app.world().resource::<Activations>().0, 0);

    touch(&mut app, container, TouchPhase::Started, position);
    touch(&mut app, container, TouchPhase::Ended, position);
    assert_eq!(
        app.world().resource::<State<ScreenState>>().get(),
        &ScreenState::History
    );

    touch(&mut app, copy, TouchPhase::Started, position);
    touch(&mut app, copy, TouchPhase::Ended, position);
    assert_eq!(app.world().resource::<Activations>().0, 1);

    touch(&mut app, primary, TouchPhase::Started, position);
    touch(&mut app, primary, TouchPhase::Ended, position);
    assert_eq!(
        app.world().resource::<State<ScreenState>>().get(),
        &ScreenState::Game
    );
}

fn show_cards(app: &mut App, cards: Vec<HistoryCardData>) {
    app.world_mut()
        .run_system_once_with(
            |In(cards): In<Vec<HistoryCardData>>,
             mut commands: Commands,
             list: Single<&mut HistoryList>,
             card_container: Single<Entity, With<HistoryCards>>,
             focus: Res<InputFocus>| {
                reconcile_cards(
                    &mut commands,
                    *card_container,
                    &mut list.into_inner(),
                    cards,
                    focus.get(),
                );
            },
            cards,
        )
        .unwrap();
    app.update();
}

#[cfg_attr(not(target_family = "wasm"), test)]
#[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
fn cards_show_playthrough_metadata_and_expose_only_the_explicit_actions() {
    let (mut app, _, list) = history_app();
    let saved = [entry(1), entry(2), entry(3)];
    show_cards(&mut app, history_cards(&saved, None, ""));

    let world = app.world();
    let cards = &world.get::<HistoryList>(list).unwrap().cards;
    for (index, card) in cards.iter().enumerate() {
        assert_eq!(world.get::<Children>(card.container).unwrap().len(), 3);
        assert!(!world.entity(card.container).contains::<ActionButton>());
        assert!(matches!(
            world.get::<ThemedFontWeight>(card.title),
            Some(ThemedFontWeight::Bold)
        ));
        assert_eq!(world.get::<Text>(card.title).unwrap().0, "Classic");
        assert!(seed_label_entity(world, card).is_some());
        let metadata = world.get::<Children>(card.container).unwrap()[1];
        let children = world.get::<Children>(metadata).unwrap();
        let heading = children[0];
        let label = world.get::<Children>(heading).unwrap()[0];
        assert_eq!(world.get::<Text>(label).unwrap().0, "Seed");
        assert_eq!(&children[1..], &[card.seed, card.dates.row]);
        assert_eq!(
            &**world.get::<Children>(card.dates.row).unwrap(),
            &card.dates.fields.each_ref().map(|field| field.column)
        );
        for (field, (label, timestamp)) in card.dates.fields.iter().zip([
            ("Created", saved[index].created_at_ms),
            ("Last played", saved[index].last_played_at_ms),
        ]) {
            let heading = world.get::<Children>(field.column).unwrap()[0];
            assert_eq!(world.get::<Text>(heading).unwrap().0, label);
            let value = dates::format_timestamp(timestamp).unwrap();
            assert_eq!(world.get::<Text>(field.text).unwrap().0, value);
            #[cfg(not(target_family = "wasm"))]
            assert_eq!(
                world
                    .get::<AccessibilityNode>(field.column)
                    .unwrap()
                    .label(),
                Some(format!("{label} {value}").as_str())
            );
        }
        let copy = world.get::<HistoryAction>(card.seed).unwrap();
        assert_eq!(copy.id, saved[index].id);
        assert_eq!(copy.kind, HistoryActionKind::CopySeed);
        let copy_name = format!(
            "Copy seed for Classic, seed same seed, History entry {}",
            index + 1
        );
        assert_eq!(
            world.get::<AccessibilityNode>(card.seed).unwrap().label(),
            Some(copy_name.as_str())
        );
        assert_eq!(
            world.get::<Text>(card.elapsed).unwrap().0,
            format!("{}m 0{}s", index + 1, index + 1)
        );
        let is_current = index == 0;
        assert_eq!(
            world.get::<Node>(card.current).unwrap().display == Display::Flex,
            is_current
        );
        assert_eq!(world.get::<Text>(card.current).unwrap().0, "Current");
        let [retry, primary] = card.buttons();
        let actions = world.get::<Children>(card.container).unwrap()[2];
        assert_eq!(
            &**world.get::<Children>(actions).unwrap(),
            &[retry.entity, primary.entity]
        );
        let primary_label = if is_current { "Continue" } else { "Resume" };
        for (button, label) in [(retry, "Retry"), (primary, primary_label)] {
            let action = world.get::<HistoryAction>(button.entity).unwrap();
            assert_eq!(action.id, saved[index].id);
            assert_eq!(action.kind, button.kind);
            assert_eq!(world.get::<Text>(button.text).unwrap().0, label);
            assert_eq!(
                world.get::<Node>(button.entity).unwrap().min_height,
                MENU_CONTROL_MIN_HEIGHT
            );
            let accessible = world.get::<AccessibilityNode>(button.entity).unwrap();
            let name = format!(
                "{label} Classic, seed same seed, History entry {}",
                index + 1
            );
            assert_eq!(accessible.label(), Some(name.as_str()));
        }
    }
    assert_eq!(elapsed_label(0), "0s");
    assert_eq!(elapsed_label(24 * 60 + 18), "24m 18s");
    assert_eq!(elapsed_label(3600 + 5), "1h 00m 05s");
}

#[cfg_attr(not(target_family = "wasm"), test)]
#[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
fn omits_unformattable_dates_individually() {
    let (mut app, _, list) = history_app();
    let mut saved = entry(1);
    saved.created_at_ms = u64::MAX;
    show_cards(&mut app, history_cards(&[saved.clone()], None, ""));
    let world = app.world();
    let card = &world.get::<HistoryList>(list).unwrap().cards[0];
    let [created, last_played] = &card.dates.fields;
    let row = card.dates.row;
    assert_eq!(world.get::<Node>(row).unwrap().display, Display::Flex);
    assert_eq!(
        world.get::<Node>(created.column).unwrap().display,
        Display::None
    );
    assert_eq!(
        world.get::<Node>(last_played.column).unwrap().display,
        Display::Flex
    );

    saved.last_played_at_ms = u64::MAX;
    show_cards(&mut app, history_cards(&[saved], None, ""));
    assert_eq!(app.world().get::<Node>(row).unwrap().display, Display::None);
}

#[cfg_attr(not(target_family = "wasm"), test)]
#[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
fn refreshing_and_reordering_cards_preserves_focus_and_playthrough_targets() {
    let (mut app, _, list) = history_app();
    let mut saved = [entry(1), entry(2), entry(3)];
    show_cards(&mut app, history_cards(&saved, None, ""));

    let initial = &app.world().get::<HistoryList>(list).unwrap().cards;
    let card = &initial[2];
    let (container, copy, retry, primary, elapsed) = (
        card.container,
        card.seed,
        card.retry.entity,
        card.primary.entity,
        card.elapsed,
    );
    let last_played = card.dates.fields[1].text;
    let initial_date = app.world().get::<Text>(last_played).unwrap().0.clone();
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(copy, FocusCause::Navigated);
    app.world_mut().get_mut::<ScrollPosition>(list).unwrap().y = 36.0;

    saved[2].elapsed = Duration::from_secs(90);
    show_cards(&mut app, history_cards(&saved, None, ""));
    let world = app.world();
    assert_eq!(world.resource::<InputFocus>().get(), Some(copy));
    assert_eq!(world.get::<ScrollPosition>(list).unwrap().y, 36.0);
    assert_eq!(world.get::<Text>(elapsed).unwrap().0, "1m 30s");

    saved[2].last_played_at_ms += 3_600_000;
    show_cards(&mut app, history_cards(&saved, None, ""));
    let world = app.world();
    assert_eq!(world.resource::<InputFocus>().get(), Some(copy));
    assert_eq!(world.get::<ScrollPosition>(list).unwrap().y, 36.0);
    assert_ne!(world.get::<Text>(last_played).unwrap().0, initial_date);

    show_cards(&mut app, history_cards(&saved, Some(saved[2].clone()), ""));
    let world = app.world();
    assert_eq!(world.resource::<InputFocus>().get(), Some(copy));
    let cards = world.get::<ChildOf>(container).unwrap().parent();
    assert!(world.get::<HistoryCards>(cards).is_some());
    assert_eq!(world.get::<Children>(cards).unwrap()[0], container);
    assert!(matches!(
        world.get::<MenuTarget>(copy),
        Some(MenuTarget::HistoryAction(0))
    ));
    assert!(matches!(
        world.get::<MenuTarget>(retry),
        Some(MenuTarget::HistoryAction(1))
    ));
    let target = world.get::<HistoryAction>(retry).unwrap();
    assert_eq!(target.id, saved[2].id);
    assert_eq!(target.kind, HistoryActionKind::Retry);
    let target = world.get::<HistoryAction>(primary).unwrap();
    assert_eq!(target.id, saved[2].id);
    assert_eq!(target.kind, HistoryActionKind::Continue);
}

#[cfg_attr(not(target_family = "wasm"), test)]
#[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
fn history_metadata_and_actions_fit_at_narrow_widths_and_larger_text_sizes() {
    let (mut app, _, list) = history_app_with(|app| {
        app.init_asset::<Image>()
            .init_asset::<TextureAtlasLayout>()
            .add_plugins((AccessibilityPlugin, UiPlugin));
    });
    let camera = app.world_mut().spawn(Camera2d).id();
    let search = control::<HistorySearch>(&mut app);
    let clear = control::<ClearHistorySearch>(&mut app);
    app.world_mut()
        .get_mut::<EditableText>(search)
        .unwrap()
        .editor_mut()
        .set_text("abcdef");
    app.update();
    let mut saved = entry(1);
    saved.seed = "abcdef0123456789".repeat(8);
    saved.elapsed = Duration::from_secs(24 * 3600 + 18);
    #[cfg(target_family = "wasm")]
    {
        use web_sys::js_sys::Date;
        saved.created_at_ms =
            Date::new_with_year_month_day_hr_min(2026, 11, 14, 20, 42).get_time() as u64;
        saved.last_played_at_ms = saved.created_at_ms + 60_000;
        dates::with_test_locale("ja-JP", || {
            show_cards(&mut app, history_cards(&[saved.clone()], None, ""));
        });
    }
    #[cfg(not(target_family = "wasm"))]
    show_cards(&mut app, history_cards(&[saved.clone()], None, ""));

    let world = app.world_mut();
    let mut fonts = world.resource_mut::<Assets<Font>>();
    let regular = fonts.add(Font::from_bytes(
        include_bytes!("../../../../assets/fonts/OpenSans-Regular.ttf").to_vec(),
    ));
    let bold = fonts.add(Font::from_bytes(
        include_bytes!("../../../../assets/fonts/OpenSans-Bold.ttf").to_vec(),
    ));
    let mut text_fonts = world.query::<(&ThemedFontWeight, &mut TextFont)>();
    for (weight, mut font) in text_fonts.iter_mut(world) {
        (font.font, font.weight) = match weight {
            ThemedFontWeight::Bold => (bold.clone().into(), FontWeight::BOLD),
            ThemedFontWeight::Regular => (regular.clone().into(), FontWeight::NORMAL),
        };
    }

    for (width, rem, wraps) in [(1024, 16.0, false), (320, 16.0, true), (210, 24.0, true)] {
        let world = app.world_mut();
        world.resource_mut::<RemSize>().0 = rem;
        world.get_mut::<Camera>(camera).unwrap().computed = ComputedCameraValues {
            target_info: Some(RenderTargetInfo {
                physical_size: UVec2::new(width, 700),
                scale_factor: 1.0,
            }),
            ..default()
        };
        app.update();

        let world = app.world();
        let card = &world.get::<HistoryList>(list).unwrap().cards[0];
        #[cfg(target_family = "wasm")]
        for (field, expected) in card
            .dates
            .fields
            .iter()
            .zip(["2026-12-14 20:42", "2026-12-14 20:43"])
        {
            assert_eq!(world.get::<Text>(field.text).unwrap().0, expected);
            let rendered = world.get::<TextLayoutInfo>(field.text).unwrap();
            assert!(
                rendered.glyphs.len() >= expected.chars().filter(|c| !c.is_whitespace()).count()
            );
        }
        let layout = |entity| world.get::<ComputedNode>(entity).unwrap();
        let card_layout = layout(card.container);
        let metadata = world.get::<Children>(card.container).unwrap()[1];
        let seed_heading = world.get::<Children>(metadata).unwrap()[0];
        let heading_height = layout(seed_heading).size().y;
        assert!(
            heading_height <= rem * 3.0,
            "Seed heading is {heading_height}px tall at {width}px and {rem}px text scale"
        );
        assert!(
            card_layout.size().x <= width as f32,
            "card size {:?}, list size {:?} at viewport width {width}",
            card_layout.size(),
            layout(list).size(),
        );
        for child in [
            card.seed,
            card.title,
            card.current,
            card.elapsed,
            card.dates.fields[0].text,
            card.dates.fields[1].text,
            card.retry.entity,
            card.primary.entity,
        ] {
            let node = layout(child);
            assert!(node.size().x > 0.0 && node.size().x <= card_layout.size().x);
            assert!(node.content_size().x <= node.size().x + 1.0);
            if let Some(text) = world.get::<TextLayoutInfo>(child) {
                assert!(!text.glyphs.is_empty());
                assert!(text.size.x <= node.size().x + 1.0);
                assert!(text.size.y <= node.size().y + 1.0);
            }
        }
        let seed = seed_label_entity(world, card).unwrap();
        let seed_layout = world.get::<TextLayoutInfo>(seed).unwrap();
        assert_eq!(seed_layout.glyphs.len(), 128);
        if wraps {
            assert!(seed_layout.size.y > rem * 2.0);
        }
        let elapsed_layout = world.get::<TextLayoutInfo>(card.elapsed).unwrap();
        assert!(
            elapsed_layout
                .glyphs
                .iter()
                .all(|glyph| glyph.line_index == 0),
            "elapsed time used {:?} at viewport width {width}",
            elapsed_layout.size,
        );
        let position = |entity| world.get::<UiGlobalTransform>(entity).unwrap().translation;
        let [created, last_played] = card.dates.fields.each_ref().map(|field| field.column);
        let top = |entity| position(entity).y - layout(entity).size().y / 2.0;
        for input in [search, clear] {
            assert!(layout(input).size().x <= layout(list).size().x);
            assert!(layout(input).size().y >= 44.0);
            assert!(top(input) >= top(list));
            assert!(position(input).y + layout(input).size().y / 2.0 <= top(card.container));
        }
        let right = |entity| position(entity).x + layout(entity).size().x / 2.0;
        assert!(layout(clear).size().x >= CLEAR_SEARCH_TARGET_SIZE);
        assert!(position(clear).x > position(search).x);
        assert!(right(clear) <= right(search));
        assert!(top(clear) >= top(search));
        assert!(
            position(clear).y + layout(clear).size().y / 2.0
                <= position(search).y + layout(search).size().y / 2.0
        );
        assert!(top(created) > position(card.seed).y);
        if wraps {
            assert!(top(last_played) >= top(created) + layout(created).size().y);
        } else {
            assert_eq!(top(created), top(last_played));
            assert!(position(created).x < position(last_played).x);
        }
        for button in card.buttons() {
            assert!(layout(button.entity).size().y >= 44.0);
            assert!(position(button.entity).y > position(last_played).y);
            assert!(position(button.entity).x >= position(card.seed).x);
        }
        let (retry, primary) = (position(card.retry.entity), position(card.primary.entity));
        assert!(retry.y < primary.y || (retry.y == primary.y && retry.x < primary.x));
        if !wraps {
            assert_eq!(retry.y, primary.y);
        }
        assert_eq!(world.get::<ScrollPosition>(list).unwrap().x, 0.0);
    }

    let card = &app.world().get::<HistoryList>(list).unwrap().cards[0];
    let (copy, primary) = (card.seed, card.primary.entity);
    let bounds = |world: &World, entity| {
        (
            world.get::<ComputedNode>(entity).unwrap().size(),
            world.get::<UiGlobalTransform>(entity).unwrap().translation,
        )
    };
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(copy, FocusCause::Navigated);
    app.update();
    app.update();
    let before = [bounds(app.world(), copy), bounds(app.world(), primary)];
    // The test app has no clipboard, so activation takes the failure path.
    app.world_mut().trigger(Activate { entity: copy });
    app.update();
    let world = app.world_mut();
    assert_eq!([bounds(world, copy), bounds(world, primary)], before);
    assert_eq!(world.resource::<InputFocus>().get(), Some(copy));
    let mut text = world.query::<(&Text, &Visibility)>();
    assert!(text
        .iter(world)
        .any(|(text, visibility)| text.0 == "Could not copy" && *visibility != Visibility::Hidden));

    saved.elapsed = Duration::MAX;
    show_cards(&mut app, history_cards(&[saved.clone()], None, ""));
    let world = app.world();
    let card = &world.get::<HistoryList>(list).unwrap().cards[0];
    let card_width = world.get::<ComputedNode>(card.container).unwrap().size().x;
    let elapsed_width = world.get::<TextLayoutInfo>(card.elapsed).unwrap().size.x;
    assert!(elapsed_width <= card_width);

    let world = app.world_mut();
    world.resource_mut::<RemSize>().0 = 16.0;
    world.get_mut::<Camera>(camera).unwrap().computed = ComputedCameraValues {
        target_info: Some(RenderTargetInfo {
            physical_size: UVec2::new(1024, 700),
            scale_factor: 1.0,
        }),
        ..default()
    };
    let mut previous_width = 0.0;
    for seed in ["test", "0123456789abcdef"] {
        saved.seed = seed.into();
        show_cards(&mut app, history_cards(&[saved.clone()], None, ""));
        let world = app.world();
        let card = &world.get::<HistoryList>(list).unwrap().cards[0];
        let metadata = world.get::<Children>(card.container).unwrap()[1];
        let size = |entity| world.get::<ComputedNode>(entity).unwrap().size();
        let left = |entity| {
            world
                .get::<UiGlobalTransform>(entity)
                .unwrap()
                .translation
                .x
                - size(entity).x / 2.0
        };
        let width = size(card.seed).x;
        assert!((left(card.seed) - left(metadata)).abs() <= 1.0);
        assert!(width > previous_width && width < size(metadata).x);
        assert!(size(card.seed).y >= 44.0);
        if seed == "test" {
            assert!(width < size(card.primary.entity).x);
        }
        previous_width = width;
    }
}

fn seed_label_entity(world: &World, card: &HistoryCard) -> Option<Entity> {
    world.get::<Children>(card.seed)?.iter().find_map(|row| {
        world.get::<Children>(row)?.iter().find_map(|slot| {
            world.get::<Children>(slot)?.iter().find(|&child| {
                world
                    .get::<Text>(child)
                    .is_some_and(|text| text.0 == card.data.entry.seed)
            })
        })
    })
}
