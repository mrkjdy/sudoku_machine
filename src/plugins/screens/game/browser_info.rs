use std::{cell::Cell, rc::Rc};

use bevy::{
    ecs::system::SystemParam,
    input_focus::{FocusCause, InputFocus},
    prelude::*,
    ui::UiGlobalTransform,
    ui_widgets::{Activate, ScrollIntoView},
};
use wasm_bindgen::{closure::Closure, JsCast, JsValue};
use web_sys::{Document, Element, Event, HtmlElement, KeyboardEvent, MouseEvent, PointerEvent};

use crate::plugins::{
    common::{
        bundles::{
            copy_button::CopyFeedback,
            puzzle_cell::PUZZLE_BOARD_LABEL,
            text_input::browser::{control_bounds, forward_navigation, set_attribute},
        },
        clipboard::ClipboardResource,
    },
    puzzles::ActiveGame,
    screens::playthrough_format::elapsed_label,
};

use super::info::{info_dates, PuzzleInfoButton, PuzzleInfoDialog, ELAPSED_LABEL, INFO_LABEL};

pub(super) const VISUALLY_HIDDEN_STYLE: &str =
    "position:fixed;inset:0 auto auto 0;width:1px;height:1px;overflow:hidden;clip-path:inset(50%)";

#[derive(SystemParam)]
pub(super) struct InfoAccess<'w, 's> {
    pub(super) opener: Option<Single<'w, 's, Entity, With<PuzzleInfoButton>>>,
    pub(super) dialog: Option<Res<'w, PuzzleInfoDialog>>,
    pub(super) session: Option<Res<'w, ActiveGame>>,
    bounds: Query<'w, 's, (&'static ComputedNode, &'static UiGlobalTransform)>,
    feedback: Query<'w, 's, &'static mut CopyFeedback>,
    pub(super) commands: Commands<'w, 's>,
}

pub(super) struct BrowserInfo {
    opener: BrowserButton,
    on_opener_key: Closure<dyn FnMut(KeyboardEvent)>,
    dialog: Option<BrowserDialog>,
    pending: Rc<Cell<Option<Entity>>>,
}

struct BrowserDialog {
    root: Element,
    elapsed: Element,
    seconds: u64,
    close: BrowserButton,
    copy: BrowserButton,
    pointer: DialogPointer,
    keyboard: DialogKeyboard,
    copied: Rc<Cell<Option<CopyResult>>>,
    close_entity: Entity,
}

struct CopyResult {
    result: async_channel::Receiver<bool>,
    focus_copy: bool,
}

