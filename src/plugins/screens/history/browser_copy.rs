use std::{cell::RefCell, collections::HashMap, rc::Rc};

use bevy::{
    prelude::*,
    ui::{CalculatedClip, InteractionDisabled, UiGlobalTransform},
    window::PrimaryWindow,
};
use wasm_bindgen::{closure::Closure, JsCast, JsValue};
use web_sys::{Element, PointerEvent};

use crate::plugins::common::{
    bundles::copy_button::{CopyButton, CopyFeedback},
    clipboard::ClipboardResource,
};

use super::{browser_accessibility::BrowserHistory, HistoryList, TOUCH_DRAG_THRESHOLD};

const POINTER_EVENTS: [&str; 4] = ["pointerdown", "pointermove", "pointerup", "pointercancel"];

pub(super) struct BrowserCopy {
    state: Rc<RefCell<CopyState>>,
    window: web_sys::Window,
    listener: Closure<dyn FnMut(PointerEvent)>,
}

#[derive(Default)]
struct CopyState {
    canvas_size: Vec2,
    targets: Vec<CopyTarget>,
    press: Option<Press>,
    started: HashMap<Entity, async_channel::Receiver<bool>>,
}

struct CopyTarget {
    entity: Entity,
    value: String,
    ready: bool,
    node: ComputedNode,
    transform: UiGlobalTransform,
    clip: Option<CalculatedClip>,
}

impl CopyTarget {
    fn contains(&self, point: Vec2) -> bool {
        self.node.contains_point(self.transform, point)
            && self
                .clip
                .as_ref()
                .is_none_or(|clip| clip.contains_point(point))
    }
}

struct Press {
    pointer: i32,
    entity: Entity,
    start: Vec2,
}

impl BrowserCopy {
    pub(super) fn new(canvas: Element) -> Result<Self, JsValue> {
        let window = web_sys::window().ok_or_else(|| JsValue::from_str("Window unavailable"))?;
        let state = Rc::new(RefCell::new(CopyState::default()));
        let pointer_state = state.clone();
        let listener = Closure::<dyn FnMut(PointerEvent)>::new(move |event| {
            pointer_state.borrow_mut().handle_pointer(&canvas, event);
        });
        let copy = Self {
            state,
            window,
            listener,
        };
        for name in POINTER_EVENTS {
            copy.window.add_event_listener_with_callback_and_bool(
                name,
                copy.listener.as_ref().unchecked_ref(),
                true,
            )?;
        }
        Ok(copy)
    }
}

impl Drop for BrowserCopy {
    fn drop(&mut self) {
        for name in POINTER_EVENTS {
            let _ = self.window.remove_event_listener_with_callback_and_bool(
                name,
                self.listener.as_ref().unchecked_ref(),
                true,
            );
        }
    }
}

impl CopyState {
    fn handle_pointer(&mut self, canvas: &Element, event: PointerEvent) {
        if !event.is_trusted() || !event.is_primary() {
            return;
        }
        let pointer = event.pointer_id();
        let client = Vec2::new(event.client_x() as f32, event.client_y() as f32);
        let physical_point = || {
            let rect = canvas.get_bounding_client_rect();
            let size = Vec2::new(rect.width() as f32, rect.height() as f32);
            (size.cmpgt(Vec2::ZERO).all()).then(|| {
                (client - Vec2::new(rect.left() as f32, rect.top() as f32)) * self.canvas_size
                    / size
            })
        };
        match event.type_().as_str() {
            "pointerdown" if event.button() == 0 => {
                self.press = None;
                if !event
                    .target()
                    .is_some_and(|target| canvas.is_same_node(target.dyn_ref()))
                {
                    return;
                }
                if let Some(target) = physical_point()
                    .and_then(|point| self.targets.iter().find(|target| target.contains(point)))
                {
                    self.press = Some(Press {
                        pointer,
                        entity: target.entity,
                        start: client,
                    });
                }
            }
            "pointermove" => {
                if self.press.as_ref().is_some_and(|press| {
                    press.pointer == pointer && Self::dragged(press.start, client)
                }) {
                    self.press = None;
                }
            }
            "pointercancel"
                if self
                    .press
                    .as_ref()
                    .is_some_and(|press| press.pointer == pointer) =>
            {
                self.press = None;
            }
            "pointerup" if event.button() == 0 => {
                let Some(press) = self.press.take_if(|press| press.pointer == pointer) else {
                    return;
                };
                if Self::dragged(press.start, client) || self.started.contains_key(&press.entity) {
                    return;
                }
                if let Some(target) = physical_point().and_then(|point| {
                    self.targets.iter().find(|target| {
                        target.entity == press.entity && target.ready && target.contains(point)
                    })
                }) {
                    // Bevy handles focus and scrolling. Start the write here, before the
                    // browser leaves the trusted release handler and Bevy handles PointerClick.
                    let result = ClipboardResource::copy_during_gesture(target.value.clone());
                    self.started.insert(target.entity, result);
                }
            }
            _ => {}
        }
    }

    fn dragged(start: Vec2, end: Vec2) -> bool {
        start.distance_squared(end) >= TOUCH_DRAG_THRESHOLD.powi(2)
    }
}

pub(super) fn accept_results(
    browser: NonSend<Option<BrowserHistory>>,
    mut buttons: Query<&mut CopyFeedback, Without<InteractionDisabled>>,
) {
    let Some(history) = browser.as_ref() else {
        return;
    };
    for (entity, result) in history.copy.state.borrow_mut().started.drain() {
        if let Ok(mut feedback) = buttons.get_mut(entity) {
            if !feedback.is_pending() {
                feedback.begin(result);
            }
        }
    }
}

type CopyTargetLayout<'w, 's> = Query<
    'w,
    's,
    (
        &'static CopyButton,
        &'static CopyFeedback,
        &'static ComputedNode,
        &'static UiGlobalTransform,
        &'static InheritedVisibility,
        Option<&'static CalculatedClip>,
    ),
    Without<InteractionDisabled>,
>;

pub(super) fn sync_targets(
    browser: NonSend<Option<BrowserHistory>>,
    list: Option<Single<&HistoryList>>,
    window: Single<&Window, With<PrimaryWindow>>,
    buttons: CopyTargetLayout,
) {
    let Some(history) = browser.as_ref() else {
        return;
    };
    let mut state = history.copy.state.borrow_mut();
    state.canvas_size = Vec2::new(
        window.physical_width() as f32,
        window.physical_height() as f32,
    );
    state.targets.clear();
    if let Some(list) = list {
        state.targets.extend(list.cards.iter().filter_map(|card| {
            let (button, feedback, node, transform, visibility, clip) =
                buttons.get(card.seed).ok()?;
            (visibility.get()
                && !node.is_empty()
                && !clip.is_some_and(CalculatedClip::is_fully_clipped))
            .then(|| CopyTarget {
                entity: card.seed,
                value: button.value().to_owned(),
                ready: !feedback.is_pending(),
                node: *node,
                transform: *transform,
                clip: clip.cloned(),
            })
        }));
    }
}
