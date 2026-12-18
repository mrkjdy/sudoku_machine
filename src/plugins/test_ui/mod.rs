#[cfg(all(target_family = "wasm", feature = "browser-test-ui"))]
pub mod browser;
#[cfg(all(not(target_family = "wasm"), feature = "native-test-ui"))]
pub mod native;

use bevy::{
    input_focus::InputFocus, prelude::*, reflect::GetTypeRegistration, text::EditableText,
    ui::UiGlobalTransform,
};
use bevy_remote::{
    builtin_methods::{BRP_GET_RESOURCE_METHOD, BRP_QUERY_METHOD},
    RemoteLast, RemoteMethods, RemotePlugin, RemoteSystems,
};

use super::{
    common::{
        bundles::{
            copy_button::CopyButtonText,
            puzzle_cell::{PuzzleCellKind, PuzzleCellPosition, PuzzleCellValue},
        },
        theme::Theme,
    },
    puzzles::PlaythroughPersistence,
    screens::{PuzzleInfoCopy, ScreenState},
};

#[derive(Component, Clone, Reflect)]
#[reflect(Component)]
pub(super) enum UiControl {
    Continue,
    NewPuzzle,
    History,
    HistoryList,
    HistorySearch,
    HistoryClearSearch,
    HistoryAction(usize),
    HistoryRetry(usize),
    HistoryCopySeed(usize),
    Back,
    PuzzleType,
    PuzzleTypeOption(usize),
    SeedInput,
    #[cfg(target_family = "wasm")]
    NewPuzzleForm,
    Start,
    Pause,
    PuzzleInfo,
    ClosePuzzleInfo,
    CopySeed,
    PuzzleBoard,
    #[cfg(target_family = "wasm")]
    NumberPadDigit(u8),
    #[cfg(target_family = "wasm")]
    NumberPadMode,
    #[cfg(target_family = "wasm")]
    ErasePuzzleEntry,
    GameTimer,
}

#[derive(Component, Default, PartialEq, Reflect)]
#[reflect(Component)]
pub(super) struct SeedInputValue(String);

#[derive(Component, Reflect)]
#[reflect(Component)]
pub(super) struct GameSeedLabel;

/// The elapsed time used to initialize the timer when the Game screen opened.
#[derive(Component, Clone, Reflect)]
#[reflect(Component)]
pub(super) struct GameTimerStart {
    pub(super) secs: u64,
    pub(super) nanos: u32,
}

#[derive(Component, Reflect)]
#[reflect(Component)]
struct ContinueRefreshed;

/// Axis-aligned layout bounds in physical pixels from the window or canvas's top-left corner.
#[derive(Component, PartialEq, Reflect)]
#[reflect(Component)]
struct UiBounds {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

pub fn test_ui_plugin(app: &mut App) {
    app.add_plugins(RemotePlugin::default());
    let default_methods = app.world().resource::<RemoteMethods>();
    let mut methods = RemoteMethods::new();
    for method in [BRP_QUERY_METHOD, BRP_GET_RESOURCE_METHOD] {
        methods.insert(
            method,
            *default_methods.get(method).expect("built-in BRP method"),
        );
    }
    app.insert_resource(methods)
        .register_type::<State<ScreenState>>()
        .register_type::<InputFocus>()
        .add_systems(PostUpdate, publish_continue_refresh)
        .add_systems(
            RemoteLast,
            (publish_seed_input, publish_game_seed_label, publish_bounds)
                .before(RemoteSystems::ProcessRequests),
        );

    register_snapshot_component::<UiControl>(app);
    register_snapshot_component::<UiBounds>(app);
    register_snapshot_component::<SeedInputValue>(app);
    register_snapshot_component::<GameSeedLabel>(app);
    register_snapshot_component::<GameTimerStart>(app);
    register_snapshot_component::<ContinueRefreshed>(app);
    register_snapshot_component::<PuzzleCellKind>(app);
    register_snapshot_component::<PuzzleCellPosition>(app);
    register_snapshot_component::<PuzzleCellValue>(app);
    register_snapshot_component::<ChildOf>(app);
    register_snapshot_component::<Text>(app);
    register_snapshot_component::<bevy::ui::InteractionDisabled>(app);
}

fn publish_continue_refresh(
    mut commands: Commands,
    persistence: Option<Res<PlaythroughPersistence>>,
    controls: Query<(Entity, &UiControl), Without<ContinueRefreshed>>,
) {
    // Home updates the button in Update. Persistence can finish a refresh in Last.
    if persistence.is_some_and(|persistence| persistence.refresh_complete()) {
        for (entity, control) in &controls {
            if matches!(control, UiControl::Continue) {
                commands.entity(entity).insert(ContinueRefreshed);
            }
        }
    }
}

fn register_snapshot_component<T: Component + GetTypeRegistration>(app: &mut App) {
    // Strict BRP queries also need an ECS component ID before a screen spawns it.
    app.register_type::<T>()
        .world_mut()
        .register_component::<T>();
}

fn publish_seed_input(
    mut inputs: Query<(&EditableText, &mut SeedInputValue), Changed<EditableText>>,
) {
    for (input, mut value) in &mut inputs {
        value.set_if_neq(SeedInputValue(input.value().to_string()));
    }
}

fn publish_game_seed_label(
    mut commands: Commands,
    text: Query<(Entity, &CopyButtonText), Without<GameSeedLabel>>,
    parents: Query<&ChildOf>,
    seeds: Query<(), With<PuzzleInfoCopy>>,
) {
    for (entity, label) in &text {
        if matches!(label, CopyButtonText::Value)
            && parents
                .iter_ancestors(entity)
                .any(|ancestor| seeds.contains(ancestor))
        {
            commands.entity(entity).insert(GameSeedLabel);
        }
    }
}

type TargetLayout = (
    Entity,
    &'static ComputedNode,
    &'static UiGlobalTransform,
    &'static InheritedVisibility,
    Option<&'static mut UiBounds>,
);
type UiTarget = Or<(With<UiControl>, With<PuzzleCellPosition>)>;

fn publish_bounds(
    mut commands: Commands,
    mut targets: Query<TargetLayout, UiTarget>,
    theme: Res<Theme>,
    fonts: Res<Assets<Font>>,
) {
    // The title and button labels can shift the layout once Bevy measures their fonts.
    let fonts_loaded = theme.fonts_loaded(&fonts);
    for (entity, node, transform, visibility, bounds) in &mut targets {
        if !fonts_loaded || !visibility.get() || !node.size().cmpgt(Vec2::ZERO).all() {
            if bounds.is_some() {
                commands.entity(entity).remove::<UiBounds>();
            }
            continue;
        }

        let half_size = node.size() * 0.5;
        let extent = transform.matrix2.x_axis.abs() * half_size.x
            + transform.matrix2.y_axis.abs() * half_size.y;
        let min = transform.translation - extent;
        let max = transform.translation + extent;
        let updated = UiBounds {
            left: min.x,
            top: min.y,
            right: max.x,
            bottom: max.y,
        };

        if let Some(mut bounds) = bounds {
            bounds.set_if_neq(updated);
        } else {
            commands.entity(entity).insert(updated);
        }
    }
}