pub(super) struct BrowserButton {
    pub(super) element: Element,
    _on_click: Closure<dyn FnMut(Event)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DialogControl {
    Close,
    Copy,
}

struct DialogKeyboard {
    canvas: Element,
    control: Rc<Cell<Option<DialogControl>>>,
    listener: Closure<dyn FnMut(KeyboardEvent)>,
}

impl DialogKeyboard {
    fn new(
        canvas: &Element,
        close_button: &Element,
        copy_button: &Element,
        copy: impl Fn() + 'static,
    ) -> Result<Self, JsValue> {
        let control = Rc::new(Cell::new(Some(DialogControl::Close)));
        let focus = control.clone();
        let close_button = close_button.clone();
        let copy_button = copy_button.clone();
        let listener = Closure::<dyn FnMut(KeyboardEvent)>::new(move |event: KeyboardEvent| {
            let key = event.key();
            let other_button = event.target().and_then(|target| {
                if close_button.is_same_node(target.dyn_ref()) {
                    Some(&copy_button)
                } else if copy_button.is_same_node(target.dyn_ref()) {
                    Some(&close_button)
                } else {
                    None
                }
            });
            if matches!(key.as_str(), "Enter" | " ") && other_button.is_some() {
                // Let the focused HTML button generate its native click.
                event.stop_propagation();
                return;
            }
            if !event.is_trusted() || event.is_composing() {
                return;
            }
            let navigate = matches!(
                key.as_str(),
                "Tab" | "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight"
            );
            if key == "Tab" && (event.ctrl_key() || event.meta_key() || event.alt_key()) {
                return;
            }
            if let Some(other) = other_button.filter(|_| navigate) {
                // Browser focus can be on either HTML button independently of Bevy focus.
                event.prevent_default();
                event.stop_propagation();
                if !event.repeat() {
                    if let Err(error) = other.unchecked_ref::<HtmlElement>().focus() {
                        warn!("Could not move Puzzle info button focus: {error:?}");
                    }
                }
                return;
            }
            if key == "Tab" {
                // Keep DOM focus on the canvas while Bevy moves focus within the dialog.
                event.prevent_default();
            }
            let Some(current) = focus.get() else {
                return;
            };
            match key.as_str() {
                _ if navigate && !event.repeat() => {
                    // Keep up with navigation that Bevy will apply in its next update.
                    focus.set(Some(match current {
                        DialogControl::Close => DialogControl::Copy,
                        DialogControl::Copy => DialogControl::Close,
                    }));
                }
                "Enter" | " " if matches!(current, DialogControl::Copy) => {
                    if !event.repeat() {
                        copy();
                    }
                    event.prevent_default();
                    event.stop_immediate_propagation();
                }
                "Enter" | " " | "Escape" if !event.repeat() => focus.set(None),
                _ => {}
            }
        });
        let keyboard = Self {
            canvas: canvas.clone(),
            control,
            listener,
        };
        keyboard.canvas.add_event_listener_with_callback_and_bool(
            "keydown",
            keyboard.listener.as_ref().unchecked_ref(),
            true,
        )?;
        Ok(keyboard)
    }
}

impl Drop for DialogKeyboard {
    fn drop(&mut self) {
        let _ = self.canvas.remove_event_listener_with_callback_and_bool(
            "keydown",
            self.listener.as_ref().unchecked_ref(),
            true,
        );
    }
}

// Listen on the canvas so touch drags reach Bevy's scroll area.
const DRAG_THRESHOLD: f32 = 6.0;
const POINTER_EVENTS: [&str; 4] = ["pointerdown", "pointermove", "pointercancel", "click"];

#[derive(Clone, Copy, Default)]
struct DialogBounds {
    close: Option<Rect>,
    copy: Option<Rect>,
}

struct DialogPointer {
    canvas: Element,
    bounds: Rc<Cell<DialogBounds>>,
    listener: Closure<dyn FnMut(Event)>,
}

impl DialogPointer {
    fn new(canvas: &Element, activate: impl Fn(DialogControl) + 'static) -> Result<Self, JsValue> {
        let bounds = Rc::new(Cell::new(DialogBounds::default()));
        let hit = bounds.clone();
        let mut press = None;
        let listener = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
            let Some(mouse) = event
                .dyn_ref::<MouseEvent>()
                .filter(|event| event.is_trusted())
            else {
                return;
            };
            let point = Vec2::new(mouse.client_x() as f32, mouse.client_y() as f32);
            let bounds = hit.get();
            let target = [
                (DialogControl::Close, bounds.close),
                (DialogControl::Copy, bounds.copy),
            ]
            .into_iter()
            .find_map(|(control, rect)| rect.filter(|rect| rect.contains(point)).map(|_| control));
            let kind = event.type_();
            match kind.as_str() {
                "pointerdown" => {
                    let Some(pointer) = event
                        .dyn_ref::<PointerEvent>()
                        .filter(|event| event.is_primary())
                    else {
                        return;
                    };
                    if pointer.button() == 0 {
                        press = target.map(|control| (pointer.pointer_id(), point, control));
                    } else {
                        press = None;
                    }
                }
                "pointermove" | "pointercancel" => {
                    if let (Some(pointer), Some((id, start, _))) =
                        (event.dyn_ref::<PointerEvent>(), press)
                    {
                        if pointer.pointer_id() == id
                            && (kind == "pointercancel"
                                || start.distance_squared(point) >= DRAG_THRESHOLD.powi(2))
                        {
                            press = None;
                        }
                    }
                }
                "click" if mouse.button() == 0 => {
                    let Some((_, _, pressed)) = press.take() else {
                        return;
                    };
                    if target == Some(pressed) {
                        activate(pressed);
                    }
                }
                _ => {}
            }
        });
        let pointer = Self {
            canvas: canvas.clone(),
            bounds,
            listener,
        };
        for event in POINTER_EVENTS {
            pointer.canvas.add_event_listener_with_callback_and_bool(
                event,
                pointer.listener.as_ref().unchecked_ref(),
                true,
            )?;
        }
        Ok(pointer)
    }
}

impl Drop for DialogPointer {
    fn drop(&mut self) {
        for event in POINTER_EVENTS {
            let _ = self.canvas.remove_event_listener_with_callback_and_bool(
                event,
                self.listener.as_ref().unchecked_ref(),
                true,
            );
        }
    }
}

