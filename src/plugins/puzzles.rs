use bevy::prelude::{Deref, DerefMut, Resource};

use crate::puzzles::GameSession;

pub mod classic;

mod persistence;
pub use persistence::persistence_plugin;
pub(super) use persistence::replace_active_game;

#[derive(Resource, Deref, DerefMut)]
pub(in crate::plugins) struct ActiveGame(pub GameSession);
