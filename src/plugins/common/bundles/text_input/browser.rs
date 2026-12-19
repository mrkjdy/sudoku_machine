use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use bevy::{
    input_focus::{FocusCause, InputFocus},
    prelude::*,
    text::{cursor_reveal_rect, EditableText, FontCx, LayoutCx, TextLineYBounds},
    ui::{ComputedNode, UiGlobalTransform},
    window::Window,
};
use wasm_bindgen::{closure::Closure, JsCast, JsValue};
use web_sys::{
    Document, Element, Event, HtmlElement, HtmlInputElement, KeyboardEvent, KeyboardEventInit,
};

const REGISTERED_INPUT: &str = "data-game-text-input";
const VIEWPORT_HEIGHT: &str = "--keyboard-viewport-height";
const VIEWPORT_TOP: &str = "--keyboard-viewport-top";
const VIEWPORT_OFFSET: &str = "--keyboard-viewport-offset";

pub(in crate::plugins) struct BrowserTextInput {
    pub element: HtmlInputElement,
    focus_requested: Rc<Cell<bool>>,
    pending_edit: Rc<RefCell<Option<BrowserEdit>>>,
    _on_focus: Closure<dyn FnMut(Event)>,
    _on_blur: Closure<dyn FnMut(Event)>,
}

impl BrowserTextInput {
    pub fn new(
        document: &Document,
        id: &str,
        label: &str,
        input_type: &str,
    ) -> Result<Self, JsValue> {
        let element = document
            .create_element("input")?
            .dyn_into::<HtmlInputElement>()?;
        element.set_type(input_type);
        element.set_tab_index(-1);
        element.set_id(id);
        element.set_attribute(REGISTERED_INPUT, "")?;
        element.set_attribute("aria-label", label)?;
        element.set_attribute("autocomplete", "off")?;
        element.set_attribute("autocapitalize", "off")?;
        element.set_attribute("spellcheck", "false")?;

        let focus_requested = Rc::new(Cell::new(false));
        let on_focus = {
            let request = focus_requested.clone();
            Closure::<dyn FnMut(Event)>::new(move |_| request.set(true))
        };
        element.add_event_listener_with_callback("focus", on_focus.as_ref().unchecked_ref())?;
        let pending_edit = Rc::new(RefCell::new(None));
        let on_blur = {
            let pending = pending_edit.clone();
            let element = element.clone();
            Closure::<dyn FnMut(Event)>::new(move |_| {
                *pending.borrow_mut() = Some(BrowserEdit::read(&element));
            })
        };
        element.add_event_listener_with_callback("blur", on_blur.as_ref().unchecked_ref())?;

        Ok(Self {
            element,
            focus_requested,
            pending_edit,
            _on_focus: on_focus,
            _on_blur: on_blur,
        })
    }

    pub fn accept(
        &self,
        entity: Entity,
        input: &mut EditableText,
        focus: &mut InputFocus,
        fonts: &mut FontCx,
        layout: &mut LayoutCx,
    ) {
        if self.focus_requested.replace(false) {
            focus.set(entity, FocusCause::Navigated);
        }
        let last_edit = self.pending_edit.take();
        // Selection-only edits have no input event. Read the final selection on blur as well.
        if let Some(edit) = has_dom_focus(&self.element)
            .then(|| BrowserEdit::read(&self.element))
            .or(last_edit)
        {
            edit.apply(input, fonts, layout);
        }
    }

    pub fn sync(&self, editor: &EditableText) -> Result<(), JsValue> {
        let value = editor.value().to_string();
        let value_changed = self.element.value() != value;
        if value_changed {
            self.element.set_value(&value);
        }
        if (value_changed || !has_dom_focus(&self.element)) && !editor.is_composing() {
            set_browser_selection(&self.element, &value, editor_selection(editor))?;
        }
        Ok(())
    }

