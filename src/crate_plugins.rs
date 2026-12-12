//! Every workspace and third-party plugin the game builds on, added once from `main` before
//! any game layer.
//!
//! Game plugins configure these crates (settings resources, set ordering) but never add them,
//! so a crate is never built twice and there is one list of what the game depends on.

use avian3d::prelude::PhysicsPlugins;
use bevy::app::PluginGroupBuilder;
use bevy::prelude::*;
use bevy_enhanced_input::prelude::EnhancedInputPlugin;
use character_anim::CharacterAnimPlugin;
use character_controller::prelude::CharacterControllerPlugin;
use orbit_camera::prelude::OrbitCameraPlugin;

/// The crate plugins, in the order they are built.
pub struct CratePlugins;

impl PluginGroup for CratePlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add_group(PhysicsPlugins::default())
            .add(EnhancedInputPlugin)
            .add(CharacterControllerPlugin)
            .add(CharacterAnimPlugin)
            .add(OrbitCameraPlugin)
    }
}
