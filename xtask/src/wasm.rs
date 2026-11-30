mod bindgen;

use crate::Result;
use chrome_for_testing_manager::{
    BrowserArtifactRequest, CancellationToken, ChromeBinary, ChromeForTestingManager,
    ChromeForTestingManagerConfig, LoadedBrowserPackage, SelectedVersion, Version, VersionRequest,
};
use rootcause::compat::boxed_error::IntoBoxedError;
use std::{
    collections::BTreeMap,
    env,
    ffi::{OsStr, OsString},
    fs::File,
    io::{self, Write},
    path::Path,
    process::{Command, ExitCode},
};

const USAGE: &str = "\
Usage: cargo xtask wasm <command>

  info [--json]                      Show the selected tool versions.
  install [--no-browser]             Install the tools and print their paths as JSON.
  test [--webgl] [CARGO_TEST_ARGS...] Run the browser tests. WebGPU is the default.

CHROME_FOR_TESTING_VERSION selects an exact version. The default is Stable.";
const CHROME_VERSION_ENV: &str = "CHROME_FOR_TESTING_VERSION";

enum WasmCommand {
    Info { json: bool },
    Install { browser: bool },
    Test(Vec<OsString>),
}

pub(super) async fn run(repo: &Path, mut args: impl Iterator<Item = OsString>) -> Result<ExitCode> {
    let command = args.next();
    let args: Vec<_> = args.collect();
    let command = command.as_deref().and_then(OsStr::to_str);
    if matches!(
        (command, args.as_slice()),
        (None | Some("-h" | "--help"), [])
    ) || matches!(
        (command, args.as_slice()),
        (Some("info" | "install" | "test"), [arg]) if arg == "-h" || arg == "--help"
    ) {
        println!("{USAGE}");
        return Ok(ExitCode::SUCCESS);
    }
    let command = match (command, args.as_slice()) {
        (Some("info"), []) => WasmCommand::Info { json: false },
        (Some("info"), [flag]) if flag == "--json" => WasmCommand::Info { json: true },
        (Some("install"), []) => WasmCommand::Install { browser: true },
        (Some("install"), [flag]) if flag == "--no-browser" => {
            WasmCommand::Install { browser: false }
        }
        (Some("test"), _) => WasmCommand::Test(args),
        _ => return Err(USAGE.into()),
    };

    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let version = bindgen::locked_version(repo, &cargo)?;
    match command {
        WasmCommand::Info { json } => {
            let (_, chrome) = resolve_chrome(repo).await?;
            let chrome_version = chrome.version();
            if json {
                println!(
                    "{}",
                    serde_json::json!({
                        "wasm_bindgen": version.to_string(),
                        "chrome": chrome_version.to_string(),
                    })
                );
            } else {
                println!("wasm-bindgen {version}");
                println!("Chrome for Testing and ChromeDriver {chrome_version}");
            }
        }
        WasmCommand::Install { browser } => {
            bindgen::ensure_installed(repo, &cargo, &version, &[bindgen::CLI, bindgen::RUNNER])?;
            let mut paths = BTreeMap::from([
                (
                    "wasm_bindgen",
                    repo.join(bindgen::path(&version, bindgen::CLI)),
                ),
                (
                    "wasm_bindgen_test_runner",
                    repo.join(bindgen::path(&version, bindgen::RUNNER)),
                ),
            ]);
            if browser {
                let browser = install_browser(repo).await?;
                paths.insert("chrome", browser.browser_executable().to_path_buf());
                paths.insert(
                    "chromedriver",
                    browser.chromedriver_executable().to_path_buf(),
                );
            }
            let mut output = io::stdout().lock();
            serde_json::to_writer(&mut output, &paths)?;
            writeln!(output)?;
        }
        WasmCommand::Test(args) => {
            bindgen::ensure_installed(repo, &cargo, &version, &[bindgen::RUNNER])?;
            let browser = install_browser(repo).await?;
            let runner = bindgen::path(&version, bindgen::RUNNER);
            return run_tests(repo, &cargo, &runner, &browser, args);
        }
    }

    Ok(ExitCode::SUCCESS)
}

