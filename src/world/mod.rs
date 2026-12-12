//! The world layer: the environment's light and sky, and the level geometry.

pub mod environment;
mod greybox;

use bevy::app::PluginGroupBuilder;
use bevy::prelude::*;

/// Every plugin of this layer, in build order.
pub struct WorldPlugins;

impl PluginGroup for WorldPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(environment::EnvironmentPlugin)
            .add(greybox::GreyboxPlugin)
    }
}
