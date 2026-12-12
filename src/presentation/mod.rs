//! The presentation layer: the camera, feedback on the player's motion and fading the player
//! when the camera is close.

pub mod camera;
pub mod fade;
pub mod feedback;

use bevy::app::PluginGroupBuilder;
use bevy::prelude::*;

/// Every plugin of this layer, in build order.
pub struct PresentationPlugins;

impl PluginGroup for PresentationPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(camera::CameraPlugin)
            .add(feedback::FeedbackPlugin)
            .add(fade::FadePlugin)
    }
}
