use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use serde_json::{json, Value};
use thirtyfour::prelude::*;
use tokio::time::{sleep, timeout, Instant};
use xtask::{wasm::browser_integration::BrowserSessionConfig, Result};

const SCREEN: &str =
    "bevy_state::state::resources::State<sudoku_machine::plugins::screens::ScreenState>";
const FOCUS: &str = "bevy_input_focus::InputFocus";
const CONTROL: &str = "sudoku_machine::plugins::browser_test_ui::UiControl";
const BOUNDS: &str = "sudoku_machine::plugins::browser_test_ui::UiBounds";
const SEED_INPUT_VALUE: &str = "sudoku_machine::plugins::browser_test_ui::SeedInputValue";
const GAME_SEED_LABEL: &str = "sudoku_machine::plugins::browser_test_ui::GameSeedLabel";
const CELL_POSITION: &str =
    "sudoku_machine::plugins::common::bundles::puzzle_cell::PuzzleCellPosition";
const CELL_VALUE: &str = "sudoku_machine::plugins::common::bundles::puzzle_cell::PuzzleCellValue";
const CHILD_OF: &str = "bevy_ecs::hierarchy::ChildOf";
const TEXT: &str = "bevy_ui::widget::text::Text";
const UI_TIMEOUT: Duration = Duration::from_secs(10);
const POLL_INTERVAL: Duration = Duration::from_millis(100);

#[derive(PartialEq)]
struct TargetLocation {
    entity: u64,
    bounds: Value,
    viewport_center: (i64, i64),
}

#[derive(Debug)]
pub(super) struct GameBrowser {
    driver: WebDriver,
    site_url: String,
    artifacts: PathBuf,
}

