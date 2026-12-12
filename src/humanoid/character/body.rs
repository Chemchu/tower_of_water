//! The humanoid's capsule body and model: the bundle the player (and any later character)
//! is built from.

use std::f32::consts::PI;

use avian3d::prelude::*;
use bevy::prelude::*;
use character_anim::prelude::AnimationSet;
use character_controller::prelude::*;

use crate::base::physics::GameLayer;

const BODY_HEIGHT: f32 = 1.8;
/// Step height the ground probe steps up onto; the round capsule bottom rides over edges up
/// to about half its radius higher.
pub const MAX_STEP: f32 = 0.3;
const CAPSULE_RADIUS: f32 = 0.3;
const CAPSULE_LENGTH: f32 = BODY_HEIGHT - MAX_STEP - 2.0 * CAPSULE_RADIUS;
const PROBE_INSET: f32 = 0.02;
const BODY_MASS: f32 = 70.0;
/// Height of the body's origin above the ground while standing.
pub const STANDING_HEIGHT: f32 = MAX_STEP + CAPSULE_RADIUS + CAPSULE_LENGTH / 2.0;

/// The layers a character is on and collides with.
fn character_layers() -> CollisionLayers {
    CollisionLayers::new(
        GameLayer::Character,
        [GameLayer::Default, GameLayer::Character],
    )
}

/// A humanoid: a capsule riding over the ground, with `model` as its glTF and `animations`.
pub fn character(
    asset_server: &AssetServer,
    model: &'static str,
    animations: AnimationSet,
) -> impl Bundle {
    (
        RigidBody::Dynamic,
        Collider::capsule(CAPSULE_RADIUS, CAPSULE_LENGTH),
        Mass(BODY_MASS),
        character_layers(),
        Friction::ZERO.with_combine_rule(CoefficientCombine::Min),
        GroundFollow {
            probe_radius: CAPSULE_RADIUS - PROBE_INSET,
            max_step: MAX_STEP,
            ground_layers: GameLayer::Default.into(),
            ..GroundFollow::new(STANDING_HEIGHT)
        },
        TransformInterpolation,
        Visibility::default(),
        animations,
        children![(
            Name::new("Model"),
            WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(model))),
            Transform::from_xyz(0.0, -STANDING_HEIGHT, 0.0)
                .with_rotation(Quat::from_rotation_y(PI)),
        )],
    )
}
