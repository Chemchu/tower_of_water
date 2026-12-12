//! Camera shake: trauma that decays over real time, shown as a rotation-only wobble applied
//! after the camera is placed, so it never feeds back into the orbit.

use bevy::prelude::*;

const ROLL_SHARE: f32 = 0.6;
const FREQUENCIES: [f32; 3] = [1.0, 1.37, 0.83];
const PHASES: [f32; 3] = [0.0, 2.1, 4.3];

/// Shakes the camera by its trauma, which decays over time; the shake grows with trauma squared.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CameraShake {
    /// Current trauma, from 0 to 1.
    pub trauma: f32,
    /// Trauma lost per second.
    pub decay: f32,
    /// Largest shake angle at full trauma, in radians.
    pub max_angle: f32,
    /// How fast it shakes.
    pub frequency: f32,
    time: f32,
}

impl Default for CameraShake {
    fn default() -> Self {
        Self {
            trauma: 0.0,
            decay: 1.6,
            max_angle: 2.5_f32.to_radians(),
            frequency: 24.0,
            time: 0.0,
        }
    }
}

/// Adds trauma to every shaking camera.
///
/// # Examples
///
/// ```
/// use bevy::prelude::*;
/// use orbit_camera::prelude::*;
///
/// fn shake_on_blast(mut commands: Commands) {
///     commands.trigger(ShakeCamera { trauma: 0.6 });
/// }
/// ```
#[derive(Event, Debug, Clone, Copy, PartialEq)]
pub struct ShakeCamera {
    /// Trauma to add, from 0 to 1; the total is capped at 1.
    pub trauma: f32,
}

/// The shake rotation for `trauma` at `time`: three sines, scaled by trauma squared.
pub(crate) fn wobble(trauma: f32, max_angle: f32, time: f32, frequency: f32) -> Quat {
    let strength = trauma.clamp(0.0, 1.0).powi(2) * max_angle;
    if strength <= 0.0 {
        return Quat::IDENTITY;
    }
    let [pitch, yaw, roll] = [0, 1, 2]
        .map(|axis| (time * frequency * FREQUENCIES[axis] + PHASES[axis]).sin() * strength);
    Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll * ROLL_SHARE)
}

/// Adds a [`ShakeCamera`]'s trauma to every shaking camera, capped at 1.
pub(crate) fn add_trauma(event: On<ShakeCamera>, mut shakes: Query<&mut CameraShake>) {
    for mut shake in &mut shakes {
        shake.trauma = (shake.trauma + event.trauma).clamp(0.0, 1.0);
    }
}

/// Wobbles each camera by its trauma and lets the trauma decay over real time.
pub(crate) fn shake_cameras(
    real: Res<Time<Real>>,
    mut cameras: Query<(&mut CameraShake, &mut Transform)>,
) {
    let delta = real.delta_secs();
    for (mut shake, mut transform) in &mut cameras {
        if shake.trauma <= 0.0 {
            continue;
        }
        shake.time += delta;
        transform.rotation *= wobble(shake.trauma, shake.max_angle, shake.time, shake.frequency);
        shake.trauma = (shake.trauma - shake.decay * delta).max(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_trauma_means_no_shake() {
        assert_eq!(wobble(0.0, 0.1, 3.0, 24.0), Quat::IDENTITY);
    }

    #[test]
    fn the_shake_stays_within_its_angle_and_grows_with_trauma_squared() {
        let max = 0.05;
        let mut strong = 0.0_f32;
        let mut weak = 0.0_f32;
        for step in 0..200 {
            let time = step as f32 * 0.01;
            strong = strong.max(wobble(1.0, max, time, 24.0).angle_between(Quat::IDENTITY));
            weak = weak.max(wobble(0.5, max, time, 24.0).angle_between(Quat::IDENTITY));
        }
        assert!(strong <= max * 2.0 && strong > max * 0.5, "{strong}");
        assert!(weak < strong * 0.4, "{weak} vs {strong}");
    }
}
