//! A kinematic-feeling character controller for Bevy and Avian, on a dynamic capsule.
//!
//! [`movement`] turns a [`MovementInput`](movement::MovementInput) into velocity (speed by
//! direction relative to facing, traction, locks, towing and rope limits), [`ground`] rides
//! the capsule at a fixed height over the ground with slope handling, [`facing`] turns the
//! body toward where it moves, and [`hang`] pulls a body hanging from a rope toward its grip.
//! Everything runs in [`CharacterControllerSystems`] in `Update`.

#![warn(missing_docs)]

pub mod facing;
pub mod ground;
pub mod hang;
pub mod movement;

use bevy::prelude::*;

/// `Update` set of every controller system; order input before it and readers after it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct CharacterControllerSystems;

/// Adds movement, facing, ground following and hanging.
pub struct CharacterControllerPlugin;

impl Plugin for CharacterControllerPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            movement::MovementPlugin,
            facing::FacingPlugin,
            ground::GroundPlugin,
            hang::HangPlugin,
        ));
    }
}

/// The types most users need.
pub mod prelude {
    pub use crate::facing::FaceMovement;
    pub use crate::ground::{GroundFollow, Grounded};
    pub use crate::hang::Hanging;
    pub use crate::movement::{
        CharacterMovement, MAX_CATCH_UP, MovementInput, MovementLock, RopeLimit, Towed, Traction,
        limited_velocity, slide,
    };
    pub use crate::{CharacterControllerPlugin, CharacterControllerSystems};
}
