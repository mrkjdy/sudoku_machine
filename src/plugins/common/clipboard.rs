use bevy::prelude::*;
#[cfg(target_family = "wasm")]
use std::cell::{Cell, RefCell};
#[cfg(target_family = "wasm")]
use wasm_bindgen::closure::Closure;
#[cfg(target_family = "wasm")]
use wasm_bindgen::{JsCast, JsValue};
#[cfg(target_family = "wasm")]
use wasm_bindgen_futures::JsFuture;
#[cfg(target_family = "wasm")]
use web_sys::{console, DomException, Event};

#[cfg(not(target_family = "wasm"))]
#[derive(Resource, Default)]
pub struct ClipboardResource {
    native_clipboard: Option<arboard::Clipboard>,
    #[cfg(feature = "native-test-ui")]
    test_paste_text: Option<String>,
}

#[cfg(target_family = "wasm")]
#[derive(Resource, Default)]
pub struct ClipboardResource;

#[cfg(target_family = "wasm")]
type ClipboardEventHandler = Closure<dyn FnMut(Event)>;

#[cfg(target_family = "wasm")]
thread_local! {
    static PENDING_COPY_TEXT: RefCell<Option<String>> = const { RefCell::new(None) };
    static POINTER_LISTENER_REGISTERED: Cell<bool> = const { Cell::new(false) };
    static POINTER_UP_HANDLER: RefCell<Option<ClipboardEventHandler>> = const { RefCell::new(None) };
    static TOUCH_END_HANDLER: RefCell<Option<ClipboardEventHandler>> = const { RefCell::new(None) };
}

impl ClipboardResource {
    #[cfg(not(target_family = "wasm"))]
    fn native_clipboard(&mut self) -> Result<&mut arboard::Clipboard, arboard::Error> {
        match &mut self.native_clipboard {
            Some(clipboard) => Ok(clipboard),
            slot @ None => Ok(slot.insert(arboard::Clipboard::new()?)),
        }
    }

    #[cfg(target_family = "wasm")]
    fn wasm_get_clipboard() -> Result<web_sys::Clipboard, JsValue> {
        let window = web_sys::window().ok_or_else(|| JsValue::from_str("Failed to get window"))?;
        let clipboard = window.navigator().clipboard();
        if clipboard.is_null() || clipboard.is_undefined() {
            return Err(JsValue::from_str("navigator.clipboard unavailable"));
        }
        Ok(clipboard)
    }

    #[cfg(target_family = "wasm")]
    fn ensure_wasm_event_handlers() {
        POINTER_LISTENER_REGISTERED.with(|registered| {
            if registered.get() {
                return;
            }
            registered.set(true);

            let Some(window) = web_sys::window() else {
                console::error_1(&"window unavailable; clipboard pointer fallback disabled".into());
                return;
            };

            let pointer_up = Closure::wrap(Box::new(|_: Event| {
                ClipboardResource::flush_pending_copy();
            }) as Box<dyn FnMut(Event)>);

            if let Err(error) = window
                .add_event_listener_with_callback("pointerup", pointer_up.as_ref().unchecked_ref())
            {
                console::error_2(&"failed to install pointerup handler: ".into(), &error);
            }

            POINTER_UP_HANDLER.with(|slot| {
                slot.borrow_mut().replace(pointer_up);
            });

            let touch_end = Closure::wrap(Box::new(|_: Event| {
                ClipboardResource::flush_pending_copy();
            }) as Box<dyn FnMut(Event)>);

            if let Err(error) = window
                .add_event_listener_with_callback("touchend", touch_end.as_ref().unchecked_ref())
            {
                console::error_2(&"failed to install touchend handler: ".into(), &error);
            }

            TOUCH_END_HANDLER.with(|slot| {
                slot.borrow_mut().replace(touch_end);
            });
        });
    }

    #[cfg(target_family = "wasm")]
    fn flush_pending_copy() {
        PENDING_COPY_TEXT.with(|pending| {
            if let Some(text) = pending.borrow_mut().take() {
                Self::start_clipboard_write(text, false);
            }
        });
    }

