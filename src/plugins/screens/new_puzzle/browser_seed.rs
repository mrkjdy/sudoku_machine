use bevy::{
    input_focus::InputFocus,
    prelude::*,
    text::{EditableText, FontCx, LayoutCx},
    ui::{ComputedNode, UiGlobalTransform, UiSystems},
    window::PrimaryWindow,
};
use wasm_bindgen::{closure::Closure, JsCast, JsValue};
use web_sys::{Element, HtmlElement, KeyboardEvent};

use crate::plugins::common::bundles::{
    dropdown::DropdownList,
    text_input::browser::{control_bounds, forward_navigation, touch_primary, BrowserTextInput},
};

use super::{NewPuzzleForm, SeedTextInput};

const VIEWPORT_HEIGHT: &str = "--seed-viewport-height";
const VIEWPORT_TOP: &str = "--seed-viewport-top";

pub(super) fn browser_seed_plugin(app: &mut App) {
    app.init_non_send::<Option<BrowserSeed>>()
        .add_systems(First, accept_seed_input)
        .add_systems(PostUpdate, sync_seed_input.after(UiSystems::PostLayout));
}

struct BrowserSeed {
    canvas: Element,
    parent: HtmlElement,
    input: BrowserTextInput,
    visible_viewport: Option<(f64, f64)>,
    _on_navigation: Closure<dyn FnMut(KeyboardEvent)>,
}

impl BrowserSeed {
    fn new(window: &Window) -> Result<Option<Self>, JsValue> {
        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return Ok(None);
        };
        let Some(canvas) = document.query_selector(window.canvas.as_deref().unwrap_or("canvas"))?
        else {
            return Ok(None);
        };
        let Some(parent) = canvas
            .parent_element()
            .and_then(|parent| parent.dyn_into::<HtmlElement>().ok())
        else {
            return Ok(None);
        };
        let input = BrowserTextInput::new(&document, "new-puzzle-seed", "Seed", "text")?;
        let on_navigation = {
            let canvas = canvas.clone();
            Closure::<dyn FnMut(KeyboardEvent)>::new(move |event: KeyboardEvent| {
                if event.is_trusted()
                    && !event.is_composing()
                    && !event.shift_key()
                    && !event.ctrl_key()
                    && !event.alt_key()
                    && !event.meta_key()
                    && matches!(event.key().as_str(), "ArrowUp" | "ArrowDown" | "Escape")
                {
                    if let Err(error) = forward_navigation(&canvas, &event) {
                        warn!("Could not forward seed field navigation: {error:?}");
                    }
                }
            })
        };
        input
            .element
            .add_event_listener_with_callback("keydown", on_navigation.as_ref().unchecked_ref())?;
        parent.append_child(&input.element)?;
        Ok(Some(Self {
            canvas,
            parent,
            input,
            visible_viewport: None,
            _on_navigation: on_navigation,
        }))
    }

    fn sync_viewport(&mut self) -> Result<(), JsValue> {
        let Some(window) = web_sys::window() else {
            return Ok(());
        };
        // The software keyboard can shrink and pan the visual viewport without
        // changing the layout viewport used by dvh. Keep responding through blur
        // until the viewport has recovered, including when Safari dismisses it.
        let layout_height = window.inner_height()?.as_f64().unwrap_or_default();
        let visible = window.visual_viewport().and_then(|viewport| {
            let height = viewport.height();
            (viewport.scale() == 1.0 && height > 0.0 && height + 1.0 < layout_height)
                .then(|| (height, viewport.page_top().max(0.0)))
        });
        if visible != self.visible_viewport {
            if let Some((height, top)) = visible {
                let style = self.parent.style();
                style.set_property(VIEWPORT_HEIGHT, &format!("{height}px"))?;
                style.set_property(VIEWPORT_TOP, &format!("{top}px"))?;
            } else {
                self.clear_viewport()?;
            }
            self.visible_viewport = visible;
        }
        Ok(())
    }

    fn clear_viewport(&self) -> Result<(), JsValue> {
        let style = self.parent.style();
        style.remove_property(VIEWPORT_HEIGHT)?;
        style.remove_property(VIEWPORT_TOP)?;
        Ok(())
    }
}

impl Drop for BrowserSeed {
    fn drop(&mut self) {
        let _ = self.clear_viewport();
    }
}

fn accept_seed_input(
    browser: NonSend<Option<BrowserSeed>>,
    seed: Option<Single<(Entity, &mut EditableText), With<SeedTextInput>>>,
    mut focus: ResMut<InputFocus>,
    fonts: Option<ResMut<FontCx>>,
    layout: Option<ResMut<LayoutCx>>,
) {
    let (Some(browser), Some(seed), Some(mut fonts), Some(mut layout)) =
        (browser.as_ref(), seed, fonts, layout)
    else {
        return;
    };
    let (entity, mut seed) = seed.into_inner();
    browser
        .input
        .accept(entity, &mut seed, &mut focus, &mut fonts, &mut layout);
}

type SeedLayout = (
    &'static EditableText,
    &'static ComputedNode,
    &'static UiGlobalTransform,
);

fn sync_seed_input(
    seed: Option<Single<SeedLayout, With<SeedTextInput>>>,
    form: Option<Single<(&ComputedNode, &UiGlobalTransform), With<NewPuzzleForm>>>,
    dropdown: Option<Single<&Visibility, With<DropdownList>>>,
    window: Query<&Window, With<PrimaryWindow>>,
    browser: NonSendMut<Option<BrowserSeed>>,
    mut direct_touch: Local<Option<bool>>,
) {
    let browser = browser.into_inner();
    let (Some(seed), Some(form), Ok(window)) = (seed, form, window.single()) else {
        *browser = None;
        return;
    };
    let result = (|| -> Result<(), JsValue> {
        if browser.is_none() && *direct_touch.get_or_insert_with(touch_primary) {
            *browser = BrowserSeed::new(window)?;
        }
        let Some(browser) = browser.as_mut() else {
            return Ok(());
        };
        browser.sync_viewport()?;
        let (seed, node, transform) = seed.into_inner();
        let (form, form_transform) = form.into_inner();
        browser.input.sync(seed)?;
        // The open type menu is drawn above the seed field.
        let bounds = if dropdown.is_some_and(|visibility| **visibility != Visibility::Hidden) {
            None
        } else {
            control_bounds(&browser.canvas, window, node, transform)
                .zip(control_bounds(
                    &browser.canvas,
                    window,
                    form,
                    form_transform,
                ))
                .map(|(input, viewport)| input.intersect(viewport))
                .filter(|bounds| !bounds.is_empty())
        };
        browser.input.position(bounds)
    })();
    if let Err(error) = result {
        *browser = None;
        warn!("Could not update the browser seed field: {error:?}");
    }
}
