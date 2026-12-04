use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use serde_json::{json, Value};
use thirtyfour::prelude::*;
use tokio::time::{sleep, Instant};
use xtask::{wasm::browser_integration::BrowserSessionConfig, Result};

const SCREEN: &str =
    "bevy_state::state::resources::State<sudoku_machine::plugins::screens::ScreenState>";
const CONTROL: &str = "sudoku_machine::plugins::browser_test_ui::UiControl";
const BOUNDS: &str = "sudoku_machine::plugins::browser_test_ui::UiBounds";
const SCREEN_TIMEOUT: Duration = Duration::from_secs(10);
const POLL_INTERVAL: Duration = Duration::from_millis(100);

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
        let deadline = Instant::now() + SCREEN_TIMEOUT;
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
                format!("Expected one visible {control:?} control, observed {observed:?}")
            })?;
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
                vec![target["components"][BOUNDS].clone()],
            )
            .await?;
        let (x, y) = position.convert()?;
        self.driver.action_chain().move_to(x, y).perform().await?;
        // Give Bevy a frame to update its hover map before dispatching the press.
        sleep(POLL_INTERVAL).await;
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
