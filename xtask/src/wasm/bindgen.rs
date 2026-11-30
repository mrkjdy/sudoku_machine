use crate::Result;
use semver::Version;
use std::{
    env::consts::EXE_SUFFIX,
    ffi::OsStr,
    path::{Path, PathBuf},
    process::Command,
};

pub(super) const CLI: &str = "wasm-bindgen";
pub(super) const RUNNER: &str = "wasm-bindgen-test-runner";

fn root(version: &Version) -> PathBuf {
    Path::new("target/wasm-bindgen-cli").join(version.to_string())
}

pub(super) fn path(version: &Version, binary: &str) -> PathBuf {
    root(version)
        .join("bin")
        .join(format!("{binary}{EXE_SUFFIX}"))
}

fn is_installed(repo: &Path, version: &Version, binary: &str) -> bool {
    let executable = repo.join(path(version, binary));
    let expected_version = format!("{binary} {version}");
    Command::new(&executable)
        .arg("--version")
        .output()
        .is_ok_and(|output| {
            output.status.success()
                && String::from_utf8_lossy(&output.stdout).trim() == expected_version
        })
}

pub(super) fn ensure_installed(
    repo: &Path,
    cargo: &OsStr,
    version: &Version,
    binaries: &[&str],
) -> Result<()> {
    let missing: Vec<_> = binaries
        .iter()
        .copied()
        .filter(|binary| !is_installed(repo, version, binary))
        .collect();
    if missing.is_empty() {
        return Ok(());
    }

    let root = root(version);
    eprintln!(
        "Installing {} {version} into {}",
        missing.join(", "),
        root.display()
    );
    let mut install = Command::new(cargo);
    install
        .current_dir(repo)
        .args(["install", "--locked"])
        .arg("--version")
        .arg(format!("={version}"))
        .arg("--root")
        .arg(&root);
    for binary in &missing {
        install.args(["--bin", binary]);
    }
    if missing
        .iter()
        .any(|binary| repo.join(path(version, binary)).is_file())
    {
        install.arg("--force");
    }
    let status = install.arg("wasm-bindgen-cli").status()?;
    if !status.success() {
        return Err(format!("Could not install wasm-bindgen-cli {version} ({status})").into());
    }
    Ok(())
}

pub(super) fn locked_version(repo: &Path, cargo: &OsStr) -> Result<Version> {
    let output = Command::new(cargo)
        .current_dir(repo)
        .args(["pkgid", "--locked", "wasm-bindgen"])
        .output()?;
    if !output.status.success() {
        return Err(format!(
            "Could not resolve the locked wasm-bindgen version ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        )
        .into());
    }
    let package = String::from_utf8(output.stdout)?;
    let (_, version) = package
        .trim()
        .rsplit_once(['@', '#'])
        .ok_or("Cargo returned a wasm-bindgen package ID without a version")?;
    Ok(version.parse()?)
}