fn chrome_version_request() -> Result<VersionRequest> {
    match env::var(CHROME_VERSION_ENV) {
        Ok(value) => {
            let version: Version = value
                .parse()
                .map_err(|error| format!("Invalid {CHROME_VERSION_ENV} {value:?}: {error}"))?;
            Ok(VersionRequest::Fixed(version))
        }
        Err(env::VarError::NotPresent) => Ok(VersionRequest::stable()),
        Err(error) => Err(format!("Could not read {CHROME_VERSION_ENV}: {error}").into()),
    }
}

async fn resolve_chrome(repo: &Path) -> Result<(ChromeForTestingManager, SelectedVersion)> {
    let request = chrome_version_request()?;
    // Use ring for HTTPS without adding CMake to the toolchain.
    let _ = rustls::crypto::ring::default_provider().install_default();
    let manager = ChromeForTestingManager::new_with_config(
        ChromeForTestingManagerConfig::builder()
            .cache_dir(repo.join("target/chrome-for-testing"))
            .build(),
    )
    .into_boxed_error()?;
    let selected = manager
        .resolve_version(
            request,
            BrowserArtifactRequest::Chrome,
            CancellationToken::new(),
        )
        .await
        .into_boxed_error()?;
    Ok((manager, selected))
}

async fn install_browser(repo: &Path) -> Result<LoadedBrowserPackage> {
    let (manager, selected) = resolve_chrome(repo).await?;
    eprintln!(
        "Chrome for Testing {} (Chrome and ChromeDriver)",
        selected.version()
    );
    manager
        .download_for(&selected, ChromeBinary::Chrome, CancellationToken::new())
        .await
        .into_boxed_error()
}

fn run_tests(
    repo: &Path,
    cargo: &OsStr,
    runner: &Path,
    browser: &LoadedBrowserPackage,
    mut args: Vec<OsString>,
) -> Result<ExitCode> {
    let config_dir = tempfile::tempdir()?;
    let capabilities = config_dir.path().join("webdriver.json");
    let chrome = browser
        .browser_executable()
        .to_str()
        .ok_or("Chrome executable path must be valid Unicode for WebDriver")?;
    serde_json::to_writer(
        File::create(&capabilities)?,
        &serde_json::json!({"goog:chromeOptions": {"binary": chrome}}),
    )?;

    let cargo_args_end = args
        .iter()
        .position(|arg| arg == "--")
        .unwrap_or(args.len());
    let webgl = args[..cargo_args_end]
        .iter()
        .position(|arg| arg == "--webgl");
    let mut cargo = Command::new(cargo);
    cargo.current_dir(repo).args([
        "test",
        "--target",
        "wasm32-unknown-unknown",
        "--locked",
        "--lib",
        "--profile",
        "ci",
    ]);
    if let Some(index) = webgl {
        args.remove(index);
    } else {
        cargo.args(["--features", "bevy/webgpu"]);
    }
    cargo
        .args(args)
        .env("CHROMEDRIVER", browser.chromedriver_executable())
        // Keep the runner path relative because Cargo splits this setting on spaces.
        .env("CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER", runner)
        .env("WASM_BINDGEN_USE_BROWSER", "1")
        .env("WASM_BINDGEN_TEST_WEBDRIVER_JSON", &capabilities)
        .env_remove("NO_HEADLESS");
    // Remote drivers and explicitly configured Firefox or Safari take precedence over Chrome.
    for variable in [
        "CHROMEDRIVER_REMOTE",
        "GECKODRIVER_REMOTE",
        "SAFARIDRIVER_REMOTE",
        "MSEDGEDRIVER_REMOTE",
        "GECKODRIVER",
        "SAFARIDRIVER",
    ] {
        cargo.env_remove(variable);
    }
    let code = cargo
        .status()?
        .code()
        .and_then(|code| u8::try_from(code).ok());
    Ok(ExitCode::from(code.unwrap_or(1)))
}
