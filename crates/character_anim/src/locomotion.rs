use std::f32::consts::{FRAC_PI_4, TAU};

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::bands::drive_bands;
use crate::gait::{ActiveGait, blend_gaits};
use crate::posture::{ActivePosture, PostureRig, Restart};
use crate::rig::{AnimationRig, LocomotionRig};
use motion_math::{blend_towards, smoothing, wrap_angle};

const VELOCITY_SMOOTHING: f32 = 12.0;
const FULL_MOVE_SPEED: f32 = 1.0;
const MOVEMENT_BLEND_TIME: f32 = 0.2;
const MIN_HEADING_SPEED: f32 = 0.2;
const MIN_PLAYBACK_RATE: f32 = 0.5;
const MAX_PLAYBACK_RATE: f32 = 2.5;
const MIN_LOCOMOTION_SHARE: f32 = 1e-3;

type MovingRig<'a> = (
    &'a mut AnimationRig,
    &'a Rotation,
    Option<&'a ActivePosture>,
    Option<&'a ActiveGait>,
);

pub(crate) fn update_locomotion(
    time: Res<Time>,
    mut rigs: Query<MovingRig>,
    mut players: Query<&mut AnimationPlayer>,
) {
    let delta = time.delta_secs();
    let velocity_blend = smoothing(VELOCITY_SMOOTHING, delta);
    for (mut rig, rotation, posture, gait) in &mut rigs {
        let local = rotation.0.inverse() * rig.physics_velocity;
        let target = Vec2::new(local.x, -local.z);
        rig.local_velocity = smooth_polar(rig.local_velocity, target, velocity_blend);
        let Ok(mut player) = players.get_mut(rig.player) else {
            continue;
        };
        let speed = rig.local_velocity.length();
        let wanted_movement = (speed / FULL_MOVE_SPEED).clamp(0.0, 1.0);
        rig.movement = blend_towards(rig.movement, wanted_movement, delta / MOVEMENT_BLEND_TIME);
        let share = (1.0 - rig.actions.presence()).max(MIN_LOCOMOTION_SHARE);
        let share = drive_air(&mut player, &rig, share);
        let standing = (1.0 - rig.movement) * share;
        drive_standing(
            &mut player,
            &mut rig,
            posture.and_then(|posture| posture.0),
            standing,
            delta,
        );
        let moving = rig.movement * share;
        drive_moving(
            &mut player,
            &mut rig,
            gait.and_then(|gait| gait.0),
            speed,
            moving,
            delta,
        );
    }
}

fn drive_air(player: &mut AnimationPlayer, rig: &AnimationRig, share: f32) -> f32 {
    let Some(air) = rig.air.as_ref() else {
        return share;
    };
    if let Some(takeoff) = air.takeoff.as_ref()
        && let Some(clip) = player.animation_mut(takeoff.node)
    {
        clip.set_weight(share * air.takeoff_weight());
    }
    if let Some(clip) = player.animation_mut(air.falling) {
        clip.set_weight(share * air.state.fall_weight);
    }
    if let Some(clip) = player.animation_mut(air.landing) {
        clip.set_weight(share * air.state.landing_weight(&air.settings));
    }
    let grounded = share * (1.0 - air.override_weight());
    grounded.max(MIN_LOCOMOTION_SHARE * share)
}

fn drive_standing(
    player: &mut AnimationPlayer,
    rig: &mut AnimationRig,
    active: Option<usize>,
    standing: f32,
    delta: f32,
) {
    let lowered = rig
        .postures
        .iter_mut()
        .enumerate()
        .map(|(index, posture)| {
            let restart = posture.advance(active == Some(index), delta);
            drive_posture(player, posture, restart, standing)
        })
        .sum::<f32>()
        .min(1.0);
    let upright = standing * (1.0 - lowered);
    if let Some(idle) = player.animation_mut(rig.idle) {
        idle.set_weight(upright);
    }
}

