use std::{
    fs::{self, OpenOptions},
    io::ErrorKind,
    net::{Ipv4Addr, TcpListener},
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use reqwest::{redirect::Policy, Client};
use serde_json::{json, Value};
use tokio::{
    process::{Child, Command},
    time::{sleep, timeout, Instant},
};
use xtask::Result;

use crate::game_ui::{
    Game, CELL_POSITION, CELL_VALUE, CHILD_OF, CONTROL, FOCUS, GAME_SEED_LABEL, POLL_INTERVAL,
    SCREEN, SEED_INPUT_VALUE, TEXT, UI_TIMEOUT,
};

const STARTUP_TIMEOUT: Duration = Duration::from_secs(15);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug)]
pub(crate) struct GameNative {
    launch: NativeLaunch,
    child: Child,
    client: Client,
    endpoint: String,
    artifacts: PathBuf,
}

#[derive(Debug)]
struct NativeLaunch {
    repo: PathBuf,
    executable: PathBuf,
    headed: bool,
}

impl NativeLaunch {
    fn spawn(&self, artifacts: &Path) -> Result<(Child, String)> {
        let log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(artifacts.join("game.log"))?;
        let stdout = log.try_clone()?;
        let reservation = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let address = reservation.local_addr()?;
        let mut command = Command::new(&self.executable);
        command
            .current_dir(&self.repo)
            .env("BEVY_ASSET_ROOT", &self.repo)
            .env("SUDOKU_MACHINE_TEST_ARTIFACT_DIR", artifacts)
            .env("SUDOKU_MACHINE_TEST_SAVE_DIR", artifacts.join("save"))
            .env("SUDOKU_MACHINE_TEST_PORT", address.port().to_string())
            .env(
                "SUDOKU_MACHINE_TEST_HEADED",
                if self.headed { "1" } else { "0" },
            )
            .stdin(Stdio::null())
            .stdout(stdout)
            .stderr(log)
            .kill_on_drop(true);
        drop(reservation);
        let child = command
            .spawn()
            .map_err(|error| format!("Could not launch {}: {error}", self.executable.display()))?;
        Ok((child, format!("http://{address}/")))
    }
}

impl GameNative {
    pub(crate) async fn launch(
        repo: &Path,
        executable: &Path,
        artifact_dir: &Path,
        headed: bool,
    ) -> Result<Self> {
        let client = Client::builder()
            .no_proxy()
            .redirect(Policy::none())
            .timeout(REQUEST_TIMEOUT)
            .build()?;
        let artifacts = tempfile::Builder::new()
            .prefix("scenario-")
            .tempdir_in(artifact_dir)?
            .keep();
        let log_path = artifacts.join("game.log");
        let launch = NativeLaunch {
            repo: repo.to_path_buf(),
            executable: executable.to_path_buf(),
            headed,
        };
        let (child, endpoint) = launch.spawn(&artifacts)?;
        let mut game = Self {
            launch,
            child,
            client,
            endpoint,
            artifacts,
        };
        if let Err(error) = game.wait_for_startup().await {
            if let Err(cleanup) = game.close().await {
                eprintln!("Could not clean up the native game: {cleanup}");
            }
            return Err(format!("{error}. Game log at {}", log_path.display()).into());
        }
        Ok(game)
    }

    pub(crate) async fn reopen_game(&mut self) -> Result<()> {
        self.brp_request("test.close_window", Value::Null).await?;
        let status = timeout(STARTUP_TIMEOUT, self.child.wait())
            .await
            .map_err(|_| "Timed out waiting for the native game to exit")??;
        if !status.success() {
            return Err(format!("Native game exited with {status}").into());
        }
        (self.child, self.endpoint) = self.launch.spawn(&self.artifacts)?;
        self.wait_for_startup().await
    }

    pub(crate) fn corrupt_save(&self) -> Result<()> {
        let directory = self.artifacts.join("save/playthroughs");
        fs::create_dir_all(&directory)?;
        fs::write(directory.join("00000000000000000000000000000000.json"), "{")?;
        Ok(())
    }

    pub(crate) fn saved_playthroughs(&self) -> Result<Vec<Value>> {
        let mut records = Vec::new();
        for entry in fs::read_dir(self.artifacts.join("save/playthroughs"))? {
            let path = entry?.path();
            if path
                .extension()
                .is_some_and(|extension| extension == "json")
            {
                records.push(serde_json::from_slice(&fs::read(path)?)?);
            }
        }
        Ok(records)
    }

    async fn wait_for_startup(&mut self) -> Result<()> {
        let deadline = Instant::now() + STARTUP_TIMEOUT;
        loop {
            if let Some(status) = self.child.try_wait()? {
                return Err(format!("Native game exited during startup with {status}").into());
            }
            match self.open().await {
                Ok(()) => return Ok(()),
                Err(error) if Instant::now() >= deadline => {
                    return Err(
                        format!("Native game was not ready at {}: {error}", self.endpoint).into(),
                    );
                }
                Err(_) => sleep(POLL_INTERVAL).await,
            }
        }
    }

