use std::{cell::RefCell, rc::Rc};

use bevy::{
    prelude::*,
    text::{EditableText, TextBrush},
    ui::ComputedNode,
};
use parley::{Cursor, Generation, Layout};
use wasm_bindgen::{closure::Closure, JsCast, JsValue};
use web_sys::{Event, HtmlInputElement, Touch, TouchEvent};

use crate::plugins::common::bundles::touch_scroll::is_drag;

use super::{has_dom_focus, set_browser_selection};

const MAX_TAP_MILLIS: f64 = 500.0;

#[derive(Clone, Copy)]
pub(in crate::plugins) struct TextInputPosition {
    pub bounds: Rect,
    content: Rect,
    physical_per_css: Vec2,
}

impl TextInputPosition {
    pub fn new(bounds: Rect, clip: Rect, node: &ComputedNode) -> Option<Self> {
        let visible = bounds.intersect(clip);
        if visible.is_empty() {
            return None;
        }
        // Keep the full content origin even when the overlay is clipped by a scroll area.
        let css_per_physical = bounds.size() / node.size();
        let content = node.content_box();
        Some(Self {
            bounds: visible,
            content: Rect {
                min: bounds.center() + content.min * css_per_physical,
                max: bounds.center() + content.max * css_per_physical,
            },
            physical_per_css: css_per_physical.recip(),
        })
    }

    fn text_x(self, client: Vec2) -> f32 {
        (client.x - self.content.min.x).clamp(0.0, self.content.width().max(0.0))
            * self.physical_per_css.x
    }
}

pub(super) struct TouchCaret {
    state: Rc<RefCell<TouchState>>,
    _on_event: Closure<dyn FnMut(Event)>,
}

#[derive(Default)]
struct TouchState {
    position: Option<TextInputPosition>,
    rendered_text: Option<RenderedText>,
    scroll_x: f32,
    press: Option<TouchPress>,
    composing: bool,
}

struct RenderedText {
    generation: Generation,
    value: String,
    layout: Layout<TextBrush>,
}

struct TouchPress {
    id: i32,
    start: Vec2,
    timestamp: f64,
}

impl TouchCaret {
    pub(super) fn new(input: &HtmlInputElement) -> Result<Self, JsValue> {
        let state = Rc::new(RefCell::new(TouchState::default()));
        let on_event = {
            let state = state.clone();
            Closure::<dyn FnMut(Event)>::new(move |event: Event| {
                if !event.is_trusted() {
                    return;
                }
                if let Err(error) = handle_event(&state, event) {
                    warn!("Could not place the browser text caret: {error:?}");
                }
            })
        };
        for name in [
            "touchstart",
            "touchmove",
            "touchend",
            "touchcancel",
            "compositionstart",
            "compositionend",
        ] {
            input.add_event_listener_with_callback(name, on_event.as_ref().unchecked_ref())?;
        }
        Ok(Self {
            state,
            _on_event: on_event,
        })
    }

    pub(super) fn sync(&self, position: Option<TextInputPosition>, editor: &EditableText) {
        let mut state = self.state.borrow_mut();
        state.position = position;
        state.scroll_x = editor.viewport.offset.x;
        if position.is_none() {
            state.press = None;
            state.rendered_text = None;
            return;
        }

        let editor = editor.editor();
        let generation = editor.generation();
        if state
            .rendered_text
            .as_ref()
            .is_none_or(|text| text.generation != generation)
        {
            // Cache the shaped layout so a touch callback can set the DOM selection
            // during the gesture, without waiting for another Bevy frame.
            state.rendered_text = editor.try_layout().map(|layout| RenderedText {
                generation,
                value: editor.text().to_string(),
                layout: layout.clone(),
            });
        }
    }
}

fn handle_event(state: &RefCell<TouchState>, event: Event) -> Result<(), JsValue> {
    let kind = event.type_();
    match kind.as_str() {
        "compositionstart" | "compositionend" => {
            let mut state = state.borrow_mut();
            state.press = None;
            state.composing = kind == "compositionstart";
        }
        "touchend" => {
            let Some(input) = event
                .current_target()
                .and_then(|target| target.dyn_into::<HtmlInputElement>().ok())
            else {
                return Ok(());
            };
            let value = input.value();
            let caret = state
                .borrow_mut()
                .end_tap(event.unchecked_ref::<TouchEvent>(), &value);
            if let Some(caret) = caret {
                if !has_dom_focus(&input) {
                    input.focus()?;
                }
                if has_dom_focus(&input) {
                    set_browser_selection(&input, &value, (caret, caret))?;
                    // Suppress the browser's follow-up mouse events, which use the hidden text layout.
                    event.prevent_default();
                }
            }
        }
        _ => state
            .borrow_mut()
            .track_touch(&kind, event.unchecked_ref::<TouchEvent>()),
    }
    Ok(())
}

