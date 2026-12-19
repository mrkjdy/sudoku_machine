use bevy::{
    input_focus::InputFocus,
    prelude::*,
    text::{EditableText, FontCx, LayoutCx},
    ui::{ComputedNode, UiGlobalTransform, UiSystems},
    window::PrimaryWindow,
};
use wasm_bindgen::{closure::Closure, JsCast, JsValue};
use web_sys::{Element, KeyboardEvent};

use crate::plugins::common::bundles::{
    dropdown::DropdownList,
    text_input::browser::{control_bounds, touch_primary, BrowserTextInput, TextInputPosition},
};

use super::{NewPuzzleForm, SeedTextInput};

pub(super) fn browser_seed_plugin(app: &mut App) {
    app.init_non_send::<Option<BrowserSeed>>()
        .add_systems(First, accept_seed_input)
        .add_systems(PostUpdate, sync_seed_input.after(UiSystems::PostLayout));
}

struct BrowserSeed {
    canvas: Element,
    input: BrowserTextInput,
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
        let Some(parent) = canvas.parent_element() else {
            return Ok(None);
        };
        let input = BrowserTextInput::new(&document, "new-puzzle-seed", "Seed", "text")?;
        let on_navigation = {
            let forward_navigation = input.navigation_forwarder(canvas.clone());
            Closure::<dyn FnMut(KeyboardEvent)>::new(move |event: KeyboardEvent| {
                if event.is_trusted()
                    && !event.is_composing()
                    && !event.shift_key()
                    && !event.ctrl_key()
                    && !event.alt_key()
                    && !event.meta_key()
                    && matches!(event.key().as_str(), "ArrowUp" | "ArrowDown" | "Escape")
                {
                    if let Err(error) = forward_navigation(&event) {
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
            input,
            _on_navigation: on_navigation,
        }))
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
        let Some(browser) = browser.as_ref() else {
            return Ok(());
        };
        let (seed, node, transform) = seed.into_inner();
        let (form, form_transform) = form.into_inner();
        browser.input.sync(seed)?;
        // The open type menu is drawn above the seed field.
        let position = if dropdown.is_some_and(|visibility| **visibility != Visibility::Hidden) {
            None
        } else {
            control_bounds(&browser.canvas, window, node, transform)
                .zip(control_bounds(
                    &browser.canvas,
                    window,
                    form,
                    form_transform,
                ))
                .and_then(|(input, viewport)| TextInputPosition::new(input, viewport, node))
        };
        browser.input.position(position, seed)
    })();
    if let Err(error) = result {
        *browser = None;
        warn!("Could not update the browser seed field: {error:?}");
    }
}