impl BrowserInfo {
    pub(super) fn new(
        document: &Document,
        canvas: &Element,
        opener: Entity,
    ) -> Result<Self, JsValue> {
        let parent = canvas
            .parent_element()
            .ok_or_else(|| JsValue::from_str("Game canvas is detached"))?;
        let pending = Rc::new(Cell::new(None));
        let opener = BrowserButton::new(document, "game-puzzle-info", INFO_LABEL, {
            let pending = pending.clone();
            let canvas = canvas.clone();
            move || {
                pending.set(Some(opener));
                if let Err(error) = canvas.unchecked_ref::<HtmlElement>().focus() {
                    warn!("Could not focus the game canvas: {error:?}");
                }
            }
        })?;
        opener
            .element
            .set_attribute("style", VISUALLY_HIDDEN_STYLE)?;
        opener.element.set_attribute("aria-haspopup", "dialog")?;
        let on_opener_key = {
            let canvas = canvas.clone();
            Closure::<dyn FnMut(KeyboardEvent)>::new(move |event: KeyboardEvent| {
                if !event.is_trusted()
                    || event.is_composing()
                    || event.alt_key()
                    || event.ctrl_key()
                    || event.meta_key()
                {
                    return;
                }
                // Enter and Space activate the HTML button. Send navigation away from it to Bevy.
                let navigate = matches!(event.key().as_str(), "ArrowDown" | "ArrowLeft" | "Escape")
                    || event.code() == "KeyP";
                if navigate {
                    if let Err(error) = forward_navigation(&canvas, &event) {
                        warn!("Could not forward Puzzle info navigation: {error:?}");
                    }
                }
            })
        };
        opener
            .element
            .add_event_listener_with_callback("keydown", on_opener_key.as_ref().unchecked_ref())?;
        parent.append_child(&opener.element)?;
        Ok(Self {
            opener,
            on_opener_key,
            dialog: None,
            pending,
        })
    }

    pub(super) fn sync(
        &mut self,
        canvas: &Element,
        rows: &[Element],
        window: &Window,
        info: &mut InfoAccess,
        focus: &mut InputFocus,
    ) -> Result<(), JsValue> {
        if let Some(entity) = self.pending.take() {
            let allowed = info
                .dialog
                .as_deref()
                .map(|dialog| dialog.close)
                .or_else(|| info.opener.as_ref().map(|opener| **opener));
            if allowed == Some(entity) {
                info.commands.trigger(Activate { entity });
            }
        }

        let Some((dialog, session)) = info.dialog.as_deref().zip(info.session.as_deref()) else {
            if self.dialog.take().is_some() {
                self.opener.element.remove_attribute("hidden")?;
                canvas.set_attribute("role", "grid")?;
                canvas.set_attribute("aria-label", PUZZLE_BOARD_LABEL)?;
                canvas.remove_attribute("aria-activedescendant")?;
                for row in rows {
                    row.remove_attribute("hidden")?;
                }
                // The opener is a sibling of the grid, so restore its DOM focus directly.
                let target = if info
                    .opener
                    .as_ref()
                    .is_some_and(|opener| focus.get() == Some(**opener))
                {
                    &self.opener.element
                } else {
                    canvas
                };
                target.unchecked_ref::<HtmlElement>().focus()?;
            }
            return Ok(());
        };

        if self
            .dialog
            .as_ref()
            .is_none_or(|view| view.close_entity != dialog.close)
        {
            let document = canvas
                .owner_document()
                .ok_or_else(|| JsValue::from_str("Game canvas has no document"))?;
            self.dialog = Some(BrowserDialog::new(
                &document,
                canvas,
                dialog,
                session,
                self.pending.clone(),
            )?);
            self.opener.element.set_attribute("hidden", "")?;
            canvas.set_attribute("role", "group")?;
            canvas.set_attribute("aria-label", "Game")?;
            for row in rows {
                row.set_attribute("hidden", "")?;
            }
        }
        let view = self.dialog.as_mut().unwrap();
        let bounds = |entity| {
            let (node, transform) = info.bounds.get(entity).ok()?;
            control_bounds(canvas, window, node, transform)
        };
        view.pointer.bounds.set(DialogBounds {
            close: bounds(dialog.close),
            copy: bounds(dialog.copy).and_then(|copy| {
                let visible = copy.intersect(bounds(dialog.body)?);
                (visible.min.cmplt(visible.max).all()).then_some(visible)
            }),
        });
        if let Some(copy) = view.copied.take() {
            if let Ok(mut feedback) = info.feedback.get_mut(dialog.copy) {
                feedback.begin(copy.result);
                if copy.focus_copy {
                    focus.set(dialog.copy, FocusCause::Pressed);
                }
            }
        }
        if let Some(active) = canvas
            .owner_document()
            .and_then(|document| document.active_element())
        {
            let target = [
                (dialog.close, &view.close.element),
                (dialog.copy, &view.copy.element),
            ]
            .into_iter()
            .find_map(|(entity, button)| button.is_same_node(Some(&active)).then_some(entity));
            if let Some(entity) = target.filter(|entity| Some(*entity) != focus.get()) {
                focus.set(entity, FocusCause::Navigated);
                info.commands.trigger(ScrollIntoView { entity });
            }
        }
        let seconds = session.elapsed().as_secs();
        if view.seconds != seconds {
            view.seconds = seconds;
            view.elapsed.set_text_content(Some(&elapsed_label(seconds)));
        }
        let (control, active) = match focus.get() {
            Some(entity) if entity == dialog.copy => (DialogControl::Copy, &view.copy),
            _ => (DialogControl::Close, &view.close),
        };
        view.keyboard.control.set(Some(control));
        set_attribute(canvas, "aria-activedescendant", &active.element.id())?;
        Ok(())
    }
}