impl TouchState {
    fn track_touch(&mut self, kind: &str, event: &TouchEvent) {
        let touches = event.touches();
        match kind {
            "touchstart" if touches.length() == 1 => {
                self.press = touches.item(0).map(|touch| TouchPress {
                    id: touch.identifier(),
                    start: client_point(&touch),
                    timestamp: event.time_stamp(),
                });
            }
            "touchmove" if touches.length() == 1 => {
                self.press = self
                    .press
                    .take()
                    .filter(|press| touches.item(0).is_some_and(|touch| press.contains(&touch)));
            }
            _ => self.press = None,
        }
    }

    fn end_tap(&mut self, event: &TouchEvent, value: &str) -> Option<usize> {
        let press = self.press.take()?;
        if self.composing
            || !event.cancelable()
            || event.touches().length() != 0
            || event.time_stamp() - press.timestamp >= MAX_TAP_MILLIS
        {
            return None;
        }
        let touch = event.changed_touches().item(0)?;
        if !press.contains(&touch) {
            return None;
        }
        self.caret_at(client_point(&touch), value)
    }

    fn caret_at(&self, client: Vec2, value: &str) -> Option<usize> {
        let position = self.position?;
        let rendered = self.rendered_text.as_ref()?;
        // Leave an empty field's first tap to native focus. A pending edit can also
        // make the DOM value differ from the text the user tapped before the next frame.
        if value.is_empty() || value != rendered.value || !position.bounds.contains(client) {
            return None;
        }
        let x = position.text_x(client) + self.scroll_x;
        Some(Cursor::from_point(&rendered.layout, x, 0.0).index())
    }
}

impl TouchPress {
    fn contains(&self, touch: &Touch) -> bool {
        touch.identifier() == self.id && !is_drag(client_point(touch) - self.start)
    }
}

fn client_point(touch: &Touch) -> Vec2 {
    Vec2::new(touch.client_x() as f32, touch.client_y() as f32)
}

#[cfg(test)]
mod tests {
    use bevy::{
        sprite::BorderRect,
        text::{FontCx, GenericFontFamily, LayoutCx},
    };
    use parley::Affinity;

    use super::*;

    #[wasm_bindgen_test::wasm_bindgen_test]
    fn touch_caret_uses_the_padded_and_scrolled_bevy_layout() {
        let value = "A little café by the waterfront";
        let boundary = value.find(" by").unwrap();
        let mut editor = EditableText::default();
        let mut fonts = FontCx::default();
        let mut layouts = LayoutCx::default();
        let font = Font::from_bytes(
            include_bytes!("../../../../../../assets/fonts/OpenSans-Regular.ttf").to_vec(),
        );
        let families = fonts.collection.register_fonts(font.data, None);
        fonts.collection.set_generic_families(
            GenericFontFamily::SansSerif.into(),
            families.into_iter().map(|(family, _)| family),
        );
        editor.editor_mut().set_text(value);
        let mut driver = editor.editor_mut().driver(&mut fonts, &mut layouts);
        let layout = driver.layout();
        let boundary_x = Cursor::from_byte_index(layout, boundary, Affinity::Downstream)
            .geometry(layout, 0.0)
            .x0 as f32;

        let node = ComputedNode {
            size: Vec2::new(100.0, 40.0),
            padding: BorderRect {
                min_inset: Vec2::new(12.0, 6.0),
                max_inset: Vec2::new(16.0, 6.0),
            },
            ..default()
        };
        let bounds = Rect::new(100.0, 50.0, 150.0, 70.0);
        let clip = Rect::new(110.0, 50.0, 150.0, 70.0);
        let position = TextInputPosition::new(bounds, clip, &node).unwrap();
        let tap = Vec2::new(121.0, 60.0);
        // The tap is 15 CSS pixels from the text origin at 2 physical pixels per CSS pixel.
        editor.viewport.offset.x = boundary_x - 30.0;
        assert!(editor.viewport.offset.x > 0.0);
        let document = web_sys::window().unwrap().document().unwrap();

        for input_type in ["text", "search"] {
            let input = document
                .create_element("input")
                .unwrap()
                .dyn_into::<HtmlInputElement>()
                .unwrap();
            input.set_type(input_type);
            input.set_value(value);
            let caret = TouchCaret::new(&input).unwrap();
            caret.sync(Some(position), &editor);

            let state = caret.state.borrow();
            let index = state.caret_at(tap, value).unwrap();
            assert_eq!(index, boundary, "{input_type}");
            assert_eq!(state.caret_at(Vec2::new(108.0, 60.0), value), None);
            assert_eq!(state.caret_at(tap, "new browser text"), None);
            set_browser_selection(&input, value, (index, index)).unwrap();
            input.set_range_text("!").unwrap();
            assert_eq!(input.value(), "A little café! by the waterfront");
        }
    }
}
