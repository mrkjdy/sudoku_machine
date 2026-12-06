use std::{
    fs,
    path::{Path, PathBuf},
};

use cucumber::{
    cli, event::ScenarioFinished, gherkin, parser, runner, tag::Ext as _, writer, writer::Stats,
    World,
};
use xtask::Result;

use crate::{session::GameSession, steps::GameWorld};

#[derive(Clone, Copy, clap::ValueEnum)]
pub(crate) enum Backend {
    Browser,
    Native,
}

#[derive(clap::Args)]
pub(crate) struct Options {
    /// Select the game backend.
    #[arg(long, value_enum, default_value = "browser")]
    pub(crate) backend: Backend,
    /// Show the window while the scenarios run.
    #[arg(long)]
    pub(crate) headed: bool,
}

pub(crate) type Cli =
    cli::Opts<parser::basic::Cli, runner::basic::Cli, writer::basic::Cli, Options>;

pub(crate) struct Suite {
    pub(crate) name: &'static str,
    pub(crate) excluded_tag: &'static str,
    pub(crate) artifacts: PathBuf,
    pub(crate) features: PathBuf,
}

impl Suite {
    pub(crate) fn new(name: &'static str, excluded_tag: &'static str, repo: &Path) -> Result<Self> {
        let artifacts = repo.join(format!("target/{name}-integration"));
        fs::create_dir_all(&artifacts)?;
        Ok(Self {
            name,
            excluded_tag,
            artifacts,
            features: repo.join("xtask/tests/integration/features"),
        })
    }

    pub(crate) async fn run(
        self,
        mut cli: Cli,
        start: impl AsyncFn(PathBuf) -> Result<GameSession> + Clone + 'static,
    ) -> Result<()> {
        let filter = scenario_filter(&mut cli, self.excluded_tag);
        let artifacts = tempfile::Builder::new()
            .prefix("run-")
            .tempdir_in(self.artifacts)?
            .keep();
        let name = self.name;

        let stats = GameWorld::cucumber()
            .with_cli(cli)
            .fail_on_skipped()
            .before(move |_, _, scenario, world| {
                let start = start.clone();
                let artifacts = artifacts.clone();
                Box::pin(async move {
                    world.game = Some(start(artifacts).await.unwrap_or_else(|error| {
                        panic!(
                            "Could not start the {name} session for {:?}: {error}",
                            scenario.name
                        )
                    }));
                })
            })
            .after(move |_, _, scenario, finished, world| {
                Box::pin(async move {
                    let Some(game) = world.and_then(|world| world.game.take()) else {
                        return;
                    };
                    if !matches!(finished, ScenarioFinished::StepPassed) {
                        game.save_failure_artifacts(&scenario.name).await;
                    }
                    game.close().await.unwrap_or_else(|error| {
                        panic!(
                            "Could not stop the {name} session for {:?}: {error}",
                            scenario.name
                        )
                    });
                })
            })
            .filter_run(self.features, filter)
            .await;

        if stats.execution_has_failed() {
            return Err(format!("The {name} integration tests failed").into());
        }
        if stats.passed_steps() == 0 {
            return Err(format!("No {name} integration test steps ran").into());
        }
        Ok(())
    }
}

pub(crate) fn repo_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives under the repository root")
}

fn scenario_filter(
    cli: &mut Cli,
    excluded_tag: &'static str,
) -> impl Fn(&gherkin::Feature, Option<&gherkin::Rule>, &gherkin::Scenario) -> bool {
    // Cucumber's CLI filters override its callback. Apply them together here
    // so selecting a scenario by name or tag still respects its platform.
    let name_filter = cli.re_filter.take();
    let tags_filter = cli.tags_filter.take();
    move |feature, rule, scenario| {
        let tags = || {
            feature
                .tags
                .iter()
                .chain(rule.into_iter().flat_map(|rule| &rule.tags))
                .chain(&scenario.tags)
        };
        !tags().any(|tag| tag == excluded_tag)
            && name_filter
                .as_ref()
                .is_none_or(|name| name.is_match(&scenario.name))
            && tags_filter
                .as_ref()
                .is_none_or(|filter| filter.eval(tags()))
    }
}