impl Drop for BrowserInfo {
    fn drop(&mut self) {
        let _ = self.opener.element.remove_event_listener_with_callback(
            "keydown",
            self.on_opener_key.as_ref().unchecked_ref(),
        );
    }
}

impl BrowserDialog {
    fn new(
        document: &Document,
        canvas: &Element,
        dialog: &PuzzleInfoDialog,
        session: &ActiveGame,
        pending: Rc<Cell<Option<Entity>>>,
    ) -> Result<Self, JsValue> {
        let root = document.create_element("div")?;
        root.set_attribute("role", "dialog")?;
        root.set_attribute("aria-label", INFO_LABEL)?;
        root.set_attribute("aria-modal", "true")?;
        let close_entity = dialog.close;
        let close_dialog = move || pending.set(Some(close_entity));
        let close = BrowserButton::new(
            document,
            "game-puzzle-info-close",
            "Close",
            close_dialog.clone(),
        )?;
        let copied = Rc::new(Cell::new(None));
        let copy_seed = {
            let copied = copied.clone();
            let seed = session.seed().to_owned();
            move |focus_copy| {
                copied.set(Some(CopyResult {
                    result: ClipboardResource::copy_during_gesture(seed.clone()),
                    focus_copy,
                }))
            }
        };
        let click_copy = {
            let copy_seed = copy_seed.clone();
            move || copy_seed(true)
        };
        let pointer = DialogPointer::new(canvas, {
            let click_copy = click_copy.clone();
            move |control| match control {
                DialogControl::Close => close_dialog(),
                DialogControl::Copy => click_copy(),
            }
        })?;
        let label = format!("Copy seed {}", session.seed());
        let copy = BrowserButton::new(document, "game-puzzle-info-copy", &label, click_copy)?;
        let keyboard = DialogKeyboard::new(canvas, &close.element, &copy.element, move || {
            copy_seed(false);
        })?;

        root.append_child(&close.element)?;
        let rules = document.create_element("p")?;
        rules.set_text_content(Some(session.puzzle_type().description().trim()));
        root.append_child(&rules)?;
        let seed = document.create_element("strong")?;
        seed.set_text_content(Some("Seed"));
        root.append_child(&seed)?;
        root.append_child(&copy.element)?;
        let metadata = document.create_element("dl")?;
        for (label, value) in info_dates(session) {
            append_field(document, &metadata, label, &value)?;
        }
        let seconds = session.elapsed().as_secs();
        let elapsed = append_field(document, &metadata, ELAPSED_LABEL, &elapsed_label(seconds))?;
        root.append_child(&metadata)?;
        canvas.append_child(&root)?;
        Ok(Self {
            root,
            elapsed,
            seconds,
            close,
            copy,
            pointer,
            keyboard,
            copied,
            close_entity,
        })
    }
}

fn append_field(
    document: &Document,
    list: &Element,
    label: &str,
    value: &str,
) -> Result<Element, JsValue> {
    let term = document.create_element("dt")?;
    term.set_text_content(Some(label));
    list.append_child(&term)?;
    let definition = document.create_element("dd")?;
    definition.set_text_content(Some(value));
    list.append_child(&definition)?;
    Ok(definition)
}

impl Drop for BrowserDialog {
    fn drop(&mut self) {
        self.root.remove();
    }
}

impl BrowserButton {
    pub(super) fn new(
        document: &Document,
        id: &str,
        label: &str,
        activate: impl FnMut() + 'static,
    ) -> Result<Self, JsValue> {
        let element = document.create_element("button")?;
        element.set_attribute("type", "button")?;
        element.set_attribute("tabindex", "-1")?;
        Self::with_click(element, id, label, activate)
    }

    pub(super) fn non_focusable(
        document: &Document,
        id: &str,
        label: &str,
        activate: impl FnMut() + 'static,
    ) -> Result<Self, JsValue> {
        let element = document.create_element("div")?;
        element.set_attribute("role", "button")?;
        Self::with_click(element, id, label, activate)
    }

    fn with_click(
        element: Element,
        id: &str,
        label: &str,
        mut activate: impl FnMut() + 'static,
    ) -> Result<Self, JsValue> {
        element.set_id(id);
        element.set_text_content(Some(label));
        let on_click = Closure::<dyn FnMut(Event)>::new(move |_| activate());
        element.add_event_listener_with_callback("click", on_click.as_ref().unchecked_ref())?;
        Ok(Self {
            element,
            _on_click: on_click,
        })
    }
}

impl Drop for BrowserButton {
    fn drop(&mut self) {
        self.element.remove();
    }
}
