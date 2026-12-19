use std::{cell::RefCell, collections::HashMap, rc::Rc};

use bevy::{
    prelude::*,
    text::EditableText,
    ui::{CalculatedClip, ComputedStackIndex, InteractionDisabled, UiGlobalTransform},
    window::PrimaryWindow,
};
use wasm_bindgen::{closure::Closure, JsCast, JsValue};
use web_sys::{Element, Event, HtmlInputElement, KeyboardEvent, PointerEvent};

use crate::plugins::{
    common::{
        bundles::copy_button::{CopyButton, CopyFeedback},
        bundles::text_input::browser::{control_bounds, BrowserTextInput, TextInputPosition},
        bundles::touch_scroll::is_drag,
        clipboard::ClipboardResource,
    },
    keyboard_navigation::{history_arrow_target, MenuTarget},
};

use super::{
    browser_accessibility::BrowserHistory, HistoryList, HistorySearch, InputFocus, ScreenState,
};

const POINTER_EVENTS: [&str; 5] = [
    "pointerdown",
    "pointermove",
    "pointerup",
    "pointercancel",
    "click",
];

pub(super) struct BrowserCopy {
    state: Rc<RefCell<CopyState>>,
    window: web_sys::Window,
    pointer_listener: Closure<dyn FnMut(PointerEvent)>,
    key_listener: Closure<dyn FnMut(KeyboardEvent)>,
}

#[derive(Default)]
struct CopyState {
    canvas_size: Vec2,
    controls: Vec<BrowserControl>,
    rendered_query: String,
    focus: Option<Entity>,
    navigating: bool,
    press: Option<Press>,
    search_tap: bool,
    started: HashMap<Entity, async_channel::Receiver<bool>>,
}

struct BrowserControl {
    entity: Entity,
    menu: MenuTarget,
    order: usize,
    stack_index: u32,
    copy: Option<SeedCopy>,
    node: ComputedNode,
    transform: UiGlobalTransform,
    clip: Option<CalculatedClip>,
    visible: bool,
}

struct SeedCopy {
    value: String,
    ready: bool,
}

impl BrowserControl {
    fn contains(&self, point: Vec2) -> bool {
        self.visible
            && !self.node.is_empty()
            && self.node.contains_point(self.transform, point)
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
    touch_clear: bool,
}

impl BrowserCopy {
    pub(super) fn new(canvas: Element, search: &BrowserTextInput) -> Result<Self, JsValue> {
        let window = web_sys::window().ok_or_else(|| JsValue::from_str("Window unavailable"))?;
        let forward_navigation = search.navigation_forwarder(canvas.clone());
        let search = search.element.clone();
        let state = Rc::new(RefCell::new(CopyState::default()));
        let pointer_state = state.clone();
        let pointer_canvas = canvas.clone();
        let pointer_search = search.clone();
        let pointer_listener = Closure::<dyn FnMut(PointerEvent)>::new(move |event| {
            pointer_state
                .borrow_mut()
                .handle_pointer(&pointer_canvas, &pointer_search, event);
        });
        let key_state = state.clone();
        let key_listener = Closure::<dyn FnMut(KeyboardEvent)>::new(move |event: KeyboardEvent| {
            if !event.is_trusted() || event.is_composing() {
                return;
            }
            if targets_element(&canvas, &event) {
                key_state.borrow_mut().handle_key(&event);
            } else if targets_element(&search, &event)
                && matches!(
                    event.key().as_str(),
                    "ArrowUp" | "ArrowDown" | "Enter" | "Escape"
                )
                && !event.shift_key()
                && !event.alt_key()
                && !event.ctrl_key()
                && !event.meta_key()
            {
                {
                    let mut state = key_state.borrow_mut();
                    // The next frame will route these keys against the filtered controls.
                    let pending_filter = state.rendered_query != search.value();
                    state.navigating |= pending_filter;
                    state.handle_key(&event);
                }
                if let Err(error) = forward_navigation(&event) {
                    warn!("Could not forward History search navigation: {error:?}");
                }
            }
        });
        let copy = Self {
            state,
            window,
            pointer_listener,
            key_listener,
        };
        for name in POINTER_EVENTS {
            copy.window.add_event_listener_with_callback_and_bool(
                name,
                copy.pointer_listener.as_ref().unchecked_ref(),
                true,
            )?;
        }
        copy.window.add_event_listener_with_callback_and_bool(
            "keydown",
            copy.key_listener.as_ref().unchecked_ref(),
            true,
        )?;
        Ok(copy)
    }
}

impl Drop for BrowserCopy {
    fn drop(&mut self) {
        for name in POINTER_EVENTS {
            let _ = self.window.remove_event_listener_with_callback_and_bool(
                name,
                self.pointer_listener.as_ref().unchecked_ref(),
                true,
            );
        }
        let _ = self.window.remove_event_listener_with_callback_and_bool(
            "keydown",
            self.key_listener.as_ref().unchecked_ref(),
            true,
        );
    }
}

fn targets_element(element: &Element, event: &Event) -> bool {
    event
        .target()
        .is_some_and(|target| element.is_same_node(target.dyn_ref()))
}

impl CopyState {
    fn handle_key(&mut self, event: &KeyboardEvent) {
        if self.navigating {
            return;
        }
        let key = event.key();
        let command = event.ctrl_key() || event.meta_key();
        let edits_query = match key.as_str() {
            "Backspace" | "Delete" | "Paste" | "Unidentified" => true,
            key if command => key.eq_ignore_ascii_case("v"),
            key => key.chars().count() == 1,
        };
        if edits_query && self.focus.is_some_and(|entity| self.is_search(entity)) {
            // Bevy must filter the new query before this list can mirror keyboard targets.
            self.navigating = true;
            return;
        }
        // Mirror History's queued arrow keys so Enter can use the correct control even
        // when both keys arrive before Bevy publishes its next focus update.
        match key.as_str() {
            direction @ ("ArrowUp" | "ArrowDown") => {
                self.focus = history_arrow_target(
                    self.controls.iter().map(|control| control.entity),
                    self.focus,
                    direction == "ArrowUp",
                );
            }
            "Escape" if !event.repeat() => self.navigating = self.focus.take().is_none(),
            "Enter" | " " => {
                if let Some(entity) = self.focus {
                    if self.is_copy(entity) {
                        if !event.repeat() {
                            self.start_copy(entity);
                        }
                        // Bevy still handles navigation. Consume only the activation we own.
                        event.prevent_default();
                        event.stop_immediate_propagation();
                    } else if !event.repeat() && !self.is_search(entity) {
                        self.navigating = true;
                    }
                }
            }
            _ => {}
        }
    }

