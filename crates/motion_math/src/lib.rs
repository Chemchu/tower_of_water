//! Small engine-agnostic helpers for motion: frame-rate independent smoothing, angle
//! wrapping, and the yaw and pitch of a direction (forward is `-Z`, as in Bevy).
//!
//! Use these instead of re-deriving the formulas in each system.

#![warn(missing_docs)]

use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec2, Vec3};

/// The share of a value left after decaying at `rate` per second for `delta` seconds:
/// `exp(-rate * delta)`.
///
/// # Examples
///
/// ```
/// let left = motion_math::decay(10.0, 0.1);
/// assert!((left - (-1.0f32).exp()).abs() < 1e-6);
/// ```
pub fn decay(rate: f32, delta: f32) -> f32 {
    (-rate * delta).exp()
}

/// The share to move toward a target this frame for exponential smoothing at `rate` per second.
///
/// Applying `smoothing(rate, dt)` every frame converges at the same speed at any frame rate.
///
/// # Examples
///
/// ```
/// use motion_math::smoothing;
///
/// let mut value = 0.0;
/// value += (1.0 - value) * smoothing(8.0, 1.0 / 60.0);
/// assert!(value > 0.0 && value < 1.0);
/// ```
pub fn smoothing(rate: f32, delta: f32) -> f32 {
    1.0 - decay(rate, delta)
}

/// Moves `current` toward `target` by at most `max_step`.
///
/// # Examples
///
/// ```
/// assert_eq!(motion_math::blend_towards(0.0, 1.0, 0.25), 0.25);
/// assert_eq!(motion_math::blend_towards(0.9, 1.0, 0.25), 1.0);
/// ```
pub fn blend_towards(current: f32, target: f32, max_step: f32) -> f32 {
    current + (target - current).clamp(-max_step, max_step)
}

/// Wraps an angle in radians into `[-π, π)`.
pub fn wrap_angle(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

/// The yaw (rotation about `+Y`) that turns `-Z` to face `forward`.
pub fn yaw_of_direction(forward: Vec3) -> f32 {
    f32::atan2(-forward.x, -forward.z)
}

/// The yaw of a rotation's forward (`-Z`) direction.
pub fn yaw_of(rotation: Quat) -> f32 {
    yaw_of_direction(rotation * Vec3::NEG_Z)
}

/// The pitch of a direction above the horizontal plane, in radians (positive is up).
pub fn pitch_of(direction: Vec3) -> f32 {
    direction
        .y
        .atan2(Vec2::new(direction.x, direction.z).length())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoothing_does_not_depend_on_the_frame_rate() {
        let once = smoothing(10.0, 0.1);
        let mut remaining = 1.0;
        for _ in 0..10 {
            remaining *= 1.0 - smoothing(10.0, 0.01);
        }
        assert!(((1.0 - remaining) - once).abs() < 1e-5);
        assert_eq!(smoothing(10.0, 0.0), 0.0);
    }

    #[test]
    fn blending_towards_a_value_never_overshoots() {
        assert_eq!(blend_towards(0.0, 1.0, 0.3), 0.3);
        assert_eq!(blend_towards(0.9, 1.0, 0.3), 1.0);
        assert_eq!(blend_towards(1.0, 0.0, 0.3), 0.7);
    }

    #[test]
    fn angles_wrap_into_minus_pi_to_pi() {
        assert!(wrap_angle(3.0 * PI).abs() <= PI + 1e-5);
        assert!((wrap_angle(0.5 + TAU) - 0.5).abs() < 1e-5);
        assert!((wrap_angle(-0.5 - TAU) + 0.5).abs() < 1e-5);
    }

    #[test]
    fn yaw_matches_facing() {
        assert!(yaw_of(Quat::IDENTITY).abs() < 1e-6);
        assert!((yaw_of(Quat::from_rotation_y(0.7)) - 0.7).abs() < 1e-5);
    }

    #[test]
    fn pitch_is_measured_from_the_horizontal() {
        assert!(pitch_of(Vec3::NEG_Z).abs() < 1e-6);
        assert!((pitch_of(Vec3::new(0.0, 1.0, -1.0)) - PI / 4.0).abs() < 1e-5);
        assert!((pitch_of(Vec3::new(1.0, -1.0, 0.0)) + PI / 4.0).abs() < 1e-5);
    }
}
