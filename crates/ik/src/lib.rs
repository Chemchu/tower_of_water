//! Engine-agnostic inverse kinematics on `glam`: an analytic two-bone solver with a pole
//! hint, a FABRIK solver for longer chains, and [`bone_rotations`] to turn solved joint
//! positions back into per-bone rotations.
//!
//! The Bevy layer is `bevy_ik`.

#![warn(missing_docs)]

mod fabrik;
mod rotations;
mod two_bone;

use std::fmt;

use glam::Vec3;

pub use fabrik::Fabrik;
pub use rotations::bone_rotations;
pub use two_bone::TwoBone;

/// Why a solver could not run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IkError {
    /// The chain had a different number of joints than the solver needs.
    WrongJointCount {
        /// Joints the solver needs.
        expected: usize,
        /// Joints it was given.
        found: usize,
    },
}

impl fmt::Display for IkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IkError::WrongJointCount { expected, found } => {
                write!(f, "expected {expected} joints, found {found}")
            }
        }
    }
}

impl std::error::Error for IkError {}

/// Moves a chain of joint positions so its tip reaches `target`, keeping bone lengths.
pub trait IkSolver {
    /// Solves `joints` (root first) toward `target`, bending toward `pole` when given.
    fn solve(&self, joints: &mut [Vec3], target: Vec3, pole: Option<Vec3>) -> Result<(), IkError>;
}