fn drive_moving(
    player: &mut AnimationPlayer,
    rig: &mut AnimationRig,
    gait: Option<usize>,
    speed: f32,
    moving: f32,
    delta: f32,
) {
    let (nodes, stride_speeds) = match &rig.locomotion {
        LocomotionRig::Directional {
            nodes,
            stride_speeds,
        } => (*nodes, *stride_speeds),
        LocomotionRig::Bands(bands) => {
            drive_bands(player, bands, speed, moving);
            return;
        }
    };
    let directions = directional_weights(rig.local_velocity);
    let gaited = blend_gaits(&mut rig.gaits, gait, delta);
    let base_rate = playback_rate(speed, &directions, &stride_speeds);
    drive_directional(
        player,
        nodes,
        &directions,
        moving * (1.0 - gaited),
        base_rate,
    );
    for gait in &rig.gaits {
        let rate = playback_rate(speed, &directions, &gait.stride_speeds);
        drive_directional(player, gait.nodes, &directions, moving * gait.blend, rate);
    }
}

fn playback_rate(speed: f32, directions: &[f32; 8], strides: &[f32; 8]) -> f32 {
    let stride: f32 = directions
        .iter()
        .zip(strides)
        .map(|(weight, stride)| weight * stride)
        .sum();
    if stride > 0.0 {
        (speed / stride).clamp(MIN_PLAYBACK_RATE, MAX_PLAYBACK_RATE)
    } else {
        1.0
    }
}

fn drive_directional(
    player: &mut AnimationPlayer,
    nodes: [AnimationNodeIndex; 8],
    directions: &[f32; 8],
    weight: f32,
    rate: f32,
) {
    for (node, share) in nodes.into_iter().zip(directions) {
        if let Some(clip) = player.animation_mut(node) {
            clip.set_weight(share * weight).set_speed(rate);
        }
    }
}

fn drive_posture(
    player: &mut AnimationPlayer,
    posture: &PostureRig,
    restart: Option<Restart>,
    standing: f32,
) -> f32 {
    let restarted = match restart {
        Some(Restart::Enter) => posture.enter.node,
        Some(Restart::Exit) => posture.exit.node,
        None => None,
    };
    if let Some(node) = restarted {
        player.start(node).set_weight(0.0);
    }
    let weights = posture.weights();
    let nodes = [
        (Some(posture.hold), weights.hold),
        (posture.enter.node, weights.enter),
        (posture.exit.node, weights.exit),
    ];
    for (node, weight) in nodes {
        if let Some(clip) = node.and_then(|node| player.animation_mut(node)) {
            clip.set_weight(standing * weight);
        }
    }
    weights.lowered()
}

pub(crate) fn record_physics_velocity(
    time: Res<Time>,
    mut rigs: Query<(&mut AnimationRig, &Position)>,
) {
    let delta = time.delta_secs();
    for (mut rig, position) in &mut rigs {
        rig.physics_velocity = match rig.last_position {
            Some(last) if delta > 0.0 => (position.0 - last) / delta,
            _ => Vec3::ZERO,
        };
        rig.last_position = Some(position.0);
    }
}

fn smooth_polar(current: Vec2, target: Vec2, smoothing: f32) -> Vec2 {
    let speed = current.length() + (target.length() - current.length()) * smoothing;
    let heading = |velocity: Vec2| f32::atan2(velocity.x, velocity.y);
    let direction = match (
        current.length_squared() > MIN_HEADING_SPEED * MIN_HEADING_SPEED,
        target.length_squared() > MIN_HEADING_SPEED * MIN_HEADING_SPEED,
    ) {
        (true, true) => {
            let from = heading(current);
            let turn = wrap_angle(heading(target) - from);
            from + turn * smoothing
        }
        (false, true) => heading(target),
        _ => heading(current),
    };
    Vec2::new(direction.sin(), direction.cos()) * speed
}

fn directional_weights(local_velocity: Vec2) -> [f32; 8] {
    let mut weights = [0.0; 8];
    if local_velocity.length_squared() <= f32::EPSILON {
        weights[0] = 1.0;
        return weights;
    }

    let angle = f32::atan2(local_velocity.x, local_velocity.y).rem_euclid(TAU);
    let sector = angle / FRAC_PI_4;
    let index = (sector.floor() as usize) % 8;
    let blend = sector - sector.floor();
    weights[index] = 1.0 - blend;
    weights[(index + 1) % 8] += blend;
    weights
}

#[cfg(test)]
mod tests {
    use super::*;

    const FORWARD: usize = 0;
    const FORWARD_RIGHT: usize = 1;
    const RIGHT: usize = 2;
    const BACK: usize = 4;
    const BACK_LEFT: usize = 5;
    const LEFT: usize = 6;

