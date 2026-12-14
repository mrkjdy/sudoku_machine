use bevy::prelude::{Deref, DerefMut, Resource};

use crate::puzzles::GameSession;

pub mod classic;

mod persistence;
pub use persistence::persistence_plugin;
pub(super) use persistence::{continue_latest_game, replace_active_game, ContinueAvailability};

#[derive(Resource, Deref, DerefMut)]
pub(in crate::plugins) struct ActiveGame(pub GameSession);
