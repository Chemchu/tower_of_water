//! Turning a character toward the direction it moves.

use avian3d::prelude::*;
use bevy::prelude::*;
use motion_math::{smoothing, yaw_of_direction};

use crate::ControllerStep;
use crate::movement::MovementInput;
use crate::movement::MovementLock;

const MIN_TURN_INPUT: f32 = 0.1;

/// Turns [`FaceMovement`] bodies toward their input.
pub struct FacingPlugin;

impl Plugin for FacingPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, face_movement.in_set(ControllerStep::Move));
    }
}

/// Turns the body toward its movement input, unless its facing is locked.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct FaceMovement {
    /// Turn speed for exponential smoothing, per second.
    pub turn_rate: f32,
}

impl Default for FaceMovement {
    fn default() -> Self {
        Self { turn_rate: 12.0 }
    }
}

/// The rotation facing a horizontal direction (`x`, `z`), or `None` for no direction.
pub fn heading(direction: Vec2) -> Option<Quat> {
    (direction.length_squared() > f32::EPSILON)
        .then(|| Quat::from_rotation_y(yaw_of_direction(Vec3::new(direction.x, 0.0, direction.y))))
}

/// `current` turned toward `target` by frame-rate independent smoothing.
pub fn turn_towards(current: Quat, target: Quat, turn_rate: f32, delta: f32) -> Quat {
    current.slerp(target, smoothing(turn_rate, delta))
}

/// Turns each [`FaceMovement`] body toward its input unless its facing is locked.
fn face_movement(
    time: Res<Time>,
    mut bodies: Query<(
        &FaceMovement,
        &MovementInput,
        &mut Rotation,
        Option<&MovementLock>,
    )>,
) {
    for (facing, input, mut rotation, lock) in &mut bodies {
        if lock.is_some_and(|lock| lock.is_locked() || lock.facing_locked())
            || input.length() < MIN_TURN_INPUT
        {
            continue;
        }
        if let Some(target) = heading(input.0) {
            rotation.0 = turn_towards(rotation.0, target, facing.turn_rate, time.delta_secs());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn forward(rotation: Quat) -> Vec2 {
        (rotation * Vec3::NEG_Z).xz()
    }

    #[test]
    fn heading_faces_the_direction() {
        for direction in [
            Vec2::X,
            Vec2::NEG_X,
            Vec2::Y,
            Vec2::new(1.0, -1.0).normalize(),
        ] {
            let rotation = heading(direction).unwrap();
            assert!(forward(rotation).distance(direction) < 1e-5, "{direction}");
        }
    }

    #[test]
    fn no_direction_gives_no_heading() {
        assert_eq!(heading(Vec2::ZERO), None);
    }

    #[test]
    fn turning_closes_in_without_overshooting() {
        let target = heading(Vec2::X).unwrap();
        let mut rotation = Quat::IDENTITY;
        let gap = |rotation: Quat| forward(rotation).distance(Vec2::X);
        let mut previous = gap(rotation);
        for _ in 0..60 {
            rotation = turn_towards(rotation, target, 12.0, 1.0 / 60.0);
            let remaining = gap(rotation);
            assert!(remaining <= previous + 1e-6);
            previous = remaining;
        }
        assert!(previous < 1e-3);
    }

    #[test]
    fn turning_rate_does_not_depend_on_frame_rate() {
        let target = heading(Vec2::NEG_X).unwrap();
        let one_step = turn_towards(Quat::IDENTITY, target, 12.0, 0.1);
        let mut many_steps = Quat::IDENTITY;
        for _ in 0..10 {
            many_steps = turn_towards(many_steps, target, 12.0, 0.01);
        }
        assert!(forward(one_step).distance(forward(many_steps)) < 1e-3);
    }
}
