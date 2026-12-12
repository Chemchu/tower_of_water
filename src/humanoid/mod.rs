//! The humanoid layer: the character model, its body and its animation.

pub mod character;

use bevy::app::PluginGroupBuilder;
use bevy::prelude::*;

/// Every plugin of this layer, in build order.
pub struct HumanoidPlugins;

impl PluginGroup for HumanoidPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>().add(character::CharacterPlugin)
    }
}
