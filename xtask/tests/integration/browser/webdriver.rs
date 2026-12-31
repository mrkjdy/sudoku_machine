use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use serde_json::{json, Value};
use thirtyfour::prelude::*;
use tokio::time::{sleep, timeout};
use xtask::{wasm::browser_integration::BrowserSessionConfig, Result};

use crate::game_ui::{
    cell_position, wait_for_ui, Game, TargetBounds, CELL_POSITION, CONTROL, FOCUS, POLL_INTERVAL,
    UI_TIMEOUT,
};

enum PointerKind {
    Mouse,
    Touch,
}

#[derive(PartialEq)]
struct TargetLocation {
    layout: TargetBounds,
    viewport_center: (i64, i64),
}

#[derive(Debug)]
struct Bounds {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

#[derive(Debug)]
pub(crate) struct GameBrowser {
    driver: WebDriver,
    site_url: String,
    artifacts: PathBuf,
}

impl GameBrowser {
    pub(crate) async fn connect(
        config: &BrowserSessionConfig,
        artifact_dir: &Path,
        headed: bool,
    ) -> Result<Self> {
        let chrome = config
            .chrome
            .to_str()
            .ok_or("Chrome path must be valid UTF-8")?;
        let mut caps = DesiredCapabilities::chrome();
        caps.set_binary(chrome)?;
        caps.add_arg("--enable-unsafe-webgpu")?;
        caps.add_arg("--window-size=1024,900")?;
        if !headed {
            caps.add_arg("--headless=new")?;
            #[cfg(target_os = "linux")]
            {
                // The WebGPU canvas needs a Vulkan backend even on GPU-less runners.
                caps.add_arg("--use-angle=swiftshader")?;
                caps.add_arg("--enable-unsafe-swiftshader")?;
                caps.add_arg("--use-vulkan=swiftshader")?;
                caps.add_arg("--enable-features=Vulkan")?;
                if std::env::var_os("GITHUB_ACTIONS").is_some() {
                    // Ubuntu's AppArmor profile does not cover the downloaded Chrome.
                    caps.add_arg("--no-sandbox")?;
                }
            }
        }
        let artifacts = tempfile::Builder::new()
            .prefix("scenario-")
            .tempdir_in(artifact_dir)?;
        let driver = WebDriver::builder(&config.driver_url, caps)
            .request_timeout(Duration::from_secs(30))
            .await?;
        Ok(Self {
            driver,
            site_url: config.site_url.clone(),
            artifacts: artifacts.keep(),
        })
    }

    pub(super) async fn reject_clipboard_reads(&self) -> Result<()> {
        self.mock_clipboard_reads(None).await
    }

    pub(crate) async fn reopen_game(&self) -> Result<()> {
        let original = self.driver.window().await?;
        let replacement = self.driver.new_tab().await?;
        self.driver.switch_to_window(original).await?;
        self.driver.close_window().await?;
        self.driver.switch_to_window(replacement).await?;
        self.open().await
    }

    pub(crate) async fn corrupt_save(&self) -> Result<()> {
        self.playthrough_store(true).await?;
        Ok(())
    }

    pub(crate) async fn saved_playthroughs(&self) -> Result<Vec<Value>> {
        Ok(serde_json::from_value(
            self.playthrough_store(false).await?,
        )?)
    }

    async fn playthrough_store(&self, corrupt: bool) -> Result<Value> {
        let response = self
            .driver
            .execute_async(
                r#"
                    const [corrupt, done] = arguments;
                    const open = indexedDB.open('sudoku-machine', 1);
                    open.onupgradeneeded = () => open.result.createObjectStore('playthroughs');
                    open.onerror = () => done({error: String(open.error)});
                    open.onsuccess = () => {
                        const db = open.result;
                        const tx = db.transaction('playthroughs', corrupt ? 'readwrite' : 'readonly');
                        const store = tx.objectStore('playthroughs');
                        const request = corrupt
                            ? store.put('{', '00000000000000000000000000000000')
                            : store.getAll();
                        tx.onabort = () => {
                            db.close();
                            done({error: String(tx.error)});
                        };
                        tx.oncomplete = () => {
                            db.close();
                            done({records: corrupt ? [] : request.result.map(json => JSON.parse(json))});
                        };
                    };
                "#,
                vec![json!(corrupt)],
            )
            .await?;
        let response = response.json();
        if let Some(error) = response["error"].as_str() {
            return Err(error.to_owned().into());
        }
        Ok(response["records"].clone())
    }

    async fn mock_clipboard_reads(&self, text: Option<&str>) -> Result<()> {
        self.driver
            .execute(
                r#"
                    const [text] = arguments;
                    Object.defineProperty(navigator, "clipboard", {
                        configurable: true,
                        value: {
                            readAttempts: 0,
                            async readText() {
                                this.readAttempts++;
                                if (text === null) {
                                    throw new DOMException("Test rejection", "NotAllowedError");
                                }
                                return text;
                            },
                        },
                    });
                "#,
                vec![json!(text)],
            )
            .await?;
        Ok(())
    }

    pub(super) async fn wait_for_clipboard_read(&self) -> Result<()> {
        wait_for_ui("clipboard read attempts", json!(1), async || {
            let result = self
                .driver
                .execute("return navigator.clipboard.readAttempts;", vec![])
                .await?;
            Ok(result.json().clone())
        })
        .await
    }

    pub(super) async fn mock_clipboard_writes(&self, trusted_event: Option<&str>) -> Result<()> {
        self.driver
            .execute(
                r#"
                const [trustedEvent] = arguments;
                const announcement = document.querySelector('[role="status"][aria-live="polite"]');
                if (announcement) announcement.textContent = "";
                let finishWrite;
                const completion = new Promise(resolve => { finishWrite = resolve; });
                Object.defineProperty(navigator, "clipboard", {
                    configurable: true,
                    value: {
                        writes: [],
                        finishWrite,
                        async writeText(text) {
                            this.writes.push(text);
                            if (!trustedEvent) {
                                throw new DOMException("Test rejection", "SecurityError");
                            }
                            if (window.event?.type !== trustedEvent || !window.event.isTrusted) {
                                throw new DOMException(`Clipboard write requires a trusted ${trustedEvent}`, "NotAllowedError");
                            }
                            await completion;
                        },
                    },
                });
            "#,
            vec![json!(trusted_event)],
            )
            .await?;
        Ok(())
    }

