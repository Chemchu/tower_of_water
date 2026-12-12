//! The humanoid's animation clips from the UAL1 Standard pack, and the `AnimationSet` built
//! from them.

use bevy::prelude::*;
use character_anim::prelude::*;

use super::body::MAX_STEP;
use crate::base::physics::GameLayer;

/// The mannequin's glTF: its mesh, skeleton and every clip.
pub const MANNEQUIN: &str = "models/ual1_standard.glb";
const IDLE: &str = "Idle_Loop";
const WALK: &str = "Walk_Loop";
const WALK_STRIDE: f32 = 0.98;
const JOG: &str = "Jog_Fwd_Loop";
const JOG_STRIDE: f32 = 5.36;
const SPRINT: &str = "Sprint_Loop";
const SPRINT_STRIDE: f32 = 8.25;
const ANKLE_HEIGHT: f32 = 0.06;
const LANDING_DURATION: f32 = 0.8;
const TAKEOFF: &str = "Jump_Start";
const TAKEOFF_START: f32 = 0.05;
const TAKEOFF_SPEED: f32 = 2.5;
const SOFT_IMPACT_SPEED: f32 = 6.5;
const FULL_IMPACT_SPEED: f32 = 12.0;

/// Every clip the mannequin plays; `band_speeds` are the walk, jog and sprint speeds the
/// controller moves at.
pub fn mannequin_animations(asset_server: &AssetServer, band_speeds: [f32; 3]) -> AnimationSet {
    AnimationSet {
        gltf: asset_server.load(MANNEQUIN),
        extra_clips: Vec::new(),
        clip_overrides: None,
        upper_body_root: "spine_01".into(),
        idle: IDLE.into(),
        locomotion: bands(band_speeds),
        gaits: Vec::new(),
        actions: Vec::new(),
        feet: Some(feet()),
        air: Some(air()),
        retarget: None,
        postures: Vec::new(),
    }
}

/// Walking, jogging and sprinting, each played alone at its gait's speed.
fn bands([walk, jog, sprint]: [f32; 3]) -> Locomotion {
    Locomotion::Bands(vec![
        SpeedBand::new(LocomotionClip::new(WALK, WALK_STRIDE), walk),
        SpeedBand::new(LocomotionClip::new(JOG, JOG_STRIDE), jog),
        SpeedBand::new(LocomotionClip::new(SPRINT, SPRINT_STRIDE), sprint),
    ])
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
        takeoff: Some(TakeoffClip {
            name: TAKEOFF.into(),
            start: TAKEOFF_START,
            speed: TAKEOFF_SPEED,
        }),
        falling: "Jump_Loop".into(),
        landing: "Jump_Land".into(),
        landing_duration: LANDING_DURATION,
        soft_impact_speed: SOFT_IMPACT_SPEED,
        full_impact_speed: FULL_IMPACT_SPEED,
        landing_lock: None,
    }
}
