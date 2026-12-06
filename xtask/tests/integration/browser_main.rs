mod browser;
mod game_ui;
mod steps;

use std::{fs, path::Path};

use cucumber::{cli, event::ScenarioFinished, tag::Ext as _, writer::Stats, World};
use xtask::{wasm::browser_integration, Result};

use self::{browser::GameBrowser as GameSession, steps::GameWorld};

#[derive(clap::Args)]
struct BrowserOptions {
    /// Show the Chrome window while the scenarios run.
    #[arg(long)]
    headed: bool,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let mut cli = cli::Opts::<_, _, _, BrowserOptions>::parsed();
    let headed = cli.custom.headed;
    // Cucumber's CLI filters override its callback. Apply them together here
    // so selecting a scenario by name or tag still respects its platform.
    let name_filter = cli.re_filter.take();
    let tags_filter = cli.tags_filter.take();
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
        let stats = GameWorld::cucumber()
            .with_cli(cli)
            .fail_on_skipped()
            .before(move |_, _, scenario, world| {
                let config = config.clone();
                let artifact_dir = artifact_dir.clone();
                Box::pin(async move {
                    world.game = Some(
                        GameSession::connect(&config, &artifact_dir, headed)
                            .await
                            .unwrap_or_else(|error| {
                                panic!("Could not open Chrome for {:?}: {error}", scenario.name)
                            }),
                    );
                })
            })
            .after(|_, _, scenario, finished, world| {
                Box::pin(async move {
                    let Some(browser) = world.and_then(|world| world.game.take()) else {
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
            .filter_run(
                xtask.join("tests/integration/features"),
                move |feature, rule, scenario| {
                    let tags = || {
                        feature
                            .tags
                            .iter()
                            .chain(rule.into_iter().flat_map(|rule| &rule.tags))
                            .chain(&scenario.tags)
                    };
                    !tags().any(|tag| tag == "native")
                        && name_filter
                            .as_ref()
                            .is_none_or(|name| name.is_match(&scenario.name))
                        && tags_filter
                            .as_ref()
                            .is_none_or(|filter| filter.eval(tags()))
                },
            )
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