    pub(super) async fn finish_clipboard_write(&self) -> Result<()> {
        self.driver
            .execute("navigator.clipboard.finishWrite();", vec![])
            .await?;
        Ok(())
    }

    pub(super) async fn wait_for_clipboard_writes(&self, count: usize) -> Result<()> {
        wait_for_ui("clipboard write count", json!(count), async || {
            let result = self
                .driver
                .execute("return navigator.clipboard.writes.length;", vec![])
                .await?;
            Ok(result.json().clone())
        })
        .await
    }

    pub(super) async fn touch_history_copy(&self, index: usize, drag: bool) -> Result<()> {
        self.touch_control(
            "History copy button",
            &json!({"HistoryCopySeed": index}),
            drag,
        )
        .await
    }

    pub(super) async fn touch_puzzle_info_button(&self, control: &str, drag: bool) -> Result<()> {
        self.touch_control(control, &json!(control), drag).await
    }

    pub(super) async fn scroll_new_puzzle_form(&self) -> Result<()> {
        let form = self.control_bounds("NewPuzzleForm").await?;
        let canvas: [f64; 4] = self
            .driver
            .execute(
                r#"
                    const canvas = document.querySelector("canvas");
                    const rect = canvas.getBoundingClientRect();
                    return [rect.left, rect.top, rect.width / canvas.width, rect.height / canvas.height];
                "#,
                vec![],
            )
            .await?
            .convert()?;
        let [left, top, sx, sy] = canvas;
        let x = (left + (form.left + form.right) / 2.0 * sx).round() as i64;
        let from = (top + (form.bottom - 12.0) * sy).round() as i64;
        let to = (top + (form.top + 12.0) * sy).round() as i64;
        self.touch_at(x, from, &[to]).await
    }

    pub(super) async fn touch_new_puzzle_control(&self, control: &str, drag: bool) -> Result<()> {
        self.touch_control(control, &json!(control), drag).await
    }

    pub(super) async fn wait_for_start_at_form_top(&self) -> Result<()> {
        wait_for_ui(
            "Start aligned with the top of the New Puzzle form",
            json!(true),
            async || {
                let form = self.control_bounds("NewPuzzleForm").await?;
                let start = self.control_bounds("Start").await?;
                Ok(json!((start.top - form.top).abs() <= 2.0))
            },
        )
        .await
    }

    pub(super) async fn wait_for_new_puzzle_control_fit(
        &self,
        control: &str,
        fits: bool,
    ) -> Result<()> {
        wait_for_ui(
            &format!("{control} fits in the New Puzzle form"),
            json!(fits),
            async || {
                let form = self.control_bounds("NewPuzzleForm").await?;
                let target = self.control_bounds(control).await?;
                let canvas_height: f64 = self
                    .driver
                    .execute("return document.querySelector('canvas').height;", vec![])
                    .await?
                    .convert()?;
                Ok(json!(
                    target.top >= form.top - 1.0
                        && target.bottom <= form.bottom.min(canvas_height) + 1.0
                ))
            },
        )
        .await
    }

    pub(super) async fn emulate_touch_input(&self) -> Result<()> {
        self.driver
            .cdp()
            .send_raw(
                "Emulation.setTouchEmulationEnabled",
                json!({"enabled": true}),
            )
            .await?;
        wait_for_ui("coarse primary pointer", json!(true), async || {
            let matches = self
                .driver
                .execute("return matchMedia('(pointer: coarse)').matches", vec![])
                .await?;
            Ok(matches.json().clone())
        })
        .await
    }

    pub(super) async fn simulate_large_viewport(&self, height: u32) -> Result<()> {
        self.driver
            .execute(
                r#"
                const root = document.documentElement;
                if (getComputedStyle(root).getPropertyValue('--game-height').trim() !== '100lvh') {
                    throw new Error('The landscape canvas did not use 100lvh');
                }
                // Chrome emulation has no retractable toolbar. Simulate the larger height.
                const style = document.createElement('style');
                style.textContent = `@media (orientation: landscape) {
                    :root { --game-height: ${arguments[0]}px; }
                }`;
                document.head.append(style);
            "#,
                vec![json!(height)],
            )
            .await?;
        wait_for_ui("full height of the large canvas", json!(height), async || {
            let response = self.driver.execute(
                "return Math.round(document.querySelector('canvas')?.getBoundingClientRect().height);",
                vec![],
            ).await?;
            Ok(response.json().clone())
        }).await
    }

    pub(super) async fn wait_for_portrait_canvas(&self) -> Result<()> {
        wait_for_ui(
            "full-width dynamic portrait canvas",
            json!(true),
            async || {
                let response = self
                    .driver
                    .execute(
                        r#"
                    const root = document.documentElement;
                    const canvas = document.querySelector('canvas')?.getBoundingClientRect();
                    const height = getComputedStyle(root).getPropertyValue('--game-height').trim();
                    return !!canvas && height === '100dvh' && Math.abs(canvas.left) <= 1
                        && Math.abs(canvas.right - root.clientWidth) <= 1
                        && Math.abs(canvas.height - innerHeight) <= 1;
                "#,
                        vec![],
                    )
                    .await?;
                Ok(response.json().clone())
            },
        )
        .await
    }

    pub(super) async fn wait_for_centered_canvas(&self) -> Result<()> {
        wait_for_ui(
            "equal space on both sides of the canvas",
            json!(true),
            async || {
                let [left, right]: [f64; 2] = self
                    .driver
                    .execute(
                        r#"
                    const canvas = document.querySelector('canvas').getBoundingClientRect();
                    return [canvas.left, document.documentElement.clientWidth - canvas.right];
                "#,
                        vec![],
                    )
                    .await?
                    .convert()?;
                if left <= 0.0 || (left - right).abs() > 1.0 {
                    return Err(
                        format!("Left gutter is {left}px, right gutter is {right}px").into(),
                    );
                }
                Ok(json!(true))
            },
        )
        .await
    }