    #[cfg(target_family = "wasm")]
    fn start_clipboard_write(text: String, clear_pending_on_success: bool) -> bool {
        let clipboard = match Self::wasm_get_clipboard() {
            Ok(clipboard) => clipboard,
            Err(error) => {
                console::error_2(&"navigator.clipboard unavailable: ".into(), &error);
                return false;
            }
        };

        let promise = clipboard.write_text(&text);
        wasm_bindgen_futures::spawn_local(async move {
            match JsFuture::from(promise).await {
                Ok(_) => {
                    if clear_pending_on_success {
                        PENDING_COPY_TEXT.with(|pending| {
                            let mut pending = pending.borrow_mut();
                            if pending.as_ref().is_some_and(|p| p == &text) {
                                pending.take();
                            }
                        });
                    }
                }
                Err(error) => {
                    let is_not_allowed = error
                        .dyn_ref::<DomException>()
                        .is_some_and(|dom| dom.name() == "NotAllowedError");

                    if clear_pending_on_success && is_not_allowed {
                        // Expected while we wait for the pointer/touch listener to fire.
                        return;
                    }

                    console::error_2(&"clipboard.writeText failed: ".into(), &error);
                }
            }
        });
        true
    }

    #[cfg(target_family = "wasm")]
    fn wasm_write_text(text: String) -> bool {
        Self::ensure_wasm_event_handlers();

        PENDING_COPY_TEXT.with(|pending| {
            *pending.borrow_mut() = Some(text.clone());
        });

        Self::start_clipboard_write(text, true)
    }

    #[cfg(target_family = "wasm")]
    pub(crate) fn wasm_clipboard_available() -> bool {
        match Self::wasm_get_clipboard() {
            Ok(_) => true,
            Err(error) => {
                warn!("Failed to read the browser clipboard: {error:?}");
                false
            }
        }
    }

    /// Returns whether a native copy succeeded or a browser copy was started.
    pub fn copy(&mut self, into_text: impl Into<String>) -> bool {
        let text = into_text.into();

        #[cfg(not(target_family = "wasm"))]
        {
            match self
                .native_clipboard()
                .and_then(|clipboard| clipboard.set_text(text))
            {
                Ok(()) => true,
                Err(error) => {
                    warn!("Failed to write to the system clipboard: {error}");
                    false
                }
            }
        }

        #[cfg(target_family = "wasm")]
        {
            Self::wasm_write_text(text)
        }
    }

    #[cfg(all(not(target_family = "wasm"), feature = "native-test-ui"))]
    pub(in crate::plugins) fn set_test_paste_text(&mut self, text: String) {
        self.test_paste_text = Some(text);
    }

    /// Reads text from the desktop clipboard.
    #[cfg(not(target_family = "wasm"))]
    pub(crate) fn native_read_text(&mut self) -> Option<String> {
        #[cfg(feature = "native-test-ui")]
        if let Some(text) = &self.test_paste_text {
            return Some(text.clone());
        }

        match self
            .native_clipboard()
            .and_then(arboard::Clipboard::get_text)
        {
            Ok(text) => Some(text),
            Err(arboard::Error::ContentNotAvailable) => None,
            Err(error) => {
                warn!("Failed to read the system clipboard: {error}");
                None
            }
        }
    }
}

pub fn clipboard_plugin(app: &mut App) {
    #[cfg(target_family = "wasm")]
    ClipboardResource::ensure_wasm_event_handlers();
    app.init_resource::<ClipboardResource>();
}

#[cfg(all(test, target_family = "wasm"))]
mod tests {
    use super::*;
    use crate::{
        plugins::{
            common::{
                bundles::text_input::{text_input_bundle, text_input_plugin, TextInput},
                theme::{focus::focus_plugin, Theme},
            },
            nav::SeedButton,
            puzzles::ActiveGame,
            screens::{screen_plugin, ScreenState},
        },
        puzzles::{GameSession, PuzzleType},
    };
    use bevy::{
        asset::AssetPlugin,
        input::{
            keyboard::{Key, KeyboardInput},
            ButtonState, InputPlugin,
        },
        input_focus::{FocusCause, InputFocus},
        state::app::StatesPlugin,
        text::{EditableText, EditableTextSystems, TextPlugin},
        ui::widget::update_editable_text_styles,
        ui_widgets::Activate,
    };
    use wasm_bindgen::prelude::wasm_bindgen;
    use wasm_bindgen_test::*;

