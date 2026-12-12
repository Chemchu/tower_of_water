//! Character animation for Bevy rigs built from glTF clips.
//!
//! Insert an [`AnimationSet`] on a character: once its glTF (and any extra or retargeted
//! clips) has loaded, an [`AnimationRig`] is built with an idle, locomotion (eight directions,
//! or speed bands for characters that face where they move)
//! blended by velocity, alternative gaits ([`ActiveGait`]), postures ([`ActivePosture`]),
//! falling and landing ([`AirClips`]), an action layer over it and foot placement on uneven
//! ground ([`FootPlacement`]).
//!
//! Actions are driven by state: each frame, code that wants an action triggers [`Want`] with
//! a priority. A held claim plays while it is renewed; a one-shot claim plays once. Higher
//! priorities interrupt lower ones once the running action can be cancelled.
//!
//! Runs in `PostUpdate` ([`CharacterAnimSystems`]) around Bevy's animation systems; foot IK
//! goes through `bevy_ik`.

#![warn(missing_docs)]

mod action;
mod air;
mod bands;
mod foot;
mod gait;
mod locomotion;
mod movement_lock;
mod posture;
mod retarget;
mod rig;

use avian3d::prelude::PhysicsSystems;
use bevy::app::AnimationSystems;
use bevy::prelude::*;
use bevy::transform::TransformSystems;
use bevy_ik::{IkPlugin, IkSystems};

pub use action::{
    ActionPitch, ActionSpec, ActionStarted, ActionStatus, Cancel, Claim, Keep, PitchVariants,
    ReleaseAction, Want,
};
pub use air::{AirClips, GroundContact, TakeoffClip};
pub use bands::SpeedBand;
pub use foot::FootPlacement;
pub use gait::ActiveGait;
pub use movement_lock::{LockMovement, MovementLockRequest};
pub use posture::{ActivePosture, Posture};
pub use retarget::Retarget;
pub use rig::{AnimationRig, AnimationSet, Directional, Locomotion, LocomotionClip};

/// `PostUpdate` animation sets: rig building, actions and locomotion before Bevy's animation;
/// retargeting and foot placement after it, before IK.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct CharacterAnimSystems;

/// Builds rigs and animates characters; adds `bevy_ik` if missing.
pub struct CharacterAnimPlugin;

impl Plugin for CharacterAnimPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<IkPlugin>() {
            app.add_plugins(IkPlugin);
        }
        app.add_systems(
            FixedPostUpdate,
            locomotion::record_physics_velocity.after(PhysicsSystems::Last),
        );
        app.add_observer(action::release_action);
        app.add_observer(action::want_action).add_systems(
            PostUpdate,
            (
                (
                    rig::setup_rigs,
                    action::expire_claims,
                    action::advance_actions,
                    air::update_air,
                    locomotion::update_locomotion,
                )
                    .chain()
                    .before(AnimationSystems),
                (retarget::retarget_pose, foot::place_feet)
                    .chain()
                    .after(AnimationSystems)
                    .before(IkSystems::Solve)
                    .before(TransformSystems::Propagate),
            )
                .in_set(CharacterAnimSystems),
        );
    }
}

/// The types most users need.
pub mod prelude {
    pub use crate::{
        ActionPitch, ActionSpec, ActionStarted, ActionStatus, ActiveGait, ActivePosture, AirClips,
        AnimationRig, AnimationSet, Cancel, CharacterAnimPlugin, CharacterAnimSystems, Directional,
        FootPlacement, GroundContact, LockMovement, Locomotion, LocomotionClip,
        MovementLockRequest, Posture, ReleaseAction, Retarget, SpeedBand, TakeoffClip, Want,
    };
}