    pub(super) async fn scroll_browser_page(&self, upward: bool, left: bool) -> Result<()> {
        let [x, bottom, top]: [i64; 3] = self.driver.execute(
            r#"
                const canvas = document.querySelector('canvas').getBoundingClientRect();
                const viewport = document.documentElement;
                const x = arguments[0] ? canvas.left / 2 : (viewport.clientWidth + canvas.right) / 2;
                return [Math.round(x),
                    Math.round(viewport.clientHeight * 0.9), Math.round(viewport.clientHeight * 0.1)];
            "#,
            vec![json!(left)],
        ).await?.convert()?;
        let (start, end) = if upward { (bottom, top) } else { (top, bottom) };
        let moves =
            std::array::from_fn::<_, 8, _>(|index| start + (end - start) * (index as i64 + 1) / 8);
        self.touch_at(x, start, &moves).await
    }

    pub(super) async fn wait_for_canvas_edge(&self, bottom: bool) -> Result<()> {
        wait_for_ui("scrolled canvas edge", json!(true), async || {
            let [scroll_top, canvas_bottom, viewport_height]: [f64; 3] = self.driver.execute(
                "return [scrollY, document.querySelector('canvas').getBoundingClientRect().bottom, innerHeight];",
                vec![],
            ).await?.convert()?;
            let reached = if bottom {
                scroll_top > 0.0 && canvas_bottom <= viewport_height + 1.0
            } else {
                scroll_top <= 1.0
            };
            if !reached {
                return Err(format!(
                    "Page scrolled {scroll_top}px, canvas ends at {canvas_bottom}px, viewport is {viewport_height}px tall"
                ).into());
            }
            Ok(json!(true))
        }).await
    }

    pub(super) async fn simulate_keyboard_viewport(&self, height: u32, top: u32) -> Result<()> {
        self.driver
            .execute(
                r#"
                    const [height, top] = arguments;
                    Object.defineProperties(visualViewport, {
                        height: {value: height, configurable: true},
                        offsetTop: {value: top, configurable: true},
                        pageTop: {value: scrollY + top, configurable: true},
                    });
                "#,
                vec![json!(height), json!(top)],
            )
            .await?;
        Ok(())
    }

    pub(super) async fn restore_visual_viewport(&self) -> Result<()> {
        self.driver
            .execute(
                "for (const key of ['height', 'offsetTop', 'pageTop']) delete visualViewport[key];",
                vec![],
            )
            .await?;
        Ok(())
    }

    pub(super) async fn simulate_safe_area(&self, top: u32, bottom: u32) -> Result<()> {
        self.driver
            .execute(
                r#"
                const style = document.documentElement.style;
                style.setProperty('--safe-top', `${arguments[0]}px`);
                style.setProperty('--safe-bottom', `${arguments[1]}px`);
                "#,
                vec![json!(top), json!(bottom)],
            )
            .await?;
        Ok(())
    }

    pub(super) async fn wait_for_canvas_viewport(
        &self,
        height: Option<u32>,
        top: u32,
    ) -> Result<()> {
        wait_for_ui(
            "canvas height and top offset",
            json!({"heightDelta": 0, "top": top}),
            async || {
                let bounds = self
                    .driver
                    .execute(
                        r#"
                        const rect = document.querySelector('canvas').getBoundingClientRect();
                        return {heightDelta: Math.round(rect.height - (arguments[0] ?? innerHeight)),
                            top: Math.round(rect.top)};
                        "#,
                        vec![json!(height)],
                    )
                    .await?;
                Ok(bounds.json().clone())
            },
        )
        .await
    }

    pub(super) async fn wait_for_visible_browser_input(&self, id: &str) -> Result<()> {
        wait_for_ui(
            &format!("focused browser input {id} fits above the keyboard"),
            json!(true),
            async || {
                let visible = self
                    .driver
                    .execute(
                        r#"
                    const input = document.getElementById(arguments[0]);
                    const rect = input?.getBoundingClientRect();
                    const { height, offsetTop } = visualViewport;
                    return input === document.activeElement && !!rect
                        && getComputedStyle(input).opacity === '0'
                        && rect.height >= Math.min(43, height - 1) && rect.top >= offsetTop - 1
                        && rect.bottom <= offsetTop + height + 1;
                "#,
                        vec![json!(id)],
                    )
                    .await?;
                Ok(visible.json().clone())
            },
        )
        .await
    }

    pub(super) async fn tap_beside_text_field(&self, id: &str) -> Result<()> {
        let [x, y] = self
            .driver
            .execute(
                r#"
                    const canvas = document.querySelector('canvas');
                    const field = document.getElementById(arguments[0]).getBoundingClientRect();
                    const x = Math.floor(canvas.getBoundingClientRect().right - 3);
                    const y = Math.floor(field.top + field.height / 2);
                    if (document.elementFromPoint(x, y) !== canvas) {
                        throw new Error('Expected blank canvas beside the text field');
                    }
                    return [x, y];
                "#,
                vec![json!(id)],
            )
            .await?
            .convert::<[i64; 2]>()?;
        self.touch_at(x, y, &[]).await
    }

    pub(super) async fn touch_seed_text(&self, gesture: &str) -> Result<()> {
        let [x, y] = self
            .driver
            .execute(
                r#"
                    const input = document.getElementById('new-puzzle-seed');
                    const rect = input.getBoundingClientRect();
                    const x = Math.ceil(rect.left) + 2;
                    const y = Math.floor(rect.top + rect.height / 2);
                    if (document.elementFromPoint(x, y) !== input || document.activeElement !== input) {
                        throw new Error('Expected a visible, focused Seed field');
                    }
                    if (arguments[0]) {
                        // Suppress native scrolling so the drag still has a cancelable touchend.
                        const preventScroll = event => event.preventDefault();
                        input.addEventListener('touchmove', preventScroll, { passive: false });
                        input.addEventListener('touchend', () => {
                            input.removeEventListener('touchmove', preventScroll);
                        }, { once: true });
                    }
                    input.setSelectionRange(input.value.length, input.value.length);
                    window.seedTouchResult = null;
                    const selection = () => [input.selectionStart, input.selectionEnd];
                    let before;
                    // Observe selection around the game's listener, before native default handling.
                    input.addEventListener('touchend', () => { before = selection(); },
                        { capture: true, once: true });
                    input.addEventListener('touchend', event => {
                        const after = selection();
                        const preservesSelection = before[0] === after[0] && before[1] === after[1];
                        window.seedTouchResult = {
                            placesCaret: !preservesSelection && after[0] === 0 && after[1] === 0,
                            preservesSelection,
                            prevented: event.defaultPrevented,
                            cancelable: event.cancelable,
                            trusted: event.isTrusted,
                        };
                    }, { once: true });
                    return [x, y];
                "#,
                vec![json!(gesture == "drag away from and back to")],
            )
            .await?
            .convert::<[i64; 2]>()?;
        match gesture {
            "tap at" => self.touch_at(x, y, &[]).await,
            "drag away from and back to" => self.touch_at(x, y, &[y - 30, y]).await,
            "hold at" => {
                self.touch_at_with_hold(x, y, &[], Duration::from_millis(700))
                    .await
            }
            _ => Err(format!("Unknown Seed gesture: {gesture}").into()),
        }
    }