    #[wasm_bindgen(inline_js = "
        export function reject_first_clipboard_write() {
            const original = Object.getOwnPropertyDescriptor(navigator, 'clipboard');
            const writes = [];
            Object.defineProperty(navigator, 'clipboard', {
                configurable: true,
                value: {
                    readText() {
                        return Promise.resolve('-pasted');
                    },
                    writeText(text) {
                        writes.push(text);
                        return writes.length === 1
                            ? Promise.reject(new DOMException('Test rejection', 'NotAllowedError'))
                            : Promise.resolve();
                    },
                },
            });
            return () => {
                if (original) Object.defineProperty(navigator, 'clipboard', original);
                else delete navigator.clipboard;
                return writes;
            };
        }

        export function next_browser_task() {
            return new Promise(resolve => setTimeout(resolve, 0));
        }

        export function delay_clipboard_read() {
            const original = Object.getOwnPropertyDescriptor(navigator, 'clipboard');
            const writes = [];
            let resolveRead, rejectRead;
            const read = new Promise((resolve, reject) => {
                resolveRead = resolve;
                rejectRead = reject;
            });
            let reads = 0;
            Object.defineProperty(navigator, 'clipboard', {
                configurable: true,
                value: {
                    readText() {
                        reads++;
                        return read;
                    },
                    writeText(text) {
                        writes.push(text);
                        return writes.length === 1
                            ? Promise.reject(new DOMException('Test rejection', 'NotAllowedError'))
                            : Promise.resolve();
                    },
                },
            });
            return {
                resolve(text) { resolveRead(text); },
                reject() { rejectRead(new DOMException('Test rejection', 'NotAllowedError')); },
                writes() { return writes; },
                restore() {
                    if (original) Object.defineProperty(navigator, 'clipboard', original);
                    else delete navigator.clipboard;
                    return reads;
                },
            };
        }
    ")]
    extern "C" {
        fn reject_first_clipboard_write() -> js_sys::Function;
        fn next_browser_task() -> js_sys::Promise;
        fn delay_clipboard_read() -> DelayedClipboardRead;

        type DelayedClipboardRead;
        #[wasm_bindgen(method)]
        fn resolve(this: &DelayedClipboardRead, text: &str);
        #[wasm_bindgen(method)]
        fn reject(this: &DelayedClipboardRead);
        #[wasm_bindgen(method)]
        fn writes(this: &DelayedClipboardRead) -> js_sys::Array;
        #[wasm_bindgen(method)]
        fn restore(this: &DelayedClipboardRead) -> u32;
    }

