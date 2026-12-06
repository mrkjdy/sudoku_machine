use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use serde_json::{json, Value};
use thirtyfour::prelude::*;
use tokio::time::{sleep, timeout};
use xtask::{wasm::browser_integration::BrowserSessionConfig, Result};

use crate::game_ui::{wait_for_ui, Game, TargetBounds, POLL_INTERVAL, UI_TIMEOUT};

#[derive(PartialEq)]
struct TargetLocation {
    layout: TargetBounds,
    viewport_center: (i64, i64),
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

    async fn send_keys(&self, keys: impl Into<TypingData>) -> Result<()> {
        self.driver.action_chain().send_keys(keys).perform().await?;
        Ok(())
    }

    async fn target_location(
        &self,
        label: &str,
        component: &str,
        value: &Value,
    ) -> Result<TargetLocation> {
        let layout = self.target_bounds(label, component, value).await?;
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
                vec![layout.bounds.clone()],
            )
            .await?;

        Ok(TargetLocation {
            layout,
            viewport_center: position.convert()?,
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
        let mut observed = "no BRP response".to_owned();
        timeout(UI_TIMEOUT, async {
            let mut hovered = None;
            loop {
                match self.target_location(label, component, &value).await {
                    Ok(target) if hovered.as_ref() == Some(&target) => {
                        return Result::Ok(());
                    }
                    Ok(target) => {
                        observed = format!("bounds {}", target.layout.bounds);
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