    pub(super) async fn wait_for_seed_touch_result(&self, places_caret: bool) -> Result<()> {
        wait_for_ui(
            "effect of the Seed touch on the DOM selection",
            json!({"placesCaret": places_caret, "preservesSelection": !places_caret,
                "prevented": places_caret, "cancelable": true, "trusted": true}),
            async || {
                let result = self
                    .driver
                    .execute("return window.seedTouchResult;", vec![])
                    .await?;
                Ok(result.json().clone())
            },
        )
        .await
    }

    pub(super) async fn wait_for_text_focus(
        &self,
        id: &str,
        control: &str,
        expected: bool,
    ) -> Result<()> {
        wait_for_ui(
            &format!("browser and game focus on {control}"),
            json!({"browser": expected, "game": expected}),
            async || {
                let browser = self
                    .driver
                    .execute("return document.activeElement?.id;", vec![])
                    .await?;
                let focus = self
                    .brp_request("world.get_resources", json!({ "resource": FOCUS }))
                    .await?;
                let rows = self.query(&[CONTROL], &[]).await?;
                let game_focused = rows.iter().any(|row| {
                    row["components"][CONTROL] == control
                        && row["entity"] == focus["value"]["current_focus"]
                });
                Ok(json!({"browser": browser.json() == id, "game": game_focused}))
            },
        )
        .await
    }

    pub(super) async fn wait_for_puzzle_info(&self, seed: &str) -> Result<()> {
        self.driver
            .cdp()
            .send_raw("Accessibility.enable", ())
            .await?;
        let expected = json!({
            "modal": true,
            "board_hidden": true,
            "close": true,
            "copy": true,
            "rules": true,
            "seed": true,
            "created": true,
            "last_played": true,
            "elapsed": true,
        });
        wait_for_ui("accessible Puzzle info dialog", expected, async || {
            let nodes = self.accessibility_nodes().await?;
            let dialog = nodes
                .iter()
                .find(|node| {
                    node["ignored"] == false
                        && node["role"]["value"] == "dialog"
                        && node["name"]["value"] == "Puzzle info"
                })
                .ok_or("Chrome did not expose the Puzzle info dialog")?;
            let button = |name: &str| {
                accessible_children(&nodes, dialog, "button")
                    .any(|child| child["name"]["value"] == name)
            };
            let text = |predicate: &dyn Fn(&str) -> bool| {
                nodes.iter().any(|node| {
                    node["ignored"] == false
                        && node["role"]["value"] == "StaticText"
                        && node["name"]["value"].as_str().is_some_and(predicate)
                })
            };
            Ok(json!({
                "modal": ax_property(dialog, "modal").and_then(|value| value["value"].as_bool()),
                "board_hidden": sudoku_grid(&nodes).is_none(),
                "close": button("Close"),
                "copy": button(&format!("Copy seed {seed}")),
                "rules": text(&|value| value.contains("row, column, and 3x3 box")),
                "seed": text(&|value| value == "Seed"),
                "created": text(&|value| value == "Created"),
                "last_played": text(&|value| value == "Last played"),
                "elapsed": text(&|value| value == "Elapsed time"),
            }))
        })
        .await
    }

    pub(super) async fn tap_history_search(&self) -> Result<()> {
        self.touch_control("History search field", &json!("HistorySearch"), false)
            .await?;
        self.wait_for_history_search_focus().await
    }

    pub(super) async fn tap_history_clear_search(&self) -> Result<()> {
        self.touch_control("History clear button", &json!("HistoryClearSearch"), false)
            .await?;
        self.wait_for_history_search_focus().await?;
        wait_for_ui("cleared History search input", json!(""), async || {
            let result = self
                .driver
                .execute(
                    "return document.getElementById('history-search')?.value;",
                    vec![],
                )
                .await?;
            Ok(result.json().clone())
        })
        .await
    }

    async fn wait_for_history_search_focus(&self) -> Result<()> {
        wait_for_ui(
            "focused browser search input",
            json!("history-search"),
            async || {
                let result = self
                    .driver
                    .execute("return document.activeElement.id;", vec![])
                    .await?;
                Ok(result.json().clone())
            },
        )
        .await
    }

    async fn touch_control(&self, label: &str, control: &Value, drag: bool) -> Result<()> {
        self.touch_target(label, CONTROL, control, drag).await
    }

    pub(super) async fn touch_cell(&self, row: usize, column: usize) -> Result<()> {
        self.touch_target(
            &format!("row {row}, column {column}"),
            CELL_POSITION,
            &cell_position(row, column)?,
            false,
        )
        .await
    }

    pub(super) async fn touch_pad_key(&self, label: &str) -> Result<()> {
        let control = if label == "backspace" {
            json!("ErasePuzzleEntry")
        } else {
            json!({"NumberPadDigit": label.parse::<u8>()?})
        };
        self.touch_control(label, &control, false).await
    }

    pub(super) async fn touch_pad_mode(&self) -> Result<()> {
        self.touch_control("number pad mode", &json!("NumberPadMode"), false)
            .await
    }

    pub(super) async fn wait_for_pad_mode(&self, pressed: bool) -> Result<()> {
        self.driver
            .cdp()
            .send_raw("Accessibility.enable", ())
            .await?;
        let expected = if pressed { "true" } else { "false" };
        wait_for_ui("Mark candidates toggle", json!(expected), async || {
            let nodes = self.accessibility_nodes().await?;
            let toggle = nodes
                .iter()
                .find(|node| {
                    node["ignored"] == false
                        && node["role"]["value"] == "button"
                        && node["name"]["value"] == "Mark candidates"
                })
                .ok_or("Chrome did not expose the Mark candidates toggle")?;
            Ok(ax_property(toggle, "pressed")
                .map_or(Value::Null, |property| property["value"].clone()))
        })
        .await
    }