    pub fn clear_action(&self) -> impl Fn() + 'static {
        let input = self.element.clone();
        let focus_requested = self.focus_requested.clone();
        let pending = self.pending_edit.clone();
        move || {
            input.set_value("");
            // Preserve the clear even if a browser declines to restore DOM focus.
            *pending.borrow_mut() = Some(BrowserEdit::read(&input));
            focus_requested.set(true);
            let _ = input.focus();
        }
    }

    pub fn position(&self, bounds: Option<Rect>) -> Result<(), JsValue> {
        if let Some(bounds) = bounds {
            set_attribute(
                &self.element,
                "style",
                &format!(
                    concat!(
                        "--text-input-left:{}px;--text-input-top:{}px;",
                        "--text-input-width:{}px;--text-input-height:{}px;",
                        "--text-input-pointer-events:auto"
                    ),
                    bounds.min.x,
                    bounds.min.y,
                    bounds.width(),
                    bounds.height(),
                ),
            )
        } else {
            self.element.remove_attribute("style")?;
            Ok(())
        }
    }
}

impl Drop for BrowserTextInput {
    fn drop(&mut self) {
        self.element.remove();
    }
}

pub(super) struct KeyboardViewport {
    input: Element,
    host: HtmlElement,
    height: f64,
    top: f64,
    offset: f64,
}

impl KeyboardViewport {
    fn measure(window: &web_sys::Window, input: Element) -> Option<Self> {
        let host = input.parent_element()?.dyn_into::<HtmlElement>().ok()?;
        let viewport = window.visual_viewport()?;
        let layout_height = window.inner_height().ok()?.as_f64()?;
        let height = viewport.height();
        // A software keyboard can shrink and pan the visual viewport independently of dvh.
        // Ignore the smaller viewport produced by pinch zoom.
        (viewport.scale() == 1.0 && height > 0.0 && height + 1.0 < layout_height).then(|| Self {
            input,
            host,
            height,
            top: viewport.page_top().max(0.0),
            offset: viewport.offset_top().max(0.0),
        })
    }

    fn apply(&self) -> Result<(), JsValue> {
        let style = self.host.style();
        style.set_property(VIEWPORT_HEIGHT, &format!("{}px", self.height))?;
        style.set_property(VIEWPORT_TOP, &format!("{}px", self.top))?;
        style.set_property(VIEWPORT_OFFSET, &format!("{}px", self.offset))?;
        Ok(())
    }

    fn clear(&self) -> Result<(), JsValue> {
        let style = self.host.style();
        style.remove_property(VIEWPORT_HEIGHT)?;
        style.remove_property(VIEWPORT_TOP)?;
        style.remove_property(VIEWPORT_OFFSET)?;
        Ok(())
    }
}

pub(super) fn sync_keyboard_viewport(applied: NonSendMut<Option<KeyboardViewport>>) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let applied = applied.into_inner();
    let input = window
        .document()
        .and_then(|document| document.active_element())
        .filter(|input| input.has_attribute(REGISTERED_INPUT))
        .or_else(|| {
            // Safari can blur the input before the keyboard finishes closing. Track the
            // old field through that interval, but restore the canvas when its screen exits.
            let previous = applied.as_ref()?;
            previous
                .input
                .is_connected()
                .then(|| previous.input.clone())
        });
    let next = input.and_then(|input| KeyboardViewport::measure(&window, input));

    let result = (|| -> Result<(), JsValue> {
        if let Some(previous) = applied
            .as_ref()
            .filter(|previous| next.as_ref().is_none_or(|next| next.host != previous.host))
        {
            previous.clear()?;
        }
        if let Some(next) = next.as_ref().filter(|next| {
            applied.as_ref().is_none_or(|previous| {
                previous.host != next.host
                    || previous.height != next.height
                    || previous.top != next.top
                    || previous.offset != next.offset
            })
        }) {
            next.apply()?;
        }
        Ok(())
    })();
    match result {
        Ok(()) => *applied = next,
        Err(error) => warn!("Could not adjust the canvas for the software keyboard: {error:?}"),
    }
}

