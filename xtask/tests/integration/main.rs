mod browser;
mod game_ui;
mod native;
mod runner;
mod session;
mod steps;

use xtask::{wasm::browser_integration, Result};

use self::{
    browser::GameBrowser,
    native::GameNative,
    runner::{repo_root, Backend, Cli, Suite},
    session::GameSession,
};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let mut cli = Cli::parsed();
    let headed = cli.custom.headed;
    let repo = repo_root();

    match cli.custom.backend {
        Backend::Browser => {
            let suite = Suite::new("browser", "native", repo)?;
            browser_integration::run(repo, async move |config| {
                suite
                    .run(cli, async move |artifacts| {
                        GameBrowser::connect(&config, &artifacts, headed)
                            .await
                            .map(GameSession::Browser)
                    })
                    .await
            })
            .await
        }
        Backend::Native => {
            // Reqwest shares the rustls build used by the Chrome tooling.
            // TODO(#255): Migrate xtask TLS to AWS-LC and remove the explicit provider setup.
            #[allow(deprecated)]
            let _ = rustls::crypto::ring::default_provider().install_default();
            cli.runner.concurrency.get_or_insert(1);
            let suite = Suite::new("native", "browser", repo)?;
            let staging = tempfile::Builder::new()
                .prefix("game-")
                .tempdir_in(&suite.artifacts)?;
            let executable = native::build_game(repo, staging.path())?;
            suite
                .run(cli, async move |artifacts| {
                    GameNative::launch(repo, &executable, &artifacts, headed)
                        .await
                        .map(|game| GameSession::Native(Box::new(game)))
                })
                .await
        }
    }
}