    pub(super) async fn activate_accessible_pad_key(&self, label: &str) -> Result<()> {
        self.driver
            .execute(
                r#"
                    const button = [...document.querySelectorAll('[aria-label="Number pad"] [role="button"]')]
                        .find(button => button.textContent === arguments[0]);
                    if (!button || button.getAttribute("aria-disabled") === "true") {
                        throw new Error("Number pad button is unavailable");
                    }
                    const focused = document.activeElement;
                    button.focus();
                    if (document.activeElement !== focused) throw new Error("Number pad button took focus");
                    button.click();
                "#,
                vec![json!(label)],
            )
            .await?;
        Ok(())
    }

    async fn touch_target(
        &self,
        label: &str,
        component: &str,
        value: &Value,
        drag: bool,
    ) -> Result<()> {
        let (x, y) = self
            .wait_for_target(label, component, value, PointerKind::Touch)
            .await?;
        let moves = [y - 30, y];
        self.touch_at(x, y, if drag { &moves } else { &[] }).await
    }

    async fn touch_at(&self, x: i64, y: i64, moves: &[i64]) -> Result<()> {
        self.touch_at_with_hold(x, y, moves, Duration::ZERO).await
    }

    async fn touch_at_with_hold(
        &self,
        x: i64,
        y: i64,
        moves: &[i64],
        hold: Duration,
    ) -> Result<()> {
        let cdp = self.driver.cdp();
        cdp.send_raw(
            "Input.dispatchTouchEvent",
            json!({"type": "touchStart", "touchPoints": [{"x": x, "y": y}]}),
        )
        .await?;
        for y in moves {
            cdp.send_raw(
                "Input.dispatchTouchEvent",
                json!({"type": "touchMove", "touchPoints": [{"x": x, "y": y}]}),
            )
            .await?;
        }
        if !hold.is_zero() {
            sleep(hold).await;
        }
        cdp.send_raw(
            "Input.dispatchTouchEvent",
            json!({"type": "touchEnd", "touchPoints": []}),
        )
        .await?;
        Ok(())
    }

    pub(super) async fn wait_for_clipboard_write(
        &self,
        seed: &str,
        announcement: &str,
    ) -> Result<()> {
        wait_for_ui("clipboard write and accessible feedback", json!({"writes": [seed], "announcement": announcement}), async || {
            let result = self.driver.execute(
                r#"
                    return {
                        writes: navigator.clipboard.writes,
                        announcement: document.querySelector('[role="status"][aria-live="polite"]')?.textContent,
                    };
                "#,
                vec![],
            ).await?;
            Ok(result.json().clone())
        }).await
    }

    pub(super) async fn send_keys(&self, keys: impl Into<TypingData>) -> Result<()> {
        self.driver.action_chain().send_keys(keys).perform().await?;
        Ok(())
    }

    pub(super) async fn press_shift_tab(&self) -> Result<()> {
        self.driver
            .action_chain()
            .key_down(Key::Shift)
            .send_keys(Key::Tab)
            .key_up(Key::Shift)
            .perform()
            .await?;
        Ok(())
    }

    pub(super) async fn wait_for_puzzle_info_focus(&self, label: &str) -> Result<()> {
        wait_for_ui("focused Puzzle info control", json!(label), async || {
            let response = self.driver.execute(
                r#"
                    const focused = document.activeElement;
                    if (focused?.tagName !== 'CANVAS') return null;
                    const control = document.getElementById(focused.getAttribute('aria-activedescendant'));
                    return control?.closest('[role="dialog"]') ? control.textContent : null;
                "#,
                vec![],
            ).await?;
            Ok(response.json().clone())
        }).await
    }

    pub(super) async fn resize_viewport(&self, width: u32, height: u32) -> Result<()> {
        self.set_viewport(width, height, false).await?;
        self.wait_for_viewport_size(width, height).await
    }

    pub(super) async fn emulate_phone(&self, width: u32, height: u32) -> Result<()> {
        self.set_viewport(width, height, true).await?;
        self.emulate_touch_input().await
    }

    async fn set_viewport(&self, width: u32, height: u32, mobile: bool) -> Result<()> {
        self.driver
            .cdp()
            .send_raw(
                "Emulation.setDeviceMetricsOverride",
                json!({ "width": width, "height": height, "deviceScaleFactor": 0, "mobile": mobile }),
            )
            .await?;
        Ok(())
    }

    pub(super) async fn wait_for_viewport_size(&self, width: u32, height: u32) -> Result<()> {
        wait_for_ui("browser viewport", json!([width, height]), async || {
            let size = self
                .driver
                .execute("return [innerWidth, innerHeight];", vec![])
                .await?;
            Ok(size.json().clone())
        })
        .await
    }

    pub(super) async fn focus_puzzle_info_dom_button(&self, label: &str) -> Result<()> {
        wait_for_ui("focused HTML Puzzle info button", json!(true), async || {
            let response = self
                .driver
                .execute(
                    r#"
                    const control = [...document.querySelectorAll('[role="dialog"] button')]
                        .find(button => button.textContent === arguments[0]);
                    control?.focus();
                    return !!control && document.activeElement === control;
                "#,
                    vec![json!(label)],
                )
                .await?;
            Ok(response.json().clone())
        })
        .await
    }

    pub(super) async fn wait_for_puzzle_info_dom_focus(&self, label: &str) -> Result<()> {
        wait_for_ui(
            "matching HTML and game focus in Puzzle info",
            json!(label),
            async || {
                let response = self
                    .driver
                    .execute(
                        r#"
                    const active = document.activeElement;
                    const canvas = document.querySelector('canvas');
                    const mirrored = canvas?.getAttribute('aria-activedescendant');
                    return active?.matches('[role="dialog"] button') && active.id === mirrored
                        ? active.textContent : null;
                "#,
                        vec![],
                    )
                    .await?;
                Ok(response.json().clone())
            },
        )
        .await
    }

    async fn control_bounds(&self, control: &str) -> Result<Bounds> {
        self.bounds(control, &json!(control)).await
    }