pub(in crate::plugins) fn touch_primary() -> bool {
    web_sys::window()
        .and_then(|window| window.match_media("(pointer: coarse)").ok().flatten())
        .is_some_and(|media| media.matches())
}

pub(in crate::plugins) fn control_bounds(
    canvas: &Element,
    window: &Window,
    node: &ComputedNode,
    transform: &UiGlobalTransform,
) -> Option<Rect> {
    let physical_size = Vec2::new(
        window.physical_width() as f32,
        window.physical_height() as f32,
    );
    if node.is_empty() || !physical_size.cmpgt(Vec2::ZERO).all() {
        return None;
    }
    let canvas = canvas.get_bounding_client_rect();
    let offset = Vec2::new(canvas.left() as f32, canvas.top() as f32);
    let scale = Vec2::new(canvas.width() as f32, canvas.height() as f32) / physical_size;
    let center = offset + transform.affine().translation * scale;
    let half_size = node.size() * scale / 2.0;
    Some(Rect::from_center_half_size(center, half_size))
}

pub(in crate::plugins) fn position_touch_control(
    element: &Element,
    bounds: Rect,
) -> Result<(), JsValue> {
    set_attribute(
        element,
        "style",
        &format!(
            concat!(
                "position:fixed;z-index:1;opacity:0;pointer-events:auto;box-sizing:border-box;",
                "font-size:16px;left:{}px;top:{}px;width:{}px;height:{}px"
            ),
            bounds.min.x,
            bounds.min.y,
            bounds.width(),
            bounds.height(),
        ),
    )
}

pub(in crate::plugins) fn set_attribute(
    element: &Element,
    key: &str,
    value: &str,
) -> Result<(), JsValue> {
    if element.get_attribute(key).as_deref() != Some(value) {
        element.set_attribute(key, value)?;
    }
    Ok(())
}

pub(in crate::plugins) fn forward_navigation(
    canvas: &Element,
    event: &KeyboardEvent,
) -> Result<(), JsValue> {
    let init = KeyboardEventInit::new();
    let key = event.key();
    let code = event.code();
    init.set_key(&key);
    init.set_code(if code.is_empty() { &key } else { &code });
    init.set_location(event.location());
    init.set_repeat(event.repeat());
    init.set_cancelable(true);
    let forwarded = KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init)?;

    event.prevent_default();
    canvas.unchecked_ref::<web_sys::HtmlElement>().focus()?;
    // Dispatch immediately so winit orders this key before any following canvas keys.
    canvas.dispatch_event(&forwarded)?;
    Ok(())
}

struct BrowserEdit {
    value: String,
    selection: Option<(usize, usize)>,
}

impl BrowserEdit {
    fn read(input: &HtmlInputElement) -> Self {
        let mut value = input.value();
        let mut selection = browser_selection(input, &value);
        if value
            .chars()
            .any(|character| !super::single_line_character(character))
        {
            selection = selection.map(|(anchor, caret)| {
                let retained_bytes = |index| {
                    value[..index]
                        .chars()
                        .filter(|&character| super::single_line_character(character))
                        .map(char::len_utf8)
                        .sum()
                };
                (retained_bytes(anchor), retained_bytes(caret))
            });
            value.retain(super::single_line_character);
        }
        Self { value, selection }
    }

    fn apply(self, input: &mut EditableText, fonts: &mut FontCx, layout: &mut LayoutCx) {
        let changed = input.value() != self.value.as_str();
        if changed {
            input.clear();
            input.pending_edits.clear();
            input.editor_mut().set_text(&self.value);
        }

        let Some((anchor, caret)) = self.selection else {
            return;
        };
        if !changed && editor_selection(input) == (anchor, caret) {
            return;
        }
        let margin = input.cursor_margin;
        let mut viewport = input.viewport;
        let mut driver = input.editor_mut().driver(fonts, layout);
        driver.select_byte_range(anchor, caret);
        if let Some(caret) = cursor_reveal_rect(&mut driver) {
            let layout = driver.layout();
            viewport.reveal_caret(
                caret,
                Vec2::new(layout.full_width(), layout.height()),
                margin,
                layout.lines().map(|line| TextLineYBounds::from_line(&line)),
            );
        }
        input.viewport = viewport;
    }
}

