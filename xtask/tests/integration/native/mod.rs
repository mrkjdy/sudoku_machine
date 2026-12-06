mod session;

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

use xtask::{cargo_build, Result};

pub(super) use session::GameNative;

pub(super) fn build_game(repo: &Path, staging: &Path) -> Result<PathBuf> {
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut command = Command::new(cargo);
    command.current_dir(repo).args([
        "build",
        "--locked",
        "-p",
        "sudoku_machine",
        "--features",
        "native-test-ui",
    ]);
    let built = cargo_build::game_executable(&mut command)?;
    // Keep the same test build for every scenario even if another Cargo
    // command replaces the executable in the build directory.
    let executable = staging.join(built.file_name().ok_or("Missing game executable name")?);
    fs::copy(built, &executable)?;
    Ok(executable)
}
