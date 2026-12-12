//! A character controller for Bevy and Avian, on a dynamic capsule with locked rotation.
//!
//! [`movement`] turns a [`MovementInput`](movement::MovementInput) into velocity at once
//! (speed by direction relative to facing, traction, locks), or [`momentum`] does it with
//! weight for bodies that go where they face; [`facing`] turns plain bodies toward where they
//! move; [`ground`] rides the capsule at a fixed height over the ground with slope handling;
//! and [`jump`] launches bodies with buffering and coyote time.
//!
//! Everything runs in [`CharacterControllerSystems`] in `Update`, chained by
//! [`ControllerStep`].

#![warn(missing_docs)]

pub mod facing;
pub mod ground;
pub mod jump;
pub mod momentum;
pub mod movement;

use bevy::prelude::*;

/// `Update` set of every controller system; order input before it and readers after it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct CharacterControllerSystems;

/// The steps of one controller update, chained in this order.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ControllerStep {
    /// Horizontal velocity and facing.
    Move,
    /// Riding over the ground and landing.
    Ground,
    /// Taking off and falling.
    Jump,
}

/// Adds movement, momentum, facing, ground following and jumping.
pub struct CharacterControllerPlugin;

impl Plugin for CharacterControllerPlugin {
    fn build(&self, app: &mut App) {
        app.configure_sets(
            Update,
            (
                ControllerStep::Move,
                ControllerStep::Ground,
                ControllerStep::Jump,
            )
                .chain()
                .in_set(CharacterControllerSystems),
        )
        .add_plugins((
            movement::MovementPlugin,
            momentum::MomentumPlugin,
            facing::FacingPlugin,
            ground::GroundPlugin,
            jump::JumpPlugin,
        ));
    }
}

/// The types most users need.
pub mod prelude {
    pub use crate::facing::FaceMovement;
    pub use crate::ground::{GroundFollow, GroundRelease, Grounded, Landed};
    pub use crate::jump::{Jump, JumpPressed, JumpState, Jumped};
    pub use crate::momentum::{Momentum, Stride};
    pub use crate::movement::{CharacterMovement, MovementInput, MovementLock, Traction, slide};
    pub use crate::{CharacterControllerPlugin, CharacterControllerSystems, ControllerStep};
}