    async fn bounds(&self, label: &str, control: &Value) -> Result<Bounds> {
        let target = self.target_bounds(label, CONTROL, control).await?;
        let [Some(left), Some(top), Some(right), Some(bottom)] =
            ["left", "top", "right", "bottom"].map(|edge| target.bounds[edge].as_f64())
        else {
            return Err(format!("Invalid {label} bounds: {}", target.bounds).into());
        };
        Ok(Bounds {
            left,
            top,
            right,
            bottom,
        })
    }

    pub(super) async fn wait_for_controls_in_canvas(&self, controls: &[&str]) -> Result<()> {
        wait_for_ui("menu controls inside the canvas", json!(true), async || {
            let [width, height]: [f64; 2] = self
                .driver
                .execute(
                    "const canvas = document.querySelector('canvas'); return [canvas.width, canvas.height];",
                    vec![],
                )
                .await?
                .convert()?;
            for control in controls {
                let bounds = self.control_bounds(control).await?;
                if bounds.left < -1.0 || bounds.top < -1.0
                    || bounds.right > width + 1.0 || bounds.bottom > height + 1.0
                {
                    return Err(format!("{control} at {bounds:?} exceeds the {width}×{height} canvas").into());
                }
            }
            Ok(json!(true))
        })
        .await
    }

    pub(super) async fn wait_for_board_fit(&self, wrapped: bool, alongside: bool) -> Result<()> {
        wait_for_ui("board and number pad fit below the Game header", json!(true), async || {
            let [canvas_width, canvas_height, scale]: [f64; 3] = self.driver.execute(
                r#"
                    const canvas = document.querySelector("canvas");
                    return [canvas.width, canvas.height, canvas.width / canvas.getBoundingClientRect().width];
                "#,
                vec![],
            ).await?.convert()?;
            let pause = self.control_bounds("Pause").await?;
            let info = self.control_bounds("PuzzleInfo").await?;
            let timer = self.control_bounds("GameTimer").await?;
            let board = self.control_bounds("PuzzleBoard").await?;
            let one = self.bounds("1", &json!({"NumberPadDigit": 1})).await?;
            let erase = self.control_bounds("ErasePuzzleEntry").await?;
            let toggle = self.control_bounds("NumberPadMode").await?;

            // Bounds use physical pixels. Pause's left inset is the game's gutter.
            let gutter = pause.left;
            let pad_width = erase.right - one.left;
            let pad_height = erase.bottom - toggle.top;
            let gap = 12.0 * scale;
            let available_width = canvas_width - 2.0 * gutter;
            let available_height = canvas_height - board.top - gutter;
            let expected_side = if alongside {
                (available_width - pad_width - gap).min(available_height)
            } else {
                available_width.min(available_height - pad_height - gap)
            }
            .min(680.0 * scale);
            let width = board.right - board.left;
            let height = board.bottom - board.top;
            let pad_fits = if alongside {
                (one.left - board.right - gap).abs() <= 1.0
                    && (toggle.top - board.top).abs() <= 1.0
            } else {
                (toggle.top - board.bottom - gap).abs() <= 1.0
            };
            if (info.top >= pause.bottom) == wrapped
                && board.top >= pause.bottom.max(info.bottom).max(timer.bottom)
                && board.left >= gutter - 1.0
                && board.right <= canvas_width - gutter + 1.0
                && board.bottom <= canvas_height - gutter + 1.0
                && pad_fits
                && one.left >= gutter - 1.0
                && erase.right <= canvas_width - gutter + 1.0
                && erase.bottom <= canvas_height - gutter + 1.0
                && (one.top - toggle.bottom - 6.0 * scale).abs() <= 1.0
                && one.right - one.left >= 44.0 * scale - 1.0
                && erase.bottom - erase.top >= 44.0 * scale - 1.0
                && (width - height).abs() <= 1.0
                && (width - expected_side).abs() <= 1.0
            {
                Ok(json!(true))
            } else {
                Err(format!(
                    "{width}×{height} board {board:?} and pad from {one:?} to {erase:?} in a {canvas_width}×{canvas_height} canvas, expected a {expected_side}px square below a {} header and within the {gutter}px gutter. Pause {pause:?}, Puzzle info {info:?}, timer {timer:?}",
                    if wrapped { "wrapped" } else { "single-row" },
                ).into())
            }
        })
        .await
    }

    pub(super) async fn wait_for_landscape_board(&self, expected_side: u32) -> Result<()> {
        wait_for_ui("board and controls fit side by side", json!(true), async || {
            let [width, height, scale]: [f64; 3] = self.driver.execute(
                r#"
                    const canvas = document.querySelector("canvas");
                    return [canvas.width, canvas.height, canvas.width / canvas.getBoundingClientRect().width];
                "#,
                vec![],
            ).await?.convert()?;
            let board = self.control_bounds("PuzzleBoard").await?;
            let pause = self.control_bounds("Pause").await?;
            let info = self.control_bounds("PuzzleInfo").await?;
            let timer = self.control_bounds("GameTimer").await?;
            let one = self.bounds("1", &json!({"NumberPadDigit": 1})).await?;
            let erase = self.control_bounds("ErasePuzzleEntry").await?;
            let toggle = self.control_bounds("NumberPadMode").await?;
            let side = (board.right - board.left) / scale;
            let board_height = (board.bottom - board.top) / scale;
            let visible = |bounds: &Bounds| {
                bounds.left >= 0.0 && bounds.right <= width
                    && bounds.top >= 0.0 && bounds.bottom <= height
            };
            if (side - f64::from(expected_side)).abs() > 1.0
                || (side - board_height).abs() > 1.0
                || !visible(&board)
                || [&pause, &info, &timer, &one, &erase, &toggle].into_iter().any(|control| {
                    !visible(control) || control.left < board.right
                })
                || [&pause, &info, &one, &erase].into_iter().any(|control| {
                    control.right - control.left < 44.0 * scale - 1.0
                        || control.bottom - control.top < 44.0 * scale - 1.0
                })
                || toggle.top < pause.bottom.max(info.bottom).max(timer.bottom)
                || (one.top - toggle.bottom - 6.0 * scale).abs() > 1.0
            {
                return Err(format!(
                    "Expected a {expected_side}px square board beside its controls. Got a {side}×{board_height}px board at {board:?} in a {width}×{height} canvas with Pause {pause:?}, Puzzle info {info:?}, timer {timer:?}, 1 {one:?}, and Erase {erase:?}"
                ).into());
            }
            Ok(json!(true))
        }).await
    }

