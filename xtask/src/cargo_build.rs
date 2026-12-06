use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::Value;

use crate::Result;

const GAME: &str = "sudoku_machine";

/// Build the game and return the executable path reported by Cargo.
pub fn game_executable(command: &mut Command) -> Result<PathBuf> {
    let output = command
        .args(["--bin", GAME, "--message-format=json-render-diagnostics"])
        .stderr(Stdio::inherit())
        .output()?;
    if !output.status.success() {
        return Err(format!("Could not build the game ({})", output.status).into());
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
    Err("Cargo did not report the game executable".into())
}
