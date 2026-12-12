//! The humanoid's animation clips from the UAL1 Standard pack, and the `AnimationSet` built
//! from them.

use bevy::prelude::*;
use character_anim::prelude::*;

use super::body::MAX_STEP;
use crate::base::physics::GameLayer;

/// The mannequin's glTF: its mesh, skeleton and every clip.
pub const MANNEQUIN: &str = "models/ual1_standard.glb";
const IDLE: &str = "Idle_Loop";
const JOG: &str = "Jog_Fwd_Loop";
const JOG_STRIDE: f32 = 5.36;
const ANKLE_HEIGHT: f32 = 0.06;
const LANDING_DURATION: f32 = 0.8;
const FULL_IMPACT_SPEED: f32 = 8.0;

/// Every clip the mannequin plays.
pub fn mannequin_animations(asset_server: &AssetServer) -> AnimationSet {
    AnimationSet {
        gltf: asset_server.load(MANNEQUIN),
        extra_clips: Vec::new(),
        clip_overrides: None,
        upper_body_root: "spine_01".into(),
        idle: IDLE.into(),
        locomotion: forward_only(LocomotionClip::new(JOG, JOG_STRIDE)),
        gaits: Vec::new(),
        actions: Vec::new(),
        feet: Some(feet()),
        air: Some(air()),
        retarget: None,
        postures: Vec::new(),
    }
}

/// One forward clip in every direction: the body always turns to face where it moves.
fn forward_only(clip: LocomotionClip) -> Directional<LocomotionClip> {
    Directional {
        forward: clip.clone(),
        forward_right: clip.clone(),
        right: clip.clone(),
        back_right: clip.clone(),
        back: clip.clone(),
        back_left: clip.clone(),
        left: clip.clone(),
        forward_left: clip,
    }
}

/// Foot placement on uneven ground and stairs.
fn feet() -> FootPlacement {
    FootPlacement {
        pelvis: "pelvis".into(),
        feet: vec!["foot_l".into(), "foot_r".into()],
        toes: vec!["ball_l".into(), "ball_r".into()],
        ankle_height: ANKLE_HEIGHT,
        max_step: MAX_STEP,
        ground_layers: GameLayer::Default.into(),
    }
}

/// Falling and landing.
fn air() -> AirClips {
    AirClips {
        falling: "Jump_Loop".into(),
        landing: "Jump_Land".into(),
        landing_duration: LANDING_DURATION,
        full_impact_speed: FULL_IMPACT_SPEED,
        landing_lock: None,
    }
}
