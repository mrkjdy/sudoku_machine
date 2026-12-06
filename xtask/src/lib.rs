pub mod cargo_build;
pub mod wasm;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
