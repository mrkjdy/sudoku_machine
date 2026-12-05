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
const CONTROL: &str = "sudoku_machine::plugins::browser_test_ui::UiControl";
const BOUNDS: &str = "sudoku_machine::plugins::browser_test_ui::UiBounds";
const UI_TIMEOUT: Duration = Duration::from_secs(10);
const POLL_INTERVAL: Duration = Duration::from_millis(100);

#[derive(PartialEq)]
struct ControlLocation {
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
        let deadline = Instant::now() + UI_TIMEOUT;
        loop {
            let observed = self
                .brp_request("world.get_resources", json!({ "resource": SCREEN }))
                .await;
            let observed = match observed {
                Ok(result) => {
                    let screen = &result["value"];
                    if screen == expected {
                        return Ok(());
                    }
                    screen.to_string()
                }
                Err(error) => error.to_string(),
            };
            if Instant::now() >= deadline {
                return Err(format!("Expected screen {expected:?}, observed {observed}").into());
            }
            sleep(POLL_INTERVAL).await;
        }
    }

    pub(super) async fn click_control(&self, control: &str) -> Result<()> {
        let mut observed = "no BRP response".to_owned();
        timeout(UI_TIMEOUT, async {
            let mut hovered = None;
            loop {
                match self.control_location(control).await {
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
            format!("Timed out waiting for stable {control:?} bounds. Observed {observed}")
        })??;

        self.driver.action_chain().click().perform().await?;
        Ok(())
    }

    async fn control_location(&self, control: &str) -> Result<ControlLocation> {
        let rows = self
            .brp_request(
                "world.query",
                json!({
                    "data": { "components": [CONTROL, BOUNDS] },
                    "strict": true,
                }),
            )
            .await?;
        let rows = rows.as_array().ok_or("Expected BRP to return query rows")?;
        let mut controls = rows
            .iter()
            .filter(|row| row["components"][CONTROL] == control);
        let target = controls
            .next()
            .filter(|_| controls.next().is_none())
            .ok_or_else(|| {
                let observed: Vec<_> = rows.iter().map(|row| &row["components"][CONTROL]).collect();
                format!("expected one visible {control:?} control with bounds, found {observed:?}")
            })?;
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

        Ok(ControlLocation {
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
