mod browser;

use std::{fs, path::Path};

use cucumber::{cli, event::ScenarioFinished, given, then, when, writer::Stats, World};
use xtask::{wasm::browser_integration, Result};

use self::browser::GameBrowser;

#[derive(clap::Args)]
struct BrowserOptions {
    /// Show the Chrome window while the scenarios run.
    #[arg(long)]
    headed: bool,
}

#[derive(Debug, Default, World)]
struct BrowserWorld {
    browser: Option<GameBrowser>,
}

impl BrowserWorld {
    fn browser(&self) -> &GameBrowser {
        self.browser.as_ref().expect("the scenario has a browser")
    }
}

#[given("the game is open on Home")]
async fn open_home(world: &mut BrowserWorld) -> Result<()> {
    let browser = world.browser();
    browser.open().await?;
    browser.wait_for_screen("Home").await
}

#[when("I choose New Puzzle")]
async fn choose_new_puzzle(world: &mut BrowserWorld) -> Result<()> {
    world.browser().click_control("NewPuzzle").await
}

#[then("the New Puzzle screen is shown")]
async fn see_new_puzzle(world: &mut BrowserWorld) -> Result<()> {
    world.browser().wait_for_screen("NewPuzzle").await
}

#[given("the New Puzzle screen is open")]
async fn open_new_puzzle(world: &mut BrowserWorld) -> Result<()> {
    open_home(world).await?;
    choose_new_puzzle(world).await?;
    see_new_puzzle(world).await
}

#[when(expr = "I enter the seed {string}")]
async fn enter_seed(world: &mut BrowserWorld, seed: String) -> Result<()> {
    world.browser().enter_seed(&seed).await
}

#[given(expr = "I have entered the seed {string}")]
async fn setup_seed(world: &mut BrowserWorld, seed: String) -> Result<()> {
    let browser = world.browser();
    browser.enter_seed(&seed).await?;
    browser.wait_for_seed_input(&seed).await
}

#[given("the browser rejects clipboard reads")]
async fn reject_clipboard_reads(world: &mut BrowserWorld) -> Result<()> {
    world.browser().reject_clipboard_reads().await
}

#[when("I press Paste")]
async fn press_paste(world: &mut BrowserWorld) -> Result<()> {
    world.browser().press_paste().await
}

#[then("the browser attempted to read the clipboard once")]
async fn see_clipboard_read(world: &mut BrowserWorld) -> Result<()> {
    world.browser().wait_for_clipboard_read().await
}

#[then(expr = "the seed field displays {string}")]
async fn see_seed_field(world: &mut BrowserWorld, seed: String) -> Result<()> {
    world.browser().wait_for_seed_input(&seed).await
}

#[when("I choose Start")]
async fn choose_start(world: &mut BrowserWorld) -> Result<()> {
    world.browser().click_control("Start").await
}

#[then(regex = r"^the (Game|Home) screen is shown$")]
async fn see_screen(world: &mut BrowserWorld, screen: String) -> Result<()> {
    world.browser().wait_for_screen(&screen).await
}

#[then(expr = "the seed {string} is displayed")]
async fn see_seed(world: &mut BrowserWorld, seed: String) -> Result<()> {
    world.browser().wait_for_game_seed(&seed).await
}

#[then(expr = "row {int}, column {int} is empty")]
async fn see_empty_cell(world: &mut BrowserWorld, row: usize, column: usize) -> Result<()> {
    world.browser().wait_for_cell_text(row, column, "").await
}

#[when(expr = "I click row {int}, column {int}")]
async fn click_cell(world: &mut BrowserWorld, row: usize, column: usize) -> Result<()> {
    world.browser().click_cell(row, column).await
}

#[when(expr = "I type {string}")]
async fn type_text(world: &mut BrowserWorld, text: String) -> Result<()> {
    world.browser().type_text(&text).await
}

#[then(expr = "row {int}, column {int} displays {string}")]
async fn see_cell_text(
    world: &mut BrowserWorld,
    row: usize,
    column: usize,
    text: String,
) -> Result<()> {
    world.browser().wait_for_cell_text(row, column, &text).await
}

#[when("I press Escape")]
async fn press_escape(world: &mut BrowserWorld) -> Result<()> {
    world.browser().press_escape().await
}

#[then("no cell has focus")]
async fn see_no_cell_focus(world: &mut BrowserWorld) -> Result<()> {
    world.browser().wait_for_focus_clear().await
}

#[then("I take a screenshot")]
async fn checkpoint(world: &mut BrowserWorld) -> Result<()> {
    world.browser().screenshot("checkpoint.png").await
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let cli = cli::Opts::<_, _, _, BrowserOptions>::parsed();
    let headed = cli.custom.headed;
    let xtask = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo = xtask
        .parent()
        .expect("xtask lives under the repository root");
    let artifact_root = repo.join("target/browser-integration");
    fs::create_dir_all(&artifact_root)?;
    let artifacts = tempfile::Builder::new()
        .prefix("run-")
        .tempdir_in(artifact_root)?;

    browser_integration::run(repo, async move |config| {
        let artifact_dir = artifacts.keep();
        let stats = BrowserWorld::cucumber()
            .with_cli(cli)
            .fail_on_skipped()
            .before(move |_, _, scenario, world| {
                let config = config.clone();
                let artifact_dir = artifact_dir.clone();
                Box::pin(async move {
                    world.browser = Some(
                        GameBrowser::connect(&config, &artifact_dir, headed)
                            .await
                            .unwrap_or_else(|error| {
                                panic!("Could not open Chrome for {:?}: {error}", scenario.name)
                            }),
                    );
                })
            })
            .after(|_, _, scenario, finished, world| {
                Box::pin(async move {
                    let Some(browser) = world.and_then(|world| world.browser.take()) else {
                        return;
                    };
                    if !matches!(finished, ScenarioFinished::StepPassed) {
                        if let Err(error) = browser.screenshot("failure.png").await {
                            eprintln!("Could not save screenshot for {:?}: {error}", scenario.name);
                        }
                    }
                    browser.close().await.unwrap_or_else(|error| {
                        panic!("Could not close Chrome for {:?}: {error}", scenario.name)
                    });
                })
            })
            .run(xtask.join("tests/browser_integration/features"))
            .await;
        if stats.execution_has_failed() {
            return Err("Browser integration tests failed".into());
        }
        if stats.passed_steps() == 0 {
            return Err("No browser integration test steps ran".into());
        }
        Ok(())
    })
    .await
}