fn byte_index(text: &str, mut utf16_offset: u32) -> usize {
    for (index, character) in text.char_indices() {
        let width = character.len_utf16() as u32;
        if utf16_offset < width {
            return index;
        }
        utf16_offset -= width;
    }
    text.len()
}

fn browser_selection(input: &HtmlInputElement, value: &str) -> Option<(usize, usize)> {
    let start = byte_index(value, input.selection_start().ok()??);
    let end = byte_index(value, input.selection_end().ok()??);
    if input.selection_direction().ok().flatten().as_deref() == Some("backward") {
        Some((end, start))
    } else {
        Some((start, end))
    }
}

fn editor_selection(input: &EditableText) -> (usize, usize) {
    let selection = input.editor().raw_selection();
    (selection.anchor().index(), selection.focus().index())
}

fn set_browser_selection(
    input: &HtmlInputElement,
    value: &str,
    (anchor, caret): (usize, usize),
) -> Result<(), JsValue> {
    // The editor can still report its previous selection until a queued clear is laid out.
    let anchor = value.floor_char_boundary(anchor);
    let caret = value.floor_char_boundary(caret);
    if browser_selection(input, value) != Some((anchor, caret)) {
        let utf16_offset = |index| value[..index].encode_utf16().count() as u32;
        let direction = if anchor > caret {
            "backward"
        } else {
            "forward"
        };
        input.set_selection_range_with_direction(
            utf16_offset(anchor.min(caret)),
            utf16_offset(anchor.max(caret)),
            direction,
        )?;
    }
    Ok(())
}

fn has_dom_focus(input: &HtmlInputElement) -> bool {
    input
        .owner_document()
        .and_then(|document| document.active_element())
        .is_some_and(|element| input.is_same_node(Some(&element)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[wasm_bindgen_test::wasm_bindgen_test]
    fn browser_input_mirrors_backward_selection_and_caret_moves_without_an_edit() {
        let document = web_sys::window().unwrap().document().unwrap();
        let browser = document
            .create_element("input")
            .unwrap()
            .dyn_into::<HtmlInputElement>()
            .unwrap();
        browser.set_type("search");
        browser.set_value("café xyz");
        let mut input = EditableText::default();
        let mut fonts = FontCx::default();
        let mut layout = LayoutCx::default();
        let font = Font::from_bytes(
            include_bytes!("../../../../../assets/fonts/OpenSans-Regular.ttf").to_vec(),
        );
        let families = fonts.collection.register_fonts(font.data, None);
        fonts.collection.set_generic_families(
            bevy::text::GenericFontFamily::SansSerif.into(),
            families.into_iter().map(|(family, _)| family),
        );

        browser
            .set_selection_range_with_direction(3, 5, "backward")
            .unwrap();
        BrowserEdit::read(&browser).apply(&mut input, &mut fonts, &mut layout);
        assert_eq!(input.value(), "café xyz");
        assert_eq!(editor_selection(&input), (6, 3));
        assert_eq!(input.editor().selected_text(), Some("é "));

        browser.set_selection_range(4, 4).unwrap();
        BrowserEdit::read(&browser).apply(&mut input, &mut fonts, &mut layout);
        assert_eq!(editor_selection(&input), (5, 5));
        assert_eq!(byte_index("a😀é", 3), 5);

        browser.set_value("");
        set_browser_selection(&browser, "", editor_selection(&input)).unwrap();
        assert_eq!(browser_selection(&browser, ""), Some((0, 0)));
    }
}
