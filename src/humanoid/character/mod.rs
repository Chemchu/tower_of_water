//! The humanoid character: its capsule and model, its animation clips, and the bridge
//! between controller and animation.

mod animations;
mod body;
mod bridge;

use bevy::prelude::*;

pub use animations::{MANNEQUIN, mannequin_animations};
pub use body::{STANDING_HEIGHT, character};

/// The humanoid's controller bridge.
pub struct CharacterPlugin;

impl Plugin for CharacterPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(bridge::plugin);
    }
}
