//! A third-person orbit camera for Bevy and Avian: the player turns it around a target with
//! the mouse or a stick, it swings back behind a running target, trails it smoothly, moves in
//! closer indoors, stays out of walls and shakes.
//!
//! The game writes [`OrbitInput`] on the camera each frame; everything else runs in
//! [`OrbitCameraSystems`] in `PostUpdate`, before transform propagation, in the order of
//! [`OrbitStep`].

#![warn(missing_docs)]

mod collision;
mod recenter;
mod rig;
mod shake;
mod surroundings;

use bevy::camera::CameraUpdateSystems;
use bevy::prelude::*;
use bevy::transform::TransformSystems;

pub use collision::CameraCollision;
pub use recenter::Recenter;
pub use rig::{CameraProfile, LookAhead, LookSettings, OrbitCamera, OrbitInput, OrbitTarget};
pub use shake::{CameraShake, ShakeCamera};
pub use surroundings::Surroundings;

/// Every orbit camera system, in `PostUpdate` before transform propagation.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct OrbitCameraSystems;

/// The steps of one camera update, chained in this order.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OrbitStep {
    /// Turns the camera from input.
    Turn,
    /// Swings it behind the target.
    Recenter,
    /// Fits its profile to the space around the target.
    Sense,
    /// Moves the pivot after the target.
    Follow,
    /// Pulls it in front of walls.
    Collide,
    /// Places the camera around the pivot.
    Place,
    /// Adds shake on top of the placed camera.
    Shake,
}

/// Adds the orbit camera.
pub struct OrbitCameraPlugin;

impl Plugin for OrbitCameraPlugin {
    fn build(&self, app: &mut App) {
        app.configure_sets(
            PostUpdate,
            (
                OrbitStep::Turn,
                OrbitStep::Recenter,
                OrbitStep::Sense,
                OrbitStep::Follow,
                OrbitStep::Collide,
                OrbitStep::Place,
                OrbitStep::Shake,
            )
                .chain()
                .in_set(OrbitCameraSystems)
                .before(TransformSystems::Propagate)
                .before(CameraUpdateSystems),
        )
        .add_observer(shake::add_trauma)
        .add_systems(PostUpdate, shake::shake_cameras.in_set(OrbitStep::Shake))
        .add_plugins((
            rig::plugin,
            recenter::plugin,
            collision::plugin,
            surroundings::plugin,
        ));
    }
}

/// The types most users need.
pub mod prelude {
    pub use crate::{
        CameraCollision, CameraProfile, CameraShake, LookAhead, LookSettings, OrbitCamera,
        OrbitCameraPlugin, OrbitCameraSystems, OrbitInput, OrbitStep, OrbitTarget, Recenter,
        ShakeCamera, Surroundings,
    };
}
