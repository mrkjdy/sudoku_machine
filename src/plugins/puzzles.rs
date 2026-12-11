use bevy::prelude::{Deref, DerefMut, Resource};

use crate::puzzles::GameSession;

pub mod classic;

#[cfg(target_family = "wasm")]
mod browser_save;
#[cfg(target_family = "wasm")]
pub use browser_save::browser_save_plugin;

#[derive(Resource, Deref, DerefMut)]
pub(in crate::plugins) struct ActiveGame(pub GameSession);