    pub(super) async fn wait_for_pad_to_match_cells(&self) -> Result<()> {
        wait_for_ui("number pad keys match board cell size", json!(true), async || {
            let board = self.control_bounds("PuzzleBoard").await?;
            let one = self.bounds("1", &json!({"NumberPadDigit": 1})).await?;
            let erase = self.control_bounds("ErasePuzzleEntry").await?;
            let cell_size = (board.right - board.left) / 9.0;
            for (label, key) in [("1", one), ("backspace", erase)] {
                let width = key.right - key.left;
                let height = key.bottom - key.top;
                if (width - cell_size).abs() > 1.0 || (height - cell_size).abs() > 1.0 {
                    return Err(format!(
                        "Expected the {label} key to match a {cell_size}px board cell, got {width}×{height}px"
                    )
                    .into());
                }
            }
            Ok(json!(true))
        })
        .await
    }

    pub(super) async fn wait_for_accessible_pad(&self, enabled: bool) -> Result<()> {
        self.driver
            .cdp()
            .send_raw("Accessibility.enable", ())
            .await?;
        let expected: Vec<_> = (1..=9)
            .map(|digit| digit.to_string())
            .chain(["Erase cell".to_owned()])
            .map(|label| json!([label, enabled]))
            .collect();
        wait_for_ui(
            "accessible number pad buttons",
            json!(expected),
            async || {
                let nodes = self.accessibility_nodes().await?;
                let pad = nodes
                    .iter()
                    .find(|node| {
                        node["ignored"] == false
                            && node["role"]["value"] == "group"
                            && node["name"]["value"] == "Number pad"
                    })
                    .ok_or("Chrome did not expose the number pad")?;
                let buttons: Vec<_> = accessible_children(&nodes, pad, "button")
                    .filter(|button| button["name"]["value"] != "Mark candidates")
                    .map(|button| {
                        let disabled = ax_property(button, "disabled")
                            .and_then(|value| value["value"].as_bool())
                            .unwrap_or(false);
                        json!([button["name"]["value"], !disabled])
                    })
                    .collect();
                Ok(json!(buttons))
            },
        )
        .await
    }

    pub(super) async fn wait_for_accessible_grid(&self, rows: usize, cols: usize) -> Result<()> {
        self.driver
            .cdp()
            .send_raw("Accessibility.enable", ())
            .await?;
        wait_for_ui(
            "accessible Sudoku grid row widths",
            json!(vec![cols; rows]),
            async || {
                let nodes = self.accessibility_nodes().await?;
                let grid = sudoku_grid(&nodes).ok_or("Chrome did not expose a Sudoku grid")?;
                let row_widths: Vec<_> = accessible_children(&nodes, grid, "row")
                    .map(|row| accessible_children(&nodes, row, "gridcell").count())
                    .collect();
                Ok(json!(row_widths))
            },
        )
        .await
    }

    pub(super) async fn wait_for_accessible_cell(
        &self,
        expected: Option<(&str, bool)>,
    ) -> Result<()> {
        let expected = expected.map(
            |(name, read_only)| json!({ "role": "gridcell", "name": name, "read_only": read_only }),
        );
        wait_for_ui(
            "active cell in Chrome's accessibility tree",
            json!(expected),
            async || {
                let nodes = self.accessibility_nodes().await?;
                let grid = sudoku_grid(&nodes).ok_or("Chrome did not expose a Sudoku grid")?;
                if ax_property(grid, "focused").and_then(|value| value["value"].as_bool())
                    != Some(true)
                {
                    return Err("The accessible Sudoku grid does not have browser focus".into());
                }
                let Some(active) = ax_property(grid, "activedescendant") else {
                    return Ok(Value::Null);
                };
                let id = active
                    .pointer("/relatedNodes/0/backendDOMNodeId")
                    .and_then(Value::as_u64)
                    .ok_or("Chrome did not report a node ID for the active descendant")?;
                let cell = nodes
                    .iter()
                    .find(|node| {
                        node["ignored"] == false && node["backendDOMNodeId"].as_u64() == Some(id)
                    })
                    .ok_or(
                        "Chrome did not expose the active descendant in the accessibility tree",
                    )?;
                Ok(json!({
                    "role": cell["role"]["value"],
                    "name": cell["name"]["value"],
                    "read_only": ax_property(cell, "readonly")
                        .and_then(|value| value["value"].as_bool())
                        .unwrap_or(false),
                }))
            },
        )
        .await
    }

    pub(super) async fn wait_for_accessible_grid_to_close(&self) -> Result<()> {
        wait_for_ui("accessible Sudoku grid present", json!(false), async || {
            Ok(json!(
                sudoku_grid(&self.accessibility_nodes().await?).is_some()
            ))
        })
        .await
    }

    pub(super) async fn wait_for_accessible_puzzle_info_opener(&self) -> Result<()> {
        self.driver
            .cdp()
            .send_raw("Accessibility.enable", ())
            .await?;
        wait_for_ui(
            "Puzzle info button in Chrome's accessibility tree",
            json!(true),
            async || {
                let nodes = self.accessibility_nodes().await?;
                Ok(json!(nodes.iter().any(|node| {
                    node["ignored"] == false
                        && node["role"]["value"] == "button"
                        && node["name"]["value"] == "Puzzle info"
                        && ax_property(node, "focused")
                            .and_then(|property| property["value"].as_bool())
                            == Some(true)
                })))
            },
        )
        .await
    }

    pub(super) async fn wait_for_accessible_history_action(
        &self,
        name: &str,
        focused: bool,
    ) -> Result<()> {
        self.driver
            .cdp()
            .send_raw("Accessibility.enable", ())
            .await?;
        wait_for_ui(
            "History button in Chrome's accessibility tree",
            json!(name),
            async || {
                let nodes = self.accessibility_nodes().await?;
                let history = nodes
                    .iter()
                    .find(|node| {
                        node["ignored"] == false
                            && node["role"]["value"] == "group"
                            && node["name"]["value"] == "History"
                    })
                    .ok_or("Chrome did not expose the History canvas")?;
                let action = nodes
                    .iter()
                    .find(|node| {
                        node["ignored"] == false
                            && node["role"]["value"] == "button"
                            && node["name"]["value"] == name
                    })
                    .ok_or("Chrome did not expose the History action as a button")?;
                if focused {
                    let id = ax_property(history, "activedescendant")
                        .and_then(|active| active.pointer("/relatedNodes/0/backendDOMNodeId"));
                    if id != action.get("backendDOMNodeId") {
                        return Err(
                            "History does not expose the button as its active descendant".into(),
                        );
                    }
                }
                Ok(action["name"]["value"].clone())
            },
        )
        .await
    }

