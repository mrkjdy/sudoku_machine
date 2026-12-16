use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

use bevy::{
    input_focus::FocusCause,
    prelude::*,
    text::{cursor_reveal_rect, EditableText, FontCx, LayoutCx, TextLineYBounds},
    window::PrimaryWindow,
};
use wasm_bindgen::{closure::Closure, JsCast, JsValue};
use web_sys::{Document, Element, Event, HtmlInputElement};

use super::{
    action_name, browser_copy::BrowserCopy, elapsed_label, Activate, ClearHistorySearch,
    HistoryActionKind, HistoryCard, HistoryList, HistorySearch, InputFocus, CLEAR_SEARCH_LABEL,
    SEARCH_LABEL,
};

pub(super) struct BrowserHistory {
    canvas: Element,
    group: Element,
    search: HtmlInputElement,
    clear_search: BrowserAction,
    focus_search: Rc<Cell<bool>>,
    search_on_blur: Rc<RefCell<Option<SearchEdit>>>,
    _on_focus_search: Closure<dyn FnMut(Event)>,
    _on_blur_search: Closure<dyn FnMut(Event)>,
    actions: Vec<BrowserAction>,
    activate: Rc<Cell<Option<Entity>>>,
    pub(super) copy: BrowserCopy,
}

struct BrowserAction {
    entity: Entity,
    button: Element,
    _on_click: Closure<dyn FnMut(Event)>,
}

struct SearchEdit {
    value: String,
    selection: Option<(usize, usize)>,
}