    #[wasm_bindgen_test]
    async fn copy_behind_paste_captures_text_before_later_edits() {
        let read = delay_clipboard_read();
        let mut app = clipboard_test_app();
        app.add_plugins(text_input_plugin);
        let world = app.world_mut();
        let input = world
            .spawn(text_input_bundle("Random...", 20.0, Node::default()))
            .id();
        world
            .resource_mut::<InputFocus>()
            .set(input, FocusCause::Navigated);
        press_key(&mut app, KeyCode::KeyA, Key::Character("ab".into()));
        press_key(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
        press_key(&mut app, KeyCode::ControlLeft, Key::Control);

        let world = app.world_mut();
        queue_key(
            world,
            KeyCode::KeyV,
            Key::Character("v".into()),
            ButtonState::Pressed,
        );
        queue_key(
            world,
            KeyCode::KeyA,
            Key::Character("a".into()),
            ButtonState::Pressed,
        );
        queue_key(
            world,
            KeyCode::KeyC,
            Key::Character("c".into()),
            ButtonState::Pressed,
        );
        queue_key(
            world,
            KeyCode::ControlLeft,
            Key::Control,
            ButtonState::Released,
        );
        queue_key(
            world,
            KeyCode::KeyX,
            Key::Character("x".into()),
            ButtonState::Pressed,
        );
        app.update();
        JsFuture::from(next_browser_task()).await.unwrap();
        assert_eq!(seed_value(&app, input), "ab");
        assert_eq!(read.writes().length(), 0);

        read.resolve("P");
        JsFuture::from(next_browser_task()).await.unwrap();
        app.update();
        JsFuture::from(next_browser_task()).await.unwrap();
        assert_eq!(seed_value(&app, input), "x");
        let writes = read.writes();
        assert_eq!(writes.length(), 1);
        assert_eq!(writes.get(0).as_string().as_deref(), Some("aPb"));

        web_sys::window()
            .unwrap()
            .dispatch_event(&Event::new("pointerup").unwrap())
            .unwrap();
        JsFuture::from(next_browser_task()).await.unwrap();
        assert_eq!(read.restore(), 1);
        assert_eq!(writes.length(), 2);
        assert_eq!(writes.get(1).as_string().as_deref(), Some("aPb"));
    }

    #[wasm_bindgen_test]
    async fn delayed_paste_preserves_edit_order_and_blocks_early_start() {
        let read = delay_clipboard_read();
        let mut app = clipboard_test_app();
        app.add_plugins((bevy::scene::ScenePlugin, StatesPlugin))
            .insert_state(ScreenState::NewPuzzle)
            .init_resource::<Theme>()
            .add_plugins(screen_plugin);
        app.update();

        let world = app.world_mut();
        let seed = world
            .query_filtered::<Entity, With<TextInput>>()
            .single(world)
            .unwrap();
        world
            .resource_mut::<InputFocus>()
            .set(seed, FocusCause::Navigated);
        press_key(&mut app, KeyCode::KeyA, Key::Character("ab".into()));
        press_key(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);

        // Paste at a|b, then move left and type x while the clipboard is pending.
        press_key(&mut app, KeyCode::KeyV, Key::Paste);
        JsFuture::from(next_browser_task()).await.unwrap();
        press_key(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
        press_key(&mut app, KeyCode::KeyX, Key::Character("x".into()));
        assert_eq!(seed_value(&app, seed), "ab");

        press_key(&mut app, KeyCode::ArrowDown, Key::ArrowDown);
        press_key(&mut app, KeyCode::Enter, Key::Enter);
        assert_eq!(
            app.world().resource::<State<ScreenState>>().get(),
            &ScreenState::NewPuzzle
        );
        assert!(!app.world().contains_resource::<ActiveGame>());

        read.resolve("P");
        JsFuture::from(next_browser_task()).await.unwrap();
        app.update();
        assert_eq!(read.restore(), 1);
        assert_eq!(seed_value(&app, seed), "axPb");

        press_key(&mut app, KeyCode::Enter, Key::Enter);
        assert_eq!(
            app.world().resource::<State<ScreenState>>().get(),
            &ScreenState::Game
        );
        assert_eq!(app.world().resource::<ActiveGame>().seed(), "axPb");
    }

    #[wasm_bindgen_test]
    async fn rejected_paste_preserves_seed_and_allows_typing() {
        let read = delay_clipboard_read();
        let mut app = clipboard_test_app();
        app.add_plugins(text_input_plugin);
        let input = app
            .world_mut()
            .spawn(text_input_bundle("Random...", 20.0, Node::default()))
            .id();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(input, FocusCause::Navigated);
        press_key(
            &mut app,
            KeyCode::KeyE,
            Key::Character("example-seed".into()),
        );
        press_key(&mut app, KeyCode::ControlLeft, Key::Control);
        press_key(&mut app, KeyCode::KeyV, Key::Character("v".into()));
        JsFuture::from(next_browser_task()).await.unwrap();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::ControlLeft);
        press_key(&mut app, KeyCode::KeyX, Key::Character("x".into()));
        assert_eq!(seed_value(&app, input), "example-seed");

        read.reject();
        JsFuture::from(next_browser_task()).await.unwrap();
        app.update();
        assert_eq!(read.restore(), 1);
        assert_eq!(seed_value(&app, input), "example-seedx");
    }

    #[wasm_bindgen_test]
    async fn rejected_copy_retries_on_pointer_up() {
        let restore_clipboard = reject_first_clipboard_write();
        let mut app = clipboard_test_app();
        app.add_plugins(text_input_plugin);
        let world = app.world_mut();
        let input = world
            .spawn(text_input_bundle("Random...", 20.0, Node::default()))
            .id();
        let input_text = world.get::<Children>(input).unwrap()[0];

        press_key(&mut app, KeyCode::KeyX, Key::Character("x".into()));
        assert_eq!(app.world().get::<Text>(input_text).unwrap().0, "Random...");
        assert_eq!(
            app.world().get::<Visibility>(input_text),
            Some(&Visibility::Inherited)
        );
        assert_eq!(seed_value(&app, input), "");

        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(input, FocusCause::Navigated);
        press_key(
            &mut app,
            KeyCode::KeyE,
            Key::Character("example-seed".into()),
        );
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(input));
        assert_eq!(
            app.world().get::<Visibility>(input_text),
            Some(&Visibility::Hidden)
        );
        assert_eq!(seed_value(&app, input), "example-seed");
        press_key(&mut app, KeyCode::ControlLeft, Key::Control);
        press_key(&mut app, KeyCode::KeyC, Key::Character("c".into()));
        JsFuture::from(next_browser_task()).await.unwrap();

        let queued_before_pointer_up = PENDING_COPY_TEXT.with(|pending| pending.borrow().clone());
        let window = web_sys::window().unwrap();
        window
            .dispatch_event(&Event::new("pointerup").unwrap())
            .unwrap();
        JsFuture::from(next_browser_task()).await.unwrap();
        let queued_after_pointer_up = PENDING_COPY_TEXT.with(|pending| pending.borrow().is_some());
        window
            .dispatch_event(&Event::new("touchend").unwrap())
            .unwrap();

        press_key(&mut app, KeyCode::KeyV, Key::Character("v".into()));
        app.update();
        JsFuture::from(next_browser_task()).await.unwrap();
        app.update();
        assert_eq!(seed_value(&app, input), "example-seed-pasted");

        press_key(&mut app, KeyCode::Backspace, Key::Backspace);
        assert_eq!(seed_value(&app, input), "");
        assert_eq!(
            app.world().get::<Visibility>(input_text),
            Some(&Visibility::Hidden)
        );
        press_key(&mut app, KeyCode::Escape, Key::Escape);
        app.world_mut().resource_mut::<InputFocus>().clear();
        app.update();
        assert_eq!(
            app.world().get::<Visibility>(input_text),
            Some(&Visibility::Inherited)
        );
        assert_eq!(seed_value(&app, input), "");

        let writes = restore_clipboard.call0(&JsValue::UNDEFINED).unwrap();
        let writes = writes.dyn_into::<js_sys::Array>().unwrap();
        assert_eq!(queued_before_pointer_up.as_deref(), Some("example-seed"));
        assert!(!queued_after_pointer_up);
        assert_eq!(writes.length(), 2);
        assert_eq!(writes.get(0).as_string().as_deref(), Some("example-seed"));
        assert_eq!(writes.get(1).as_string().as_deref(), Some("example-seed"));
    }