    async fn accessibility_nodes(&self) -> Result<Vec<Value>> {
        let mut tree = self
            .driver
            .cdp()
            .send_raw("Accessibility.getFullAXTree", ())
            .await?;
        Ok(serde_json::from_value(tree["nodes"].take())?)
    }

    async fn wait_for_target(
        &self,
        label: &str,
        component: &str,
        value: &Value,
        pointer: PointerKind,
    ) -> Result<(i64, i64)> {
        let mut observed = "no BRP response".to_owned();
        timeout(UI_TIMEOUT, async {
            let mut previous = None;
            loop {
                match self.target_location(label, component, value).await {
                    Ok(target) if previous.as_ref() == Some(&target) => {
                        return Result::Ok(target.viewport_center);
                    }
                    Ok(target) => {
                        observed = format!("bounds {}", target.layout.bounds);
                        if matches!(pointer, PointerKind::Mouse) {
                            let (x, y) = target.viewport_center;
                            self.driver.action_chain().move_to(x, y).perform().await?;
                        }
                        previous = Some(target);
                    }
                    Err(error) => {
                        observed = error.to_string();
                        previous = None;
                    }
                }
                // Confirm the same entity and position across layout updates. Only a
                // mouse needs to hover first so Bevy can update its hover map.
                sleep(POLL_INTERVAL).await;
            }
        })
        .await
        .map_err(|_| {
            format!("Timed out waiting for stable {label:?} bounds. Observed {observed}")
        })?
    }

    async fn target_location(
        &self,
        label: &str,
        component: &str,
        value: &Value,
    ) -> Result<TargetLocation> {
        let layout = self.target_bounds(label, component, value).await?;
        let [x, y, width, height]: [i64; 4] = self
            .driver
            .execute(
                r#"
                    const [bounds] = arguments;
                    const canvas = document.querySelector("canvas");
                    const rect = canvas.getBoundingClientRect();
                    return [
                        Math.round(rect.left + (bounds.left + bounds.right) / 2 * rect.width / canvas.width),
                        Math.round(rect.top + (bounds.top + bounds.bottom) / 2 * rect.height / canvas.height),
                        innerWidth, innerHeight,
                    ];
                "#,
                vec![layout.bounds.clone()],
            )
            .await?
            .convert()?;

        // Chrome can resize before Bevy publishes bounds for the new viewport.
        // Wait for fresh coordinates instead of moving to an off-screen point.
        if !(0..width).contains(&x) || !(0..height).contains(&y) {
            return Err(format!(
                "center ({x}, {y}) outside {width}x{height} viewport, bounds {}",
                layout.bounds
            )
            .into());
        }

        Ok(TargetLocation {
            layout,
            viewport_center: (x, y),
        })
    }

    pub(crate) async fn screenshot(&self, filename: &str) -> Result<()> {
        let path = self.artifacts.join(filename);
        self.driver.screenshot(&path).await?;
        eprintln!("Screenshot saved to {}", path.display());
        Ok(())
    }

    pub(crate) async fn save_failure_artifacts(&self, scenario: &str) {
        if let Err(error) = self.screenshot("failure.png").await {
            eprintln!("Could not save screenshot for {scenario:?}: {error}");
        }
    }

    pub(crate) async fn close(self) -> Result<()> {
        self.driver.quit().await?;
        Ok(())
    }
}

fn sudoku_grid(nodes: &[Value]) -> Option<&Value> {
    nodes.iter().find(|node| {
        node["ignored"] == false
            && node["role"]["value"] == "grid"
            && node["name"]["value"] == "Sudoku board"
    })
}

fn accessible_children<'a>(
    nodes: &'a [Value],
    parent: &'a Value,
    role: &'a str,
) -> impl Iterator<Item = &'a Value> {
    nodes.iter().filter(move |node| {
        node["ignored"] == false
            && node["parentId"] == parent["nodeId"]
            && node["role"]["value"] == role
    })
}

fn ax_property<'a>(node: &'a Value, name: &str) -> Option<&'a Value> {
    node["properties"]
        .as_array()?
        .iter()
        .find(|property| property["name"] == name)?
        .get("value")
}

impl Game for GameBrowser {
    async fn open(&self) -> Result<()> {
        self.driver
            .set_script_timeout(Duration::from_secs(2))
            .await?;
        self.driver.goto(&self.site_url).await?;
        Ok(())
    }

    async fn type_text(&self, text: &str) -> Result<()> {
        self.send_keys(text).await
    }

    async fn set_clipboard_text(&self, text: &str) -> Result<()> {
        self.mock_clipboard_reads(Some(text)).await
    }

    async fn press_paste(&self) -> Result<()> {
        let modifier = char::from(if cfg!(target_os = "macos") {
            Key::Meta
        } else {
            Key::Control
        });
        self.driver
            .action_chain()
            .key_down(modifier)
            .send_keys("v")
            .key_up(modifier)
            .perform()
            .await?;
        Ok(())
    }

    async fn press_escape(&self) -> Result<()> {
        self.send_keys(Key::Escape).await
    }

    async fn capture_checkpoint(&self) -> Result<()> {
        self.screenshot("checkpoint.png").await
    }

    async fn click_target(&self, label: &str, component: &str, value: Value) -> Result<()> {
        self.wait_for_target(label, component, &value, PointerKind::Mouse)
            .await?;
        self.driver.action_chain().click().perform().await?;
        Ok(())
    }

    async fn brp_request(&self, method: &str, params: Value) -> Result<Value> {
        let response = self
            .driver
            .execute_async(
                r#"
                    const [method, params, done] = arguments;
                    import("/sudoku_machine.js")
                        .then(({ brpRequest }) => brpRequest(method, params))
                        .then(result => done({ result }), error => done({ error: String(error) }));
                "#,
                vec![json!(method), params],
            )
            .await?;
        let response = response.json();
        if let Some(error) = response["error"].as_str() {
            return Err(error.to_owned().into());
        }
        response
            .get("result")
            .cloned()
            .ok_or_else(|| "Missing BRP result".into())
    }
}
