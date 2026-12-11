use bevy::prelude::{Deref, DerefMut, Resource};

use crate::puzzles::GameSession;

pub mod classic;

#[derive(Resource, Deref, DerefMut)]
pub(in crate::plugins) struct ActiveGame(pub GameSession);
