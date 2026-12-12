//! The base layer: pausing, physics layers, controls and shared role markers.
//!
//! Everything else builds on it; it imports no other game layer.

pub mod controls;
pub mod pause;
pub mod physics;
pub mod roles;

use bevy::app::PluginGroupBuilder;
use bevy::prelude::*;

/// Every plugin of this layer, in build order.
pub struct BasePlugins;

impl PluginGroup for BasePlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(pause::PausePlugin)
            .add(controls::ControlsPlugin)
    }
}
