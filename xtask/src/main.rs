mod wasm;

use std::{env, error::Error, ffi::OsStr, path::Path, process::ExitCode};

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
const USAGE: &str =
    "Usage: cargo xtask wasm <command>\nRun cargo xtask wasm --help for available commands.";

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    match run().await {
        Ok(code) => code,
        Err(error) => {
            eprintln!("xtask: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<ExitCode> {
    let mut args = env::args_os().skip(1);
    let command = args.next();
    match command.as_deref().and_then(OsStr::to_str) {
        Some("wasm") => {
            let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .expect("xtask lives under the repository root");
            wasm::run(repo, args).await
        }
        None | Some("-h" | "--help") => {
            println!("{USAGE}");
            Ok(ExitCode::SUCCESS)
        }
        _ => Err(USAGE.into()),
    }
}
