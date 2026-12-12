//! Swinging the camera behind the target: on its own, a gentle drift while the target runs
//! across the view and the player leaves the camera alone; on request, a quick swing behind
//! the target's facing.

use bevy::prelude::*;
use motion_math::{smoothing, wrap_angle, yaw_of, yaw_of_direction};

use crate::OrbitStep;
use crate::rig::{OrbitCamera, OrbitInput, OrbitTarget};

const SETTLED: f32 = 0.02;
const MIN_TRACK_SPEED: f32 = 0.5;

/// Recentres cameras after input turns them.
pub(crate) fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, recenter.in_set(OrbitStep::Recenter));
}

/// How an [`OrbitCamera`] swings behind its target.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Recenter {
    /// Seconds without camera input before the drift starts.
    pub delay: f32,
    /// Turn speed of the drift at full speed and straight across the view, radians per second.
    pub drift_rate: f32,
    /// Target speed at which the drift is strongest, in metres per second.
    pub full_speed: f32,
    /// How fast a requested recentre swings, per second.
    pub swing_rate: f32,
    /// Pitch a requested recentre returns to, in radians.
    pub rest_pitch: f32,
    idle: f32,
    swing: Option<f32>,
}

impl Default for Recenter {
    fn default() -> Self {
        Self {
            delay: 1.5,
            drift_rate: 0.9,
            full_speed: 7.0,
            swing_rate: 10.0,
            rest_pitch: 15f32.to_radians(),
            idle: 0.0,
            swing: None,
        }
    }
}

impl Recenter {
    /// The yaw change of the drift for a target moving at `velocity` (`x`, `z`) seen from a
    /// camera at `yaw`: strongest when it runs straight across the view, nothing when it runs
    /// away from or toward the camera.
    pub fn drift(&self, yaw: f32, velocity: Vec2, delta: f32) -> f32 {
        let speed = velocity.length();
        if speed < MIN_TRACK_SPEED {
            return 0.0;
        }
        let heading = yaw_of_direction(Vec3::new(velocity.x, 0.0, velocity.y));
        let across = wrap_angle(heading - yaw).sin();
        let share = (speed / self.full_speed).min(1.0);
        across * share * self.drift_rate * delta
    }
}

/// The target's facing and ground velocity.
type Tracked<'a> = (&'a Transform, Option<&'a avian3d::prelude::LinearVelocity>);

/// Starts a requested swing, runs it, or drifts behind a moving target once input is idle.
fn recenter(
    time: Res<Time>,
    target: Single<Tracked, (With<OrbitTarget>, Without<OrbitCamera>)>,
    mut cameras: Query<(&mut OrbitCamera, &mut Recenter, &OrbitInput)>,
) {
    let delta = time.delta_secs();
    let (transform, velocity) = *target;
    let facing = yaw_of(transform.rotation);
    let ground_velocity = velocity.map_or(Vec2::ZERO, |velocity| velocity.0.xz());
    for (mut camera, mut recenter, input) in &mut cameras {
        let turning = input.mouse != Vec2::ZERO || input.stick != Vec2::ZERO;
        if input.recenter {
            recenter.swing = Some(facing);
        }
        if turning {
            recenter.idle = 0.0;
            recenter.swing = None;
            continue;
        }
        recenter.idle += delta;
        if let Some(goal) = recenter.swing {
            let share = smoothing(recenter.swing_rate, delta);
            let gap = wrap_angle(goal - camera.yaw);
            camera.yaw = wrap_angle(camera.yaw + gap * share);
            camera.pitch += (recenter.rest_pitch - camera.pitch) * share;
            if gap.abs() < SETTLED {
                recenter.swing = None;
            }
        } else if recenter.idle >= recenter.delay {
            camera.yaw =
                wrap_angle(camera.yaw + recenter.drift(camera.yaw, ground_velocity, delta));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NORTH: Vec2 = Vec2::new(0.0, -1.0);
    const EAST: Vec2 = Vec2::new(1.0, 0.0);

    #[test]
    fn running_away_or_toward_the_camera_does_not_swing_it() {
        let recenter = Recenter::default();

        assert!(recenter.drift(0.0, NORTH * 7.0, 0.1).abs() < 1e-5);
        assert!(recenter.drift(0.0, -NORTH * 7.0, 0.1).abs() < 1e-5);
    }

    #[test]
    fn running_across_swings_the_camera_toward_the_heading() {
        let recenter = Recenter::default();

        let drift = recenter.drift(0.0, EAST * 7.0, 0.1);
        let east_yaw = yaw_of_direction(Vec3::X);

        assert!(
            drift != 0.0 && drift.signum() == east_yaw.signum(),
            "{drift}"
        );
    }

    #[test]
    fn walking_drifts_less_than_sprinting() {
        let recenter = Recenter::default();

        let walking = recenter.drift(0.0, EAST * 1.4, 0.1).abs();
        let sprinting = recenter.drift(0.0, EAST * 7.0, 0.1).abs();

        assert!(walking < sprinting);
    }

    #[test]
    fn standing_still_never_drifts() {
        assert_eq!(Recenter::default().drift(0.0, Vec2::ZERO, 0.1), 0.0);
    }
}
