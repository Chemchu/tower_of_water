//! The actors layer: the player.

pub mod player;

use bevy::app::PluginGroupBuilder;
use bevy::prelude::*;

/// Every plugin of this layer, in build order.
pub struct ActorsPlugins;

impl PluginGroup for ActorsPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>().add(player::PlayerPlugin)
    }
}
