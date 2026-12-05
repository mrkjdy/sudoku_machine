use super::{bindgen, TARGET, WEBGPU_FEATURE};
use crate::Result;
use axum::{
    extract::{ConnectInfo, Request},
    middleware::{self, Next},
    response::Response,
};
use axum_server::tls_rustls::RustlsConfig;
use semver::Version;
use serde_json::Value;
use std::{
    ffi::{OsStr, OsString},
    fs::{self, File},
    net::{IpAddr, Ipv4Addr, SocketAddr},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Instant,
};
use tempfile::TempDir;
use tokio::net::TcpListener;
use tower_http::services::ServeDir;

const GAME: &str = "sudoku_machine";

pub(super) struct BuildOptions {
    pub(super) features: Option<OsString>,
    pub(super) release: bool,
    pub(super) webgl: bool,
}

#[derive(Default)]
pub(super) struct ServeOptions {
    pub(super) host: Option<IpAddr>,
    pub(super) tls: Option<(PathBuf, PathBuf)>,
}

pub(super) fn build(
    repo: &Path,
    cargo: &OsStr,
    bindgen_version: &Version,
    options: &BuildOptions,
) -> Result<TempDir> {
    let stage_root = repo.join("target/wasm-site");
    fs::create_dir_all(&stage_root)?;
    // Cargo's top-level Wasm binary is shared by builds with different features.
    let build_lock = File::options()
        .create(true)
        .write(true)
        .truncate(false)
        .open(stage_root.join(".stage.lock"))?;
    build_lock.lock()?;

    bindgen::ensure_installed(repo, cargo, bindgen_version, &[bindgen::CLI])?;
    let wasm = build_wasm(repo, cargo, options)?;
    let site = tempfile::Builder::new()
        .prefix("site-")
        .tempdir_in(stage_root)?;
    let status = Command::new(repo.join(bindgen::path(bindgen_version, bindgen::CLI)))
        .current_dir(repo)
        .args(["--out-name", GAME, "--target", "web", "--out-dir"])
        .arg(site.path())
        .arg(wasm)
        .stdout(Stdio::null())
        .status()?;
    if !status.success() {
        return Err(format!("Could not generate browser bindings ({status})").into());
    }
    drop(build_lock);

    for file in ["index.html", "favicon.ico", "restart-audio-context.js"] {
        fs::copy(repo.join("site").join(file), site.path().join(file))?;
    }
    copy_assets(&repo.join("assets"), &site.path().join("assets"))?;
    Ok(site)
}

fn build_wasm(repo: &Path, cargo: &OsStr, options: &BuildOptions) -> Result<PathBuf> {
    let mut command = Command::new(cargo);
    command.current_dir(repo).args([
        "build",
        "--locked",
        "--target",
        TARGET,
        "--bin",
        GAME,
        "--message-format=json-render-diagnostics",
    ]);
    if !options.webgl {
        command.args(["--features", WEBGPU_FEATURE]);
    }
    if options.release {
        command.arg("--release");
    }
    if let Some(features) = &options.features {
        command.arg("--features").arg(features);
    }
    let output = command.stderr(Stdio::inherit()).output()?;
    if !output.status.success() {
        return Err(format!("Could not build the Wasm game ({})", output.status).into());
    }

    let messages = String::from_utf8(output.stdout)?;
    for line in messages.lines() {
        let message: Value = serde_json::from_str(line)?;
        if message["reason"] == "compiler-artifact" && message["target"]["name"] == GAME {
            if let Some(executable) = message["executable"].as_str() {
                return Ok(PathBuf::from(executable));
            }
        }
    }
    Err("Cargo did not report the Wasm game executable".into())
}

fn copy_assets(source: &Path, destination: &Path) -> Result<()> {
    fs::create_dir(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let name = entry.file_name();
        if name == ".DS_Store" {
            continue;
        }
        let target = destination.join(name);
        if entry.file_type()?.is_dir() {
            copy_assets(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

pub(super) async fn serve(site: &Path, options: ServeOptions) -> Result<()> {
    let host = options.host.unwrap_or(Ipv4Addr::LOCALHOST.into());
    let address = SocketAddr::new(host, 8000);
    let tls = if let Some((cert, key)) = options.tls {
        Some(
            RustlsConfig::from_pem_file(&cert, &key)
                .await
                .map_err(|error| {
                    format!(
                        "Could not load TLS certificate {} and key {}: {error}",
                        cert.display(),
                        key.display()
                    )
                })?,
        )
    } else {
        None
    };
    let listener = TcpListener::bind(address)
        .await
        .map_err(|error| format!("Could not listen on {address}: {error}"))?;
    let app = router(site).into_make_service_with_connect_info::<SocketAddr>();
    tracing_subscriber::fmt()
        .with_target(false)
        .with_ansi(false)
        .try_init()?;
    let scheme = if tls.is_some() { "https" } else { "http" };
    println!("Listening on {address} ({scheme})");
    if host.is_unspecified() {
        println!("Open {scheme}://<this computer's LAN IP>:8000/ from another device.");
    } else {
        println!("Serving the game at {scheme}://{address}/");
    }

    tokio::select! {
        result = tokio::signal::ctrl_c() => result?,
        result = async {
            if let Some(tls) = tls {
                axum_server::from_tcp_rustls(listener.into_std()?, tls)?
                    .serve(app)
                    .await
            } else {
                axum::serve(listener, app).await
            }
        } => result?,
    }
    Ok(())
}

pub(super) fn router(site: &Path) -> axum::Router {
    axum::Router::new()
        .fallback_service(ServeDir::new(site))
        .layer(middleware::from_fn(log_request))
}

async fn log_request(
    ConnectInfo(client): ConnectInfo<SocketAddr>,
    request: Request,
    next: Next,
) -> Response {
    let started = Instant::now();
    let method = request.method().clone();
    let path = request.uri().path().to_owned();
    let response = next.run(request).await;
    tracing::info!(
        %client,
        %method,
        %path,
        status = response.status().as_u16(),
        elapsed = ?started.elapsed(),
        "Request"
    );
    response
}
