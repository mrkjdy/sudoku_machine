use std::{
    env,
    net::{Ipv4Addr, SocketAddr},
    ops::AsyncFnOnce,
    path::{Path, PathBuf},
};

use chrome_for_testing_manager::{CancellationToken, ChromeDriverConfig};
use rootcause::compat::boxed_error::IntoBoxedError;
use tokio::net::TcpListener;

use super::{bindgen, install_browser, site};
use crate::Result;

#[derive(Clone)]
pub struct BrowserSessionConfig {
    pub chrome: PathBuf,
    pub driver_url: String,
    pub site_url: String,
}

/// Stage the release once and serve it while the suite uses the matching ChromeDriver.
pub async fn run(
    repo: &Path,
    suite: impl AsyncFnOnce(BrowserSessionConfig) -> Result<()>,
) -> Result<()> {
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let version = bindgen::locked_version(repo, &cargo)?;
    let staged = site::build(
        repo,
        &cargo,
        &version,
        &site::BuildOptions {
            features: Some("browser-test-ui".into()),
            release: true,
            webgl: false,
        },
    )?;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let site_url = format!("http://{}", listener.local_addr()?);
    let (manager, package) = install_browser(repo).await?;
    let driver = manager
        .launch_driver(
            &package,
            ChromeDriverConfig::default(),
            CancellationToken::new(),
        )
        .await
        .into_boxed_error()?;
    let config = BrowserSessionConfig {
        chrome: package.browser_executable().to_path_buf(),
        driver_url: format!("http://127.0.0.1:{}", driver.port()),
        site_url,
    };

    let app = site::router(staged.path()).into_make_service_with_connect_info::<SocketAddr>();
    let result = tokio::select! {
        result = suite(config) => result,
        result = axum::serve(listener, app) => match result {
            Err(error) => Err(error.into()),
            Ok(()) => Err("The browser test site stopped before the suite finished".into()),
        },
    };
    let shutdown = driver.terminate().await.into_boxed_error();
    result?;
    shutdown?;
    Ok(())
}