    fn assert_weights(local_velocity: Vec2, expected: &[(usize, f32)]) {
        let weights = directional_weights(local_velocity);
        for (index, weight) in weights.iter().enumerate() {
            let wanted = expected
                .iter()
                .find(|(i, _)| *i == index)
                .map_or(0.0, |(_, w)| *w);
            assert!(
                (weight - wanted).abs() < 1e-4,
                "{local_velocity}: weight {index} is {weight}, expected {wanted} ({weights:?})"
            );
        }
    }

    #[test]
    fn playback_follows_the_stride_of_the_blended_directions() {
        let mut forward = [0.0; 8];
        forward[0] = 1.0;
        let strides = [1.0, 2.0, 2.0, 2.0, 2.0, 2.0, 2.0, 2.0];
        assert!((playback_rate(1.5, &forward, &strides) - 1.5).abs() < 1e-5);
        assert_eq!(playback_rate(100.0, &forward, &strides), MAX_PLAYBACK_RATE);
        assert_eq!(playback_rate(1.0, &forward, &[0.0; 8]), 1.0);
    }

    #[test]
    fn cardinal_directions_pick_a_single_clip() {
        assert_weights(Vec2::new(0.0, 1.0), &[(FORWARD, 1.0)]);
        assert_weights(Vec2::new(1.0, 0.0), &[(RIGHT, 1.0)]);
        assert_weights(Vec2::new(0.0, -1.0), &[(BACK, 1.0)]);
        assert_weights(Vec2::new(-1.0, 0.0), &[(LEFT, 1.0)]);
    }

    #[test]
    fn diagonals_pick_the_diagonal_clip() {
        assert_weights(Vec2::new(1.0, 1.0), &[(FORWARD_RIGHT, 1.0)]);
        assert_weights(Vec2::new(-1.0, -1.0), &[(BACK_LEFT, 1.0)]);
    }

    #[test]
    fn in_between_angles_blend_the_two_neighbours() {
        let half_sector = FRAC_PI_4 / 2.0;
        let between = Vec2::new(half_sector.sin(), half_sector.cos());
        assert_weights(between, &[(FORWARD, 0.5), (FORWARD_RIGHT, 0.5)]);
    }

    #[test]
    fn slightly_left_of_forward_stays_on_forward() {
        assert_weights(Vec2::new(-1e-6, 1.0), &[(FORWARD, 1.0)]);
    }

    #[test]
    fn movement_blends_over_time_instead_of_jumping() {
        let step = 1.0 / 60.0 / MOVEMENT_BLEND_TIME;
        let mut movement = 0.0;
        let mut frames = 0;
        while movement < 1.0 {
            movement = blend_towards(movement, 1.0, step);
            frames += 1;
        }
        assert!((12..=13).contains(&frames), "{frames} frames");
        assert_eq!(blend_towards(0.5, 0.52, step), 0.52);
    }

    #[test]
    fn reversing_sweeps_the_direction_instead_of_passing_through_zero() {
        let mut velocity = Vec2::new(0.0, 6.0);
        let mut slowest = f32::MAX;
        let mut sideways = false;
        for _ in 0..60 {
            velocity = smooth_polar(velocity, Vec2::new(0.0, -6.0), 0.18);
            slowest = slowest.min(velocity.length());
            sideways |= velocity.x.abs() > 3.0;
        }
        assert!(slowest > 5.9, "speed dipped to {slowest}");
        assert!(sideways);
        assert!(velocity.distance(Vec2::new(0.0, -6.0)) < 0.01);
    }

    #[test]
    fn starting_from_rest_takes_the_target_direction() {
        let velocity = smooth_polar(Vec2::ZERO, Vec2::new(6.0, 0.0), 0.5);
        assert!(velocity.y.abs() < 1e-5 && (velocity.x - 3.0).abs() < 1e-5);
    }

    #[test]
    fn stopping_keeps_the_last_direction() {
        let velocity = smooth_polar(Vec2::new(-4.0, 0.0), Vec2::ZERO, 0.5);
        assert!(velocity.y.abs() < 1e-5 && (velocity.x + 2.0).abs() < 1e-5);
    }

    #[test]
    fn weights_always_sum_to_one() {
        for step in 0..360 {
            let angle = (step as f32).to_radians();
            let sum: f32 = directional_weights(Vec2::new(angle.sin(), angle.cos()))
                .iter()
                .sum();
            assert!((sum - 1.0).abs() < 1e-4);
        }
    }
}
