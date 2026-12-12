//! Physics setup: the collision layers every body and query uses.

use avian3d::prelude::*;

/// What a collider is, for collisions and queries.
#[derive(PhysicsLayer, Clone, Copy, Debug, Default)]
pub enum GameLayer {
    /// Level geometry: ground, walls, buildings.
    #[default]
    Default,
    /// Character capsules.
    Character,
}
