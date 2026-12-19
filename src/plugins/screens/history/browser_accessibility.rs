use std::{cell::Cell, collections::HashMap, rc::Rc};

use bevy::{
    prelude::*,
    text::{EditableText, FontCx, LayoutCx},
    window::PrimaryWindow,
};
use wasm_bindgen::{closure::Closure, JsCast, JsValue};
use web_sys::{Document, Element, Event};

use crate::plugins::common::bundles::text_input::browser::{
    position_touch_control, set_attribute, touch_primary, BrowserTextInput, TextInputPosition,
};

use super::{
    action_name, browser_copy::BrowserCopy, elapsed_label, Activate, ClearHistorySearch,
    HistoryActionKind, HistoryCard, HistoryList, HistorySearch, InputFocus, CLEAR_SEARCH_LABEL,
    SEARCH_LABEL,
};

pub(super) struct BrowserHistory {
    pub(super) canvas: Element,
    group: Element,
    search: BrowserTextInput,
    pub(super) direct_touch: bool,
    clear_search: BrowserAction,
    _on_clear_press: Option<Closure<dyn FnMut(Event)>>,
    actions: Vec<BrowserAction>,
    activate: Rc<Cell<Option<Entity>>>,
    pub(super) copy: BrowserCopy,
}

struct BrowserAction {
    entity: Entity,
    button: Element,
    _on_click: Closure<dyn FnMut(Event)>,
}

impl BrowserHistory {
    fn new(document: &Document, canvas: Element, clear: Entity) -> Result<Self, JsValue> {
        let group = document.create_element("div")?;
        group.set_attribute("role", "group")?;
        group.set_attribute("aria-label", "Saved playthroughs")?;
        let activate = Rc::new(Cell::new(None));
        let search = BrowserTextInput::new(document, "history-search", SEARCH_LABEL, "search")?;
        let copy = BrowserCopy::new(canvas.clone(), &search)?;
        let direct_touch = touch_primary();
        let clear_search = {
            let clear_input = search.clear_action();
            let activate = activate.clone();
            BrowserAction::new(document, clear, move |_| {
                if direct_touch {
                    clear_input();
                } else {
                    activate.set(Some(clear));
                }
            })?
        };
        clear_search
            .button
            .set_attribute("aria-label", CLEAR_SEARCH_LABEL)?;
        clear_search.button.set_attribute("hidden", "")?;
        let parent = canvas
            .parent_element()
            .ok_or_else(|| JsValue::from_str("History canvas is detached"))?;
        let mut owned = search.element.id();
        let on_clear_press = if direct_touch {
            let on_press = Closure::<dyn FnMut(Event)>::new(|event: Event| event.prevent_default());
            clear_search.button.add_event_listener_with_callback(
                "pointerdown",
                on_press.as_ref().unchecked_ref(),
            )?;
            parent.append_child(&clear_search.button)?;
            owned.push(' ');
            owned.push_str(&clear_search.button.id());
            Some(on_press)
        } else {
            group.append_child(&clear_search.button)?;
            None
        };
        canvas.set_attribute("role", "group")?;
        canvas.set_attribute("aria-label", "History")?;
        canvas.set_attribute("aria-owns", &owned)?;
        canvas.append_child(&group)?;
        parent.append_child(&search.element)?;
        Ok(Self {
            canvas,
            group,
            search,
            clear_search,
            direct_touch,
            _on_clear_press: on_clear_press,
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
                    None => {
                        let activate = self.activate.clone();
                        BrowserAction::new(document, entity, move |_| activate.set(Some(entity)))?
                    }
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

        self.search.sync(search.1)?;
        if search.1.value() == "" {
            self.clear_search.button.set_attribute("hidden", "")?;
        } else {
            self.clear_search.button.remove_attribute("hidden")?;
        }
        let focused = if focus == Some(search.0) {
            Some(self.search.element.id())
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

    pub(super) fn position_inputs(
        &self,
        mut search: Option<TextInputPosition>,
        editor: &EditableText,
        clear: Option<Rect>,
    ) -> Result<(), JsValue> {
        if let Some(clear) = clear {
            position_touch_control(&self.clear_search.button, clear)?;
            if let Some(search) = &mut search {
                search.bounds.max.x = clear.min.x;
            }
        } else {
            set_attribute(
                &self.clear_search.button,
                "style",
                "position:fixed;opacity:0;pointer-events:none",
            )?;
        }
        self.search.position(search, editor)
    }
}

impl Drop for BrowserHistory {
    fn drop(&mut self) {
        self.group.remove();
        self.clear_search.button.remove();
        for attr in ["role", "aria-label", "aria-activedescendant", "aria-owns"] {
            let _ = self.canvas.remove_attribute(attr);
        }
    }
}

impl BrowserAction {
    fn new(
        document: &Document,
        entity: Entity,
        on_click: impl FnMut(Event) + 'static,
    ) -> Result<Self, JsValue> {
        // Keep keyboard focus on the canvas so winit can route navigation and activation.
        // Assistive technology can also invoke the fallback button's click directly.
        let button = document.create_element("button")?;
        button.set_attribute("type", "button")?;
        button.set_attribute("tabindex", "-1")?;
        button.set_id(&format!("history-action-{}", entity.to_bits()));
        let on_click = Closure::<dyn FnMut(Event)>::new(on_click);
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
    browser
        .search
        .accept(entity, &mut search, &mut focus, &mut fonts, &mut layout);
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
