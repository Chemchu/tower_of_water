//! The presentation layer: the camera.

pub mod camera;

use bevy::app::PluginGroupBuilder;
use bevy::prelude::*;

/// Every plugin of this layer, in build order.
pub struct PresentationPlugins;

impl PluginGroup for PresentationPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>().add(camera::CameraPlugin)
    }
}