impl GameBrowser {
    pub(super) async fn connect(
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

    pub(super) async fn open(&self) -> Result<()> {
        self.driver
            .set_script_timeout(Duration::from_secs(2))
            .await?;
        self.driver.goto(&self.site_url).await?;
        Ok(())
    }

    pub(super) async fn wait_for_screen(&self, expected: &str) -> Result<()> {
        wait_for_ui("screen", json!(expected), async || {
            let result = self
                .brp_request("world.get_resources", json!({ "resource": SCREEN }))
                .await?;
            Ok(result["value"].clone())
        })
        .await
    }

    pub(super) async fn wait_for_game_seed(&self, expected: &str) -> Result<()> {
        wait_for_ui("game seed", json!(expected), async || {
            let rows = self.query(&[TEXT], &[GAME_SEED_LABEL]).await?;
            let [label] = rows.as_slice() else {
                return Err(format!("Expected one game seed label, found {}", rows.len()).into());
            };
            Ok(label["components"][TEXT].clone())
        })
        .await
    }

    pub(super) async fn wait_for_seed_input(&self, expected: &str) -> Result<()> {
        wait_for_ui("seed field", json!(expected), async || {
            let rows = self.query(&[CONTROL, SEED_INPUT_VALUE], &[]).await?;
            let input = matching_row(&rows, CONTROL, &json!("SeedInput"), "seed field")?;
            Ok(input["components"][SEED_INPUT_VALUE].clone())
        })
        .await
    }

    pub(super) async fn reject_clipboard_reads(&self) -> Result<()> {
        self.driver
            .execute(
                r#"
                    Object.defineProperty(navigator, "clipboard", {
                        configurable: true,
                        value: {
                            readAttempts: 0,
                            readText() {
                                this.readAttempts++;
                                return Promise.reject(new DOMException("Test rejection", "NotAllowedError"));
                            },
                        },
                    });
                "#,
                vec![],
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

    pub(super) async fn wait_for_cell_text(
        &self,
        row: usize,
        column: usize,
        expected: &str,
    ) -> Result<()> {
        let position = cell_position(row, column)?;
        let cell = format!("row {row}, column {column}");
        wait_for_ui(&format!("text at {cell}"), json!(expected), async || {
            let cells = self.query(&[CELL_POSITION], &[]).await?;
            let target = matching_row(&cells, CELL_POSITION, &position, &cell)?;
            let values = self.query(&[CHILD_OF, TEXT], &[CELL_VALUE]).await?;
            let value = matching_row(&values, CHILD_OF, &target["entity"], "cell text")?;
            Ok(value["components"][TEXT].clone())
        })
        .await
    }

    pub(super) async fn wait_for_focus_clear(&self) -> Result<()> {
        wait_for_ui("focused entity", Value::Null, async || {
            let result = self
                .brp_request("world.get_resources", json!({ "resource": FOCUS }))
                .await?;
            result
                .pointer("/value/current_focus")
                .cloned()
                .ok_or_else(|| format!("Missing current focus in {result}").into())
        })
        .await
    }

    pub(super) async fn enter_seed(&self, seed: &str) -> Result<()> {
        self.click_control("SeedInput").await?;
        self.type_text(seed).await
    }

    pub(super) async fn type_text(&self, text: &str) -> Result<()> {
        self.send_keys(text).await
    }

    pub(super) async fn press_escape(&self) -> Result<()> {
        self.send_keys(Key::Escape).await
    }

    pub(super) async fn press_paste(&self) -> Result<()> {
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

    async fn send_keys(&self, keys: impl Into<TypingData>) -> Result<()> {
        self.driver.action_chain().send_keys(keys).perform().await?;
        Ok(())
    }

    pub(super) async fn click_control(&self, control: &str) -> Result<()> {
        self.click_target(control, CONTROL, json!(control)).await
    }

    pub(super) async fn click_cell(&self, row: usize, column: usize) -> Result<()> {
        self.click_target(
            &format!("row {row}, column {column}"),
            CELL_POSITION,
            cell_position(row, column)?,
        )
        .await
    }

    async fn click_target(&self, label: &str, component: &str, value: Value) -> Result<()> {
        let mut observed = "no BRP response".to_owned();
        timeout(UI_TIMEOUT, async {
            let mut hovered = None;
            loop {
                match self.target_location(label, component, &value).await {
                    Ok(target) if hovered.as_ref() == Some(&target) => {
                        return Result::Ok(());
                    }
                    Ok(target) => {
                        observed = format!("bounds {}", target.bounds);
                        let (x, y) = target.viewport_center;
                        self.driver.action_chain().move_to(x, y).perform().await?;
                        hovered = Some(target);
                    }
                    Err(error) => {
                        observed = error.to_string();
                        hovered = None;
                    }
                }
                // Let Bevy update its hover map, then confirm the pointer is still over
                // the same target at the same location before pressing.
                sleep(POLL_INTERVAL).await;
            }
        })
        .await
        .map_err(|_| {
            format!("Timed out waiting for stable {label:?} bounds. Observed {observed}")
        })??;

        self.driver.action_chain().click().perform().await?;
        Ok(())
    }

    async fn query(&self, components: &[&str], with: &[&str]) -> Result<Vec<Value>> {
        let rows = self
            .brp_request(
                "world.query",
                json!({
                    "data": { "components": components },
                    "filter": { "with": with },
                    "strict": true,
                }),
            )
            .await?;
        Ok(serde_json::from_value(rows)?)
    }

    async fn target_location(
        &self,
        label: &str,
        component: &str,
        value: &Value,
    ) -> Result<TargetLocation> {
        let rows = self.query(&[component, BOUNDS], &[]).await?;
        let target = matching_row(&rows, component, value, label)?;
        let bounds = &target["components"][BOUNDS];
        let position = self
            .driver
            .execute(
                r#"
                    const [bounds] = arguments;
                    const canvas = document.querySelector("canvas");
                    const rect = canvas.getBoundingClientRect();
                    return [
                        Math.round(rect.left + (bounds.left + bounds.right) / 2 * rect.width / canvas.width),
                        Math.round(rect.top + (bounds.top + bounds.bottom) / 2 * rect.height / canvas.height),
                    ];
                "#,
                vec![bounds.clone()],
            )
            .await?;

        Ok(TargetLocation {
            entity: target["entity"].as_u64().ok_or("Missing entity ID")?,
            bounds: bounds.clone(),
            viewport_center: position.convert()?,
        })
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

    pub(super) async fn screenshot(&self, filename: &str) -> Result<()> {
        let path = self.artifacts.join(filename);
        self.driver.screenshot(&path).await?;
        eprintln!("Screenshot saved to {}", path.display());
        Ok(())
    }

    pub(super) async fn close(self) -> Result<()> {
        self.driver.quit().await?;
        Ok(())
    }
}

fn cell_position(row: usize, column: usize) -> Result<Value> {
    let row = row.checked_sub(1).ok_or("Row numbers start at 1")?;
    let col = column.checked_sub(1).ok_or("Column numbers start at 1")?;
    Ok(json!({ "row": row, "col": col }))
}

fn matching_row<'a>(
    rows: &'a [Value],
    component: &str,
    expected: &Value,
    label: &str,
) -> Result<&'a Value> {
    let mut matches = rows
        .iter()
        .filter(|row| &row["components"][component] == expected);
    matches
        .next()
        .filter(|_| matches.next().is_none())
        .ok_or_else(|| format!("Expected exactly one match for {label:?} with {expected}").into())
}

async fn wait_for_ui(
    label: &str,
    expected: Value,
    mut read: impl AsyncFnMut() -> Result<Value>,
) -> Result<()> {
    let deadline = Instant::now() + UI_TIMEOUT;
    loop {
        let observed = match read().await {
            Ok(value) if value == expected => return Ok(()),
            Ok(value) => value.to_string(),
            Err(error) => error.to_string(),
        };
        if Instant::now() >= deadline {
            return Err(format!("Expected {label} to be {expected}, observed {observed}").into());
        }
        sleep(POLL_INTERVAL).await;
    }
}
