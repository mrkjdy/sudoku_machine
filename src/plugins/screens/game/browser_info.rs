use std::{cell::Cell, rc::Rc};

use bevy::{
    ecs::system::SystemParam,
    input_focus::{FocusCause, InputFocus},
    prelude::*,
    ui::UiGlobalTransform,
    ui_widgets::Activate,
};
use wasm_bindgen::{closure::Closure, JsCast, JsValue};
use web_sys::{Document, Element, Event, HtmlElement, KeyboardEvent, MouseEvent, PointerEvent};

use crate::plugins::{
    common::{
        bundles::{
            copy_button::CopyFeedback,
            puzzle_cell::PUZZLE_BOARD_LABEL,
            text_input::browser::{control_bounds, set_attribute},
        },
        clipboard::ClipboardResource,
    },
    puzzles::ActiveGame,
    screens::playthrough_format::elapsed_label,
};

use super::info::{info_dates, PuzzleInfoButton, PuzzleInfoDialog, ELAPSED_LABEL, INFO_LABEL};

const INFO_LINK_STYLE: &str =
    "position:fixed;inset:0 auto auto 0;width:1px;height:1px;overflow:hidden;clip-path:inset(50%)";

#[derive(SystemParam)]
pub(super) struct InfoAccess<'w, 's> {
    pub(super) opener: Option<Single<'w, 's, Entity, With<PuzzleInfoButton>>>,
    pub(super) dialog: Option<Res<'w, PuzzleInfoDialog>>,
    pub(super) session: Option<Res<'w, ActiveGame>>,
    bounds: Query<'w, 's, (&'static ComputedNode, &'static UiGlobalTransform)>,
    feedback: Query<'w, 's, &'static mut CopyFeedback>,
    commands: Commands<'w, 's>,
}

pub(super) struct BrowserInfo {
    opener: BrowserButton,
    dialog: Option<BrowserDialog>,
    pending: Rc<Cell<Option<Entity>>>,
}

struct BrowserDialog {
    root: Element,
    elapsed: Element,
    seconds: u64,
    close: BrowserButton,
    copy: BrowserButton,
    pointer: CopyPointer,
    keyboard: DialogKeyboard,
    copied: Rc<Cell<Option<CopyResult>>>,
    close_entity: Entity,
}

struct CopyResult {
    result: async_channel::Receiver<bool>,
    focus_copy: bool,
}

struct BrowserButton {
    element: Element,
    _on_click: Closure<dyn FnMut(Event)>,
}

#[derive(Clone, Copy)]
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
    fn new(canvas: &Element, copy: impl Fn() + 'static) -> Result<Self, JsValue> {
        let control = Rc::new(Cell::new(Some(DialogControl::Close)));
        let focus = control.clone();
        let listener = Closure::<dyn FnMut(KeyboardEvent)>::new(move |event: KeyboardEvent| {
            if !event.is_trusted() || event.is_composing() {
                return;
            }
            let key = event.key();
            if key == "Tab" {
                if event.ctrl_key() || event.meta_key() || event.alt_key() {
                    return;
                }
                // Keep DOM focus on the canvas while Bevy moves focus within the dialog.
                event.prevent_default();
            }
            let Some(current) = focus.get() else {
                return;
            };
            match key.as_str() {
                "Tab" | "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight" if !event.repeat() => {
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
const COPY_DRAG_THRESHOLD: f32 = 6.0;
const COPY_POINTER_EVENTS: [&str; 4] = ["pointerdown", "pointermove", "pointercancel", "click"];

struct CopyPointer {
    canvas: Element,
    bounds: Rc<Cell<Option<Rect>>>,
    listener: Closure<dyn FnMut(Event)>,
}

impl CopyPointer {
    fn new(canvas: &Element, activate: impl Fn() + 'static) -> Result<Self, JsValue> {
        let bounds = Rc::new(Cell::<Option<Rect>>::new(None));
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
            let inside = hit.get().is_some_and(|bounds| bounds.contains(point));
            let kind = event.type_();
            match kind.as_str() {
                "pointerdown" => {
                    let Some(pointer) = event
                        .dyn_ref::<PointerEvent>()
                        .filter(|event| event.is_primary())
                    else {
                        return;
                    };
                    press =
                        (pointer.button() == 0 && inside).then_some((pointer.pointer_id(), point));
                }
                "pointermove" | "pointercancel" => {
                    if let (Some(pointer), Some((id, start))) =
                        (event.dyn_ref::<PointerEvent>(), press)
                    {
                        if pointer.pointer_id() == id
                            && (kind == "pointercancel"
                                || start.distance_squared(point) >= COPY_DRAG_THRESHOLD.powi(2))
                        {
                            press = None;
                        }
                    }
                }
                "click" if mouse.button() == 0 && press.take().is_some() && inside => activate(),
                _ => {}
            }
        });
        let pointer = Self {
            canvas: canvas.clone(),
            bounds,
            listener,
        };
        for event in COPY_POINTER_EVENTS {
            pointer.canvas.add_event_listener_with_callback_and_bool(
                event,
                pointer.listener.as_ref().unchecked_ref(),
                true,
            )?;
        }
        Ok(pointer)
    }
}

impl Drop for CopyPointer {
    fn drop(&mut self) {
        for event in COPY_POINTER_EVENTS {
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
        let opener = BrowserButton::new(document, canvas, "game-puzzle-info", INFO_LABEL, {
            let pending = pending.clone();
            move || pending.set(Some(opener))
        })?;
        opener.element.set_attribute("style", INFO_LINK_STYLE)?;
        opener.element.set_attribute("aria-haspopup", "dialog")?;
        parent.append_child(&opener.element)?;
        Ok(Self {
            opener,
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
        view.pointer
            .bounds
            .set(bounds(dialog.copy).and_then(|copy| {
                let visible = copy.intersect(bounds(dialog.body)?);
                (visible.min.cmplt(visible.max).all()).then_some(visible)
            }));
        if let Some(copy) = view.copied.take() {
            if let Ok(mut feedback) = info.feedback.get_mut(dialog.copy) {
                feedback.begin(copy.result);
                if copy.focus_copy {
                    focus.set(dialog.copy, FocusCause::Pressed);
                }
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
        let close = BrowserButton::new(
            document,
            canvas,
            "game-puzzle-info-close",
            "Close",
            move || {
                pending.set(Some(close_entity));
            },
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
        let keyboard = DialogKeyboard::new(canvas, {
            let copy_seed = copy_seed.clone();
            move || copy_seed(false)
        })?;
        let click_copy = move || copy_seed(true);
        let pointer = CopyPointer::new(canvas, click_copy.clone())?;
        let label = format!("Copy seed {}", session.seed());
        let copy = BrowserButton::new(
            document,
            canvas,
            "game-puzzle-info-copy",
            &label,
            click_copy,
        )?;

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
    fn new(
        document: &Document,
        canvas: &Element,
        id: &str,
        label: &str,
        mut activate: impl FnMut() + 'static,
    ) -> Result<Self, JsValue> {
        let element = document.create_element("button")?;
        element.set_id(id);
        element.set_attribute("type", "button")?;
        element.set_attribute("tabindex", "-1")?;
        element.set_text_content(Some(label));
        let canvas = canvas.clone();
        let on_click = Closure::<dyn FnMut(Event)>::new(move |_| {
            activate();
            if let Some(canvas) = canvas.dyn_ref::<HtmlElement>() {
                let _ = canvas.focus();
            }
        });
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
