use std::cell::RefCell;

use async_channel::Sender;
use bevy::{input_focus::InputFocus, prelude::*, text::EditableText, ui::UiGlobalTransform};
use bevy_remote::{
    builtin_methods::{BRP_GET_RESOURCE_METHOD, BRP_QUERY_METHOD},
    BrpMessage, BrpSender, RemoteLast, RemotePlugin, RemoteSystems,
};
use js_sys::JSON;
use wasm_bindgen::prelude::*;

use super::{
    common::{
        bundles::puzzle_cell::{PuzzleCellPosition, PuzzleCellValue},
        theme::Theme,
    },
    screens::ScreenState,
};

#[derive(Component, Reflect)]
#[reflect(Component)]
pub(super) enum UiControl {
    Continue,
    NewPuzzle,
    History,
    Back,
    PuzzleType,
    PuzzleTypeOption(usize),
    SeedInput,
    Start,
    Pause,
    CopySeed,
}

#[derive(Component, Default, PartialEq, Reflect)]
#[reflect(Component)]
pub(super) struct SeedInputValue(String);

#[derive(Component, Reflect)]
#[reflect(Component)]
pub(super) struct GameSeedLabel;

/// Axis-aligned layout bounds in physical pixels from the canvas's top-left corner.
#[derive(Component, PartialEq, Reflect)]
#[reflect(Component)]
struct UiBounds {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

thread_local! {
    static BRP_SENDER: RefCell<Option<Sender<BrpMessage>>> = const { RefCell::new(None) };
}

pub fn browser_test_ui_plugin(app: &mut App) {
    app.add_plugins(RemotePlugin::default())
        .register_type::<State<ScreenState>>()
        .register_type::<InputFocus>()
        .register_type::<UiControl>()
        .register_type::<UiBounds>()
        .register_type::<SeedInputValue>()
        .register_type::<GameSeedLabel>()
        .register_type::<PuzzleCellPosition>()
        .register_type::<PuzzleCellValue>()
        .register_type::<ChildOf>()
        .register_type::<Text>()
        .add_systems(Startup, connect_bridge)
        .add_systems(
            RemoteLast,
            (publish_seed_input, publish_bounds).before(RemoteSystems::ProcessRequests),
        );
}

fn connect_bridge(sender: Res<BrpSender>) {
    BRP_SENDER.set(Some(sender.clone()));
}

fn publish_seed_input(
    mut inputs: Query<(&EditableText, &mut SeedInputValue), Changed<EditableText>>,
) {
    for (input, mut value) in &mut inputs {
        value.set_if_neq(SeedInputValue(input.value().to_string()));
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

/// Forwards the two supported read methods and resolves to their BRP result.
#[wasm_bindgen(js_name = brpRequest)]
pub async fn brp_request(method: String, params: JsValue) -> Result<JsValue, JsValue> {
    if !matches!(method.as_str(), BRP_QUERY_METHOD | BRP_GET_RESOURCE_METHOD) {
        return Err(JsError::new(&format!("Unsupported browser test BRP method: {method}")).into());
    }

    let params = if params.is_undefined() || params.is_null() {
        None
    } else {
        let json = JSON::stringify(&params)?
            .as_string()
            .ok_or_else(|| JsError::new("BRP parameters must be JSON serializable"))?;
        Some(serde_json::from_str(&json).map_err(|error| JsError::new(&error.to_string()))?)
    };
    let bridge = BRP_SENDER
        .with(|sender| sender.borrow().clone())
        .ok_or_else(|| JsError::new("The browser test BRP bridge is not ready"))?;

    let (sender, receiver) = async_channel::bounded(1);
    bridge
        .send(BrpMessage {
            method,
            params,
            sender,
        })
        .await
        .map_err(|_| JsError::new("The browser test BRP bridge is closed"))?;
    let result = receiver
        .recv()
        .await
        .map_err(|_| JsError::new("The browser test BRP request ended without a response"))?
        .map_err(|error| JsError::new(&format!("BRP {}: {}", error.code, error.message)))?;
    JSON::parse(&result.to_string())
}