    pub(crate) async fn save_snapshot(&self, filename: &str) -> Result<()> {
        let screen = self
            .brp_request("world.get_resources", json!({ "resource": SCREEN }))
            .await?;
        let focus = self
            .brp_request("world.get_resources", json!({ "resource": FOCUS }))
            .await?;
        let seed_field = self.query(&[CONTROL, SEED_INPUT_VALUE], &[]).await?;
        let game_seed = self.query(&[TEXT], &[GAME_SEED_LABEL]).await?;
        let cells = self.query(&[CELL_POSITION], &[]).await?;
        let cell_values = self.query(&[CHILD_OF, TEXT], &[CELL_VALUE]).await?;
        let path = self.artifacts.join(filename);
        let snapshot = json!({
            "screen": screen["value"],
            "focus": focus["value"],
            "seed_field": seed_field,
            "game_seed": game_seed,
            "cells": cells,
            "cell_values": cell_values,
        });
        fs::write(&path, serde_json::to_vec_pretty(&snapshot)?)?;
        eprintln!("UI snapshot saved to {}", path.display());
        Ok(())
    }

    pub(crate) async fn save_screenshot(&self, name: &str) -> Result<()> {
        let path = self.artifacts.join(format!("{name}.png"));
        let error_path = path.with_extension("png.error");
        for old in [&path, &error_path] {
            match fs::remove_file(old) {
                Ok(()) => {}
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        }

        self.brp_request("test.screenshot", json!({ "name": name }))
            .await?;
        let deadline = Instant::now() + UI_TIMEOUT;
        loop {
            if path.try_exists()? {
                eprintln!("Screenshot saved to {}", path.display());
                return Ok(());
            }
            match fs::read_to_string(&error_path) {
                Ok(error) => {
                    return Err(format!("Could not save {}: {error}", path.display()).into());
                }
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
            if Instant::now() >= deadline {
                return Err(format!("Timed out waiting for {}", path.display()).into());
            }
            sleep(POLL_INTERVAL).await;
        }
    }

    pub(crate) async fn save_failure_artifacts(&self, scenario: &str) {
        eprintln!(
            "Game log for {scenario:?} at {}",
            self.artifacts.join("game.log").display()
        );
        if let Err(error) = self.save_snapshot("failure.json").await {
            eprintln!("Could not save UI snapshot for {scenario:?}: {error}");
        }
        if let Err(error) = self.save_screenshot("failure").await {
            eprintln!("Could not save screenshot for {scenario:?}: {error}");
        }
    }

    pub(crate) async fn close(mut self) -> Result<()> {
        if self.child.try_wait()?.is_some() {
            return Ok(());
        }
        self.child.kill().await?;
        Ok(())
    }
}

impl Game for GameNative {
    async fn open(&self) -> Result<()> {
        let pid = self.child.id().ok_or("Native game has already exited")?;
        // The game binds the port after launch. Check that the listener
        // belongs to this child before sending any input.
        let status = self.brp_request("test.status", Value::Null).await?;
        if status["pid"] != json!(pid) {
            return Err(format!("Expected game process {pid}, received {status}").into());
        }
        Ok(())
    }

    async fn type_text(&self, text: &str) -> Result<()> {
        self.brp_request("test.type_text", json!({ "text": text }))
            .await?;
        Ok(())
    }

    async fn set_clipboard_text(&self, text: &str) -> Result<()> {
        self.brp_request("test.set_clipboard_text", json!({ "text": text }))
            .await?;
        Ok(())
    }

    async fn press_paste(&self) -> Result<()> {
        self.brp_request("test.press_paste", Value::Null).await?;
        Ok(())
    }

    async fn press_escape(&self) -> Result<()> {
        self.brp_request("test.press_escape", Value::Null).await?;
        Ok(())
    }

    async fn capture_checkpoint(&self) -> Result<()> {
        self.save_snapshot("checkpoint.json").await?;
        self.save_screenshot("checkpoint").await
    }

    async fn click_target(&self, label: &str, component: &str, value: Value) -> Result<()> {
        let deadline = Instant::now() + UI_TIMEOUT;
        let target = loop {
            match self.target_bounds(label, component, &value).await {
                Ok(target) => break target,
                Err(error) if Instant::now() >= deadline => {
                    return Err(format!(
                        "Timed out waiting for {label:?} bounds. Observed {error}"
                    )
                    .into());
                }
                Err(_) => sleep(POLL_INTERVAL).await,
            }
        };
        let edge = |name: &str| {
            target.bounds[name]
                .as_f64()
                .ok_or_else(|| format!("Missing {name} edge in {label:?} bounds {}", target.bounds))
        };
        let x = (edge("left")? + edge("right")?) / 2.0;
        let y = (edge("top")? + edge("bottom")?) / 2.0;
        self.brp_request("test.click", json!({ "x": x, "y": y }))
            .await?;
        Ok(())
    }

    async fn brp_request(&self, method: &str, params: Value) -> Result<Value> {
        let response: Value = self
            .client
            .post(&self.endpoint)
            .json(&json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        if let Some(error) = response.get("error") {
            return Err(format!("BRP {method}: {error}").into());
        }
        response
            .get("result")
            .cloned()
            .ok_or_else(|| format!("Missing BRP result for {method}: {response}").into())
    }
}