    fn handle_pointer(&mut self, canvas: &Element, search: &HtmlInputElement, event: PointerEvent) {
        if !event.is_trusted() {
            return;
        }
        let event_type = event.type_();
        if event_type == "click" {
            // A touch tap can generate a mouse press that returns focus to the canvas.
            if std::mem::take(&mut self.search_tap)
                && event.pointer_type() == "touch"
                && targets_element(canvas, &event)
            {
                let _ = search.focus();
            }
            return;
        }
        if !event.is_primary() {
            return;
        }
        let pointer = event.pointer_id();
        let client = Vec2::new(event.client_x() as f32, event.client_y() as f32);
        let canvas_size = self.canvas_size;
        let physical_point = || {
            let rect = canvas.get_bounding_client_rect();
            let size = Vec2::new(rect.width() as f32, rect.height() as f32);
            (size.cmpgt(Vec2::ZERO).all()).then(|| {
                (client - Vec2::new(rect.left() as f32, rect.top() as f32)) * canvas_size / size
            })
        };
        match event_type.as_str() {
            "pointerdown" if targets_element(canvas, &event) => {
                self.search_tap = false;
                let hit = physical_point().and_then(|point| {
                    self.controls
                        .iter()
                        .filter(|control| control.contains(point))
                        .max_by_key(|control| control.stack_index)
                });
                if event.button() == 0 {
                    self.focus = hit.map(|control| control.entity);
                    self.press = hit.map(|control| Press {
                        pointer,
                        entity: control.entity,
                        start: client,
                        touch_clear: control.menu == MenuTarget::HistoryClearSearch
                            && event.pointer_type() == "touch",
                    });
                    // Back and Clear can change the available controls. Wait for Bevy to publish them.
                    self.navigating |= hit.is_some_and(|control| {
                        matches!(
                            control.menu,
                            MenuTarget::Back | MenuTarget::HistoryClearSearch
                        )
                    });
                } else if event.pointer_type() == "mouse" {
                    self.focus = self
                        .focus
                        .filter(|entity| hit.is_some_and(|control| control.entity == *entity));
                }
            }
            "pointermove" => {
                if self
                    .press
                    .as_ref()
                    .is_some_and(|press| press.pointer == pointer && is_drag(client - press.start))
                {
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
                if is_drag(client - press.start) {
                    return;
                }
                if press.touch_clear {
                    // Clearing hides the button before the release can be hit-tested.
                    self.focus_search_after_tap(search);
                    return;
                }
                if self.navigating {
                    return;
                }
                if physical_point().is_some_and(|point| {
                    self.controls
                        .iter()
                        .any(|control| control.entity == press.entity && control.contains(point))
                }) {
                    if self.is_copy(press.entity) {
                        self.start_copy(press.entity);
                    } else if self.is_search(press.entity) {
                        if event.pointer_type() == "touch" {
                            self.focus_search_after_tap(search);
                        }
                    } else {
                        self.navigating = true;
                    }
                }
            }
            _ => {}
        }
    }

    fn focus_search_after_tap(&mut self, search: &HtmlInputElement) {
        self.search_tap = true;
        let _ = search.focus();
    }

    fn is_copy(&self, entity: Entity) -> bool {
        self.controls
            .iter()
            .any(|control| control.entity == entity && control.copy.is_some())
    }

    fn is_search(&self, entity: Entity) -> bool {
        self.controls
            .iter()
            .any(|control| control.entity == entity && control.menu == MenuTarget::HistorySearch)
    }

    fn start_copy(&mut self, entity: Entity) {
        if self.started.contains_key(&entity) {
            return;
        }
        if let Some(copy) = self
            .controls
            .iter()
            .find(|control| control.entity == entity)
            .and_then(|control| control.copy.as_ref().filter(|copy| copy.ready))
        {
            let result = ClipboardResource::copy_during_gesture(copy.value.clone());
            self.started.insert(entity, result);
        }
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

type HistoryControlLayout<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static MenuTarget,
        &'static ComputedNode,
        &'static ComputedStackIndex,
        &'static UiGlobalTransform,
        &'static InheritedVisibility,
        Option<&'static CalculatedClip>,
        Option<(&'static CopyButton, &'static CopyFeedback)>,
    ),
    Without<InteractionDisabled>,
>;

pub(super) fn sync_targets(
    browser: NonSend<Option<BrowserHistory>>,
    window: Single<&Window, With<PrimaryWindow>>,
    list: Option<Single<(&HistoryList, &ComputedNode, &UiGlobalTransform)>>,
    search: Option<Single<&EditableText, With<HistorySearch>>>,
    focus: Res<InputFocus>,
    buttons: HistoryControlLayout,
) {
    let (Some(history), Some(list), Some(search)) = (browser.as_ref(), list, search) else {
        return;
    };
    let (list, viewport, viewport_transform) = list.into_inner();
    let mut state = history.copy.state.borrow_mut();
    state.canvas_size = Vec2::new(
        window.physical_width() as f32,
        window.physical_height() as f32,
    );
    state.focus = focus.get();
    state.rendered_query.clone_from(&list.query);
    // Bevy can apply a canvas edit in PostUpdate after the list was filtered.
    state.navigating = search.pending_paste.is_some() || search.value() != list.query.as_str();
    state.controls.clear();
    state.controls.extend(buttons.iter().filter_map(
        |(entity, menu, node, stack_index, transform, visibility, clip, copy)| {
            Some(BrowserControl {
                entity,
                menu: *menu,
                order: menu.order_on(&ScreenState::History)?,
                stack_index: stack_index.0,
                copy: copy.map(|(button, feedback)| SeedCopy {
                    value: button.value().to_owned(),
                    ready: !feedback.is_pending(),
                }),
                node: *node,
                transform: *transform,
                clip: clip.cloned(),
                visible: visibility.get(),
            })
        },
    ));
    state.controls.sort_unstable_by_key(|control| control.order);
    if history.direct_touch {
        let viewport = control_bounds(&history.canvas, &window, viewport, viewport_transform);
        let bounds = |target| {
            let control = state
                .controls
                .iter()
                .find(|control| control.menu == target && control.visible)?;
            control_bounds(&history.canvas, &window, &control.node, &control.transform)
                .map(|bounds| (bounds, &control.node))
        };
        let search_position = bounds(MenuTarget::HistorySearch)
            .zip(viewport)
            .and_then(|((bounds, node), viewport)| TextInputPosition::new(bounds, viewport, node));
        let clear_bounds = bounds(MenuTarget::HistoryClearSearch)
            .zip(viewport)
            .map(|((bounds, _), viewport)| bounds.intersect(viewport))
            .filter(|bounds| !bounds.is_empty());
        if let Err(error) =
            history.position_inputs(search_position, search.into_inner(), clear_bounds)
        {
            warn!("Could not position History touch controls: {error:?}");
        }
    }
}
