//! A third-person orbit camera for Bevy and Avian: the player turns it around a target with
//! the mouse or a stick, it trails the target smoothly and it shakes.
//!
//! The game writes [`OrbitInput`] on the camera each frame; everything else runs in
//! [`OrbitCameraSystems`] in `PostUpdate`, before transform propagation, in the order of
//! [`OrbitStep`].

#![warn(missing_docs)]

mod rig;
mod shake;

use bevy::camera::CameraUpdateSystems;
use bevy::prelude::*;
use bevy::transform::TransformSystems;

pub use rig::{CameraProfile, LookSettings, OrbitCamera, OrbitInput, OrbitTarget};
pub use shake::{CameraShake, ShakeCamera};

/// Every orbit camera system, in `PostUpdate` before transform propagation.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct OrbitCameraSystems;

/// The steps of one camera update, chained in this order.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OrbitStep {
    /// Turns the camera from input.
    Turn,
    /// Moves the pivot after the target.
    Follow,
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
                OrbitStep::Follow,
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
        .add_plugins(rig::plugin);
    }
}

/// The types most users need.
pub mod prelude {
    pub use crate::{
        CameraProfile, CameraShake, LookSettings, OrbitCamera, OrbitCameraPlugin,
        OrbitCameraSystems, OrbitInput, OrbitStep, OrbitTarget, ShakeCamera,
    };
}