    #[wasm_bindgen_test]
    async fn game_seed_copy_retries_on_pointer_up() {
        let restore_clipboard = reject_first_clipboard_write();
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            bevy::scene::ScenePlugin,
            StatesPlugin,
        ))
        .insert_state(ScreenState::Game)
        .add_plugins(screen_plugin)
        .insert_resource(ActiveGame(GameSession::from_seed(
            PuzzleType::Classic,
            "game-seed".into(),
        )));
        let world = app.world_mut();
        world.run_schedule(StateTransition);
        let copy = world
            .query_filtered::<Entity, With<SeedButton>>()
            .single(world)
            .unwrap();
        world.trigger(Activate { entity: copy });
        JsFuture::from(next_browser_task()).await.unwrap();

        web_sys::window()
            .unwrap()
            .dispatch_event(&Event::new("pointerup").unwrap())
            .unwrap();
        JsFuture::from(next_browser_task()).await.unwrap();
        let writes = restore_clipboard
            .call0(&JsValue::UNDEFINED)
            .unwrap()
            .dyn_into::<js_sys::Array>()
            .unwrap();
        assert_eq!(writes.length(), 2);
        assert_eq!(writes.get(0).as_string().as_deref(), Some("game-seed"));
        assert_eq!(writes.get(1).as_string().as_deref(), Some("game-seed"));
    }

    fn clipboard_test_app() -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            TextPlugin,
            InputPlugin,
            focus_plugin,
        ))
        .add_systems(
            PostUpdate,
            update_editable_text_styles.before(EditableTextSystems),
        );
        app
    }

    fn seed_value(app: &App, input: Entity) -> String {
        app.world()
            .get::<EditableText>(input)
            .unwrap()
            .value()
            .to_string()
    }

    fn press_key(app: &mut App, key_code: KeyCode, logical_key: Key) {
        queue_key(app.world_mut(), key_code, logical_key, ButtonState::Pressed);
        app.update();
    }

    fn queue_key(world: &mut World, key_code: KeyCode, logical_key: Key, state: ButtonState) {
        world.write_message(KeyboardInput {
            key_code,
            logical_key,
            state,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
    }
}
