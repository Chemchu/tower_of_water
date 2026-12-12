//! The tools layer: scripted probe runs.

pub mod probe;

use bevy::app::PluginGroupBuilder;
use bevy::prelude::*;

/// Every plugin of this layer, in build order.
pub struct ToolsPlugins;

impl PluginGroup for ToolsPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>().add(probe::ProbePlugin)
    }
}
