use std::{cell::Cell, collections::HashMap, rc::Rc};

use bevy::{prelude::*, window::PrimaryWindow};
use wasm_bindgen::{closure::Closure, JsCast, JsValue};
use web_sys::{Document, Element, Event};

use super::{
    action_name, browser_copy::BrowserCopy, elapsed_label, Activate, HistoryActionKind,
    HistoryCard, HistoryList, InputFocus,
};

pub(super) struct BrowserHistory {
    canvas: Element,
    group: Element,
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
    fn new(document: &Document, canvas: Element) -> Result<Self, JsValue> {
        let copy = BrowserCopy::new(canvas.clone())?;
        let group = document.create_element("div")?;
        group.set_attribute("role", "group")?;
        group.set_attribute("aria-label", "Saved playthroughs")?;
        canvas.set_attribute("role", "group")?;
        canvas.set_attribute("aria-label", "History")?;
        canvas.append_child(&group)?;
        Ok(Self {
            canvas,
            group,
            actions: Vec::new(),
            activate: Rc::default(),
            copy,
        })
    }

    fn sync(
        &mut self,
        document: &Document,
        list: &HistoryList,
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

        if let Some(action) = self
            .actions
            .iter()
            .find(|action| Some(action.entity) == focus)
        {
            set_attribute(&self.canvas, "aria-activedescendant", &action.button.id())?;
        } else {
            self.canvas.remove_attribute("aria-activedescendant")?;
        }
        Ok(())
    }
}

impl Drop for BrowserHistory {
    fn drop(&mut self) {
        self.group.remove();
        for attr in ["role", "aria-label", "aria-activedescendant"] {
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

pub(super) fn sync_history(
    list: Option<Single<Ref<HistoryList>>>,
    focus: Res<InputFocus>,
    window: Query<&Window, With<PrimaryWindow>>,
    browser: NonSendMut<Option<BrowserHistory>>,
    mut commands: Commands,
) {
    let browser = browser.into_inner();
    let Some(list) = list else {
        *browser = None;
        return;
    };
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
            *browser = Some(BrowserHistory::new(&document, canvas)?);
        }

        let history = browser.as_mut().unwrap();
        if created || list.is_changed() || focus.is_changed() {
            history.sync(&document, &list, focus.get())?;
        }
        if let Some(entity) = history.activate.take() {
            if history.actions.iter().any(|action| action.entity == entity) {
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
