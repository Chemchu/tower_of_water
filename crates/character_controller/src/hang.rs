//! Hanging: a body pulled toward a grip point with gravity off, as when climbing a rope.

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::CharacterControllerSystems;

const HANG_RESPONSE: f32 = 8.0;

/// Pulls [`Hanging`] bodies toward their grip.
pub struct HangPlugin;

impl Plugin for HangPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, hang.in_set(CharacterControllerSystems));
    }
}

/// Pulls the body toward `target` instead of letting it fall.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Hanging {
    /// Where the body is held.
    pub target: Vec3,
    /// Fastest pull toward the target, in metres per second.
    pub max_speed: f32,
}

impl Hanging {
    /// Hangs at `target`, pulled no faster than `max_speed`.
    pub fn at(target: Vec3, max_speed: f32) -> Self {
        Self { target, max_speed }
    }
}

/// The velocity that pulls a body at `position` toward its grip.
pub fn hanging_velocity(position: Vec3, hanging: &Hanging) -> Vec3 {
    ((hanging.target - position) * HANG_RESPONSE).clamp_length_max(hanging.max_speed)
}

fn hang(
    mut bodies: Query<(
        &Hanging,
        &Position,
        &mut LinearVelocity,
        Option<&mut GravityScale>,
    )>,
) {
    for (hanging, position, mut velocity, gravity) in &mut bodies {
        if let Some(mut gravity) = gravity {
            gravity.0 = 0.0;
        }
        velocity.0 = hanging_velocity(position.0, hanging);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hanging_body_heads_for_its_target_no_faster_than_its_limit() {
        let hanging = Hanging::at(Vec3::new(0.0, 3.0, 0.0), 1.0);

        let far = hanging_velocity(Vec3::ZERO, &hanging);
        let close = hanging_velocity(Vec3::new(0.0, 2.95, 0.0), &hanging);
        let there = hanging_velocity(hanging.target, &hanging);

        assert!((far - Vec3::Y).length() < 1e-5);
        assert!((close - Vec3::Y * 0.4).length() < 1e-4);
        assert_eq!(there, Vec3::ZERO);
    }
}
