//! Markers naming an entity's role, so any layer can find it without depending on the
//! module that spawns it.

use bevy::prelude::*;

/// The player character. Spawned by [`actors::player`](crate::actors::player).
#[derive(Component, Debug, Default)]
pub struct Player;