impl SearchEdit {
    fn read(input: &HtmlInputElement) -> Self {
        let value = input.value();
        let selection = browser_selection(input, &value);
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

impl BrowserHistory {
    fn new(document: &Document, canvas: Element, clear: Entity) -> Result<Self, JsValue> {
        let group = document.create_element("div")?;
        group.set_attribute("role", "group")?;
        group.set_attribute("aria-label", "Saved playthroughs")?;
        let activate = Rc::new(Cell::new(None));
        let search = document
            .create_element("input")?
            .dyn_into::<HtmlInputElement>()?;
        search.set_type("search");
        search.set_tab_index(-1);
        search.set_id("history-search");
        search.set_attribute("aria-label", SEARCH_LABEL)?;
        search.set_attribute("style", "position:fixed;top:0;left:0;width:1px;height:1px;opacity:0;pointer-events:none;font-size:16px")?;
        let focus_search = Rc::new(Cell::new(false));
        let on_focus_search = {
            let request = focus_search.clone();
            Closure::<dyn FnMut(Event)>::new(move |_| request.set(true))
        };
        search
            .add_event_listener_with_callback("focus", on_focus_search.as_ref().unchecked_ref())?;
        let search_on_blur = Rc::new(RefCell::new(None));
        let on_blur_search = {
            let request = search_on_blur.clone();
            let search = search.clone();
            Closure::<dyn FnMut(Event)>::new(move |_| {
                *request.borrow_mut() = Some(SearchEdit::read(&search))
            })
        };
        search.add_event_listener_with_callback("blur", on_blur_search.as_ref().unchecked_ref())?;
        let copy = BrowserCopy::new(canvas.clone(), search.clone())?;
        let clear_search = BrowserAction::new(document, clear, activate.clone())?;
        clear_search
            .button
            .set_attribute("aria-label", CLEAR_SEARCH_LABEL)?;
        clear_search.button.set_attribute("hidden", "")?;
        group.append_child(&clear_search.button)?;
        canvas.set_attribute("role", "group")?;
        canvas.set_attribute("aria-label", "History")?;
        canvas.set_attribute("aria-owns", &search.id())?;
        canvas.append_child(&group)?;
        // A real DOM input can bring up the software keyboard when the canvas field is tapped.
        let parent = canvas
            .parent_element()
            .ok_or_else(|| JsValue::from_str("History canvas is detached"))?;
        parent.append_child(&search)?;
        Ok(Self {
            canvas,
            group,
            search,
            clear_search,
            focus_search,
            search_on_blur,
            _on_focus_search: on_focus_search,
            _on_blur_search: on_blur_search,
            actions: Vec::new(),
            activate,
            copy,
        })
    }

    fn sync(
        &mut self,
        document: &Document,
        list: &HistoryList,
        search: (Entity, &EditableText),
        focus: Option<Entity>,
    ) -> Result<(), JsValue> {
        let controls = || list.cards.iter().flat_map(HistoryCard::controls);
        if !self
            .actions
            .iter()
            .map(|action| action.entity)
            .eq(controls().map(|(entity, _)| entity))
        {
            let mut previous: HashMap<_, _> = self
                .actions
                .drain(..)
                .map(|action| (action.entity, action))
                .collect();
            for (entity, _) in controls() {
                let action = match previous.remove(&entity) {
                    Some(action) => action,
                    None => BrowserAction::new(document, entity, self.activate.clone())?,
                };
                self.group.append_child(&action.button)?;
                self.actions.push(action);
            }
            for action in previous.into_values() {
                action.button.remove();
            }
        }

        let descriptions = list
            .cards
            .iter()
            .enumerate()
            .flat_map(|(index, card)| card.controls().map(|(_, kind)| (index, card, kind)));
        for (action, (index, card, kind)) in self.actions.iter().zip(descriptions) {
            action.update(card, kind, index)?;
        }

        let value = search.1.value().to_string();
        let value_changed = self.search.value() != value;
        if value_changed {
            self.search.set_value(&value);
        }
        if (value_changed || !has_dom_focus(&self.search)) && !search.1.is_composing() {
            set_browser_selection(&self.search, &value, editor_selection(search.1))?;
        }
        if value.is_empty() {
            self.clear_search.button.set_attribute("hidden", "")?;
        } else {
            self.clear_search.button.remove_attribute("hidden")?;
        }
        let focused = if focus == Some(search.0) {
            Some(self.search.id())
        } else {
            std::iter::once(&self.clear_search)
                .chain(&self.actions)
                .find(|action| Some(action.entity) == focus)
                .map(|action| action.button.id())
        };
        if let Some(id) = focused {
            set_attribute(&self.canvas, "aria-activedescendant", &id)?;
        } else {
            self.canvas.remove_attribute("aria-activedescendant")?;
        }
        Ok(())
    }
}

impl Drop for BrowserHistory {
    fn drop(&mut self) {
        self.group.remove();
        self.search.remove();
        for attr in ["role", "aria-label", "aria-activedescendant", "aria-owns"] {
            let _ = self.canvas.remove_attribute(attr);
        }
    }
}

impl BrowserAction {
    fn new(
        document: &Document,
        entity: Entity,
        activate: Rc<Cell<Option<Entity>>>,
    ) -> Result<Self, JsValue> {
        // Keep keyboard focus on the canvas so winit can route navigation and activation.
        // Assistive technology can also invoke the fallback button's click directly.
        let button = document.create_element("button")?;
        button.set_attribute("type", "button")?;
        button.set_attribute("tabindex", "-1")?;
        button.set_id(&format!("history-action-{}", entity.to_bits()));
        let on_click = Closure::<dyn FnMut(Event)>::new(move |_: Event| activate.set(Some(entity)));
        button.add_event_listener_with_callback("click", on_click.as_ref().unchecked_ref())?;
        Ok(Self {
            entity,
            button,
            _on_click: on_click,
        })
    }

    fn update(
        &self,
        card: &HistoryCard,
        kind: HistoryActionKind,
        index: usize,
    ) -> Result<(), JsValue> {
        set_attribute(
            &self.button,
            "aria-label",
            &action_name(&card.data, kind, index),
        )?;
        let elapsed = elapsed_label(card.data.entry.elapsed.as_secs());
        let mut description = format!("Time played: {elapsed}");
        for date in card
            .dates
            .fields
            .iter()
            .filter_map(|date| date.description())
        {
            description.push_str(". ");
            description.push_str(&date);
        }
        set_attribute(&self.button, "aria-description", &description)
    }
}

fn set_attribute(element: &Element, key: &str, value: &str) -> Result<(), JsValue> {
    if element.get_attribute(key).as_deref() != Some(value) {
        element.set_attribute(key, value)?;
    }
    Ok(())
}

type HistorySearchInput<'w, 's, Text> = Single<'w, 's, (Entity, Text), With<HistorySearch>>;

pub(super) fn accept_search_input(
    browser: NonSend<Option<BrowserHistory>>,
    search: Option<HistorySearchInput<&'static mut EditableText>>,
    mut focus: ResMut<InputFocus>,
    fonts: Option<ResMut<FontCx>>,
    layout: Option<ResMut<LayoutCx>>,
) {
    let (Some(browser), Some(search), Some(mut fonts), Some(mut layout)) =
        (browser.as_ref(), search, fonts, layout)
    else {
        return;
    };
    let (entity, mut search) = search.into_inner();
    if browser.focus_search.replace(false) {
        focus.set(entity, FocusCause::Navigated);
    }
    let last_edit = browser.search_on_blur.take();
    // Selection-only edits have no input event. Read the final selection on blur as well.
    if let Some(edit) = has_dom_focus(&browser.search)
        .then(|| SearchEdit::read(&browser.search))
        .or(last_edit)
    {
        edit.apply(&mut search, &mut fonts, &mut layout);
    }
}

pub(super) fn sync_history(
    list: Option<Single<Ref<HistoryList>>>,
    search: Option<HistorySearchInput<Ref<'static, EditableText>>>,
    clear_search: Option<Single<Entity, With<ClearHistorySearch>>>,
    focus: Res<InputFocus>,
    window: Query<&Window, With<PrimaryWindow>>,
    browser: NonSendMut<Option<BrowserHistory>>,
    mut commands: Commands,
) {
    let browser = browser.into_inner();
    let (Some(list), Some(search), Some(clear_search)) = (list, search, clear_search) else {
        *browser = None;
        return;
    };
    let (search_entity, search) = search.into_inner();
    let result = (|| -> Result<(), JsValue> {
        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return Ok(());
        };
        let created = browser.is_none();
        if created {
            let Ok(window) = window.single() else {
                return Ok(());
            };
            let Some(canvas) =
                document.query_selector(window.canvas.as_deref().unwrap_or("canvas"))?
            else {
                return Ok(());
            };
            *browser = Some(BrowserHistory::new(&document, canvas, *clear_search)?);
        }

        let history = browser.as_mut().unwrap();
        if created || list.is_changed() || search.is_changed() || focus.is_changed() {
            history.sync(&document, &list, (search_entity, &search), focus.get())?;
        }
        if let Some(entity) = history.activate.take() {
            if (entity == *clear_search && search.value() != "")
                || history.actions.iter().any(|action| action.entity == entity)
            {
                commands.trigger(Activate { entity });
            }
        }
        Ok(())
    })();
    if let Err(error) = result {
        *browser = None;
        warn!("Could not update browser History accessibility: {error:?}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[wasm_bindgen_test::wasm_bindgen_test]
    fn browser_search_mirrors_backward_selection_and_caret_moves_without_an_edit() {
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
            include_bytes!("../../../../assets/fonts/OpenSans-Regular.ttf").to_vec(),
        );
        let families = fonts.collection.register_fonts(font.data, None);
        fonts.collection.set_generic_families(
            bevy::text::GenericFontFamily::SansSerif.into(),
            families.into_iter().map(|(family, _)| family),
        );

        browser
            .set_selection_range_with_direction(3, 5, "backward")
            .unwrap();
        SearchEdit::read(&browser).apply(&mut input, &mut fonts, &mut layout);
        assert_eq!(input.value(), "café xyz");
        assert_eq!(editor_selection(&input), (6, 3));
        assert_eq!(input.editor().selected_text(), Some("é "));

        browser.set_selection_range(4, 4).unwrap();
        SearchEdit::read(&browser).apply(&mut input, &mut fonts, &mut layout);
        assert_eq!(editor_selection(&input), (5, 5));
        assert_eq!(byte_index("a😀é", 3), 5);

        browser.set_value("");
        set_browser_selection(&browser, "", editor_selection(&input)).unwrap();
        assert_eq!(browser_selection(&browser, ""), Some((0, 0)));
    }
}
