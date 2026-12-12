//! Feedback on the player's motion: the camera shakes and gamepads rumble on hard landings,
//! and the camera widens its view while sprinting. Builds on the controller's `Landed` event, the player's `Momentum` and the
//! orbit camera.

use std::time::Duration;

use bevy::input::gamepad::{GamepadRumbleIntensity, GamepadRumbleRequest};
use bevy::prelude::*;
use character_controller::prelude::*;
use orbit_camera::prelude::*;

use crate::actors::player::Gait;
use crate::base::roles::Player;

const SOFT_LANDING_SPEED: f32 = 7.0;
const HARD_LANDING_SPEED: f32 = 16.0;
const MAX_LANDING_TRAUMA: f32 = 0.6;
const LANDING_RUMBLE: Duration = Duration::from_millis(180);
const SPRINT_WIDENING: f32 = 0.1;
const WIDENING_RATE: f32 = 4.0;

/// Shakes and widens the camera from the player's motion.
pub struct FeedbackPlugin;

impl Plugin for FeedbackPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(shake_on_landing)
            .add_systems(PostUpdate, widen_while_sprinting.before(OrbitCameraSystems));
    }
}

/// The shake trauma for landing at `fall_speed`: none for ordinary jumps, growing to a cap
/// for long drops.
fn landing_trauma(fall_speed: f32) -> f32 {
    let share = (fall_speed - SOFT_LANDING_SPEED) / (HARD_LANDING_SPEED - SOFT_LANDING_SPEED);
    share.clamp(0.0, 1.0) * MAX_LANDING_TRAUMA
}

/// The field of view to add at ground speed `speed`: none up to a jog, the full widening at a
/// sprint.
fn sprint_widening(speed: f32) -> f32 {
    let jog = Gait::Jog.speed();
    let share = (speed - jog) / (Gait::Sprint.speed() - jog);
    share.clamp(0.0, 1.0) * SPRINT_WIDENING
}

/// Shakes the camera and rumbles every gamepad when the player lands hard; triggered by
/// `Landed`, emits `ShakeCamera` and `GamepadRumbleRequest`.
fn shake_on_landing(
    landed: On<Landed>,
    players: Query<(), With<Player>>,
    gamepads: Query<Entity, With<Gamepad>>,
    mut rumble: MessageWriter<GamepadRumbleRequest>,
    mut commands: Commands,
) {
    if !players.contains(landed.entity) {
        return;
    }
    let trauma = landing_trauma(landed.fall_speed);
    if trauma <= 0.0 {
        return;
    }
    commands.trigger(ShakeCamera { trauma });
    let strength = trauma / MAX_LANDING_TRAUMA;
    rumble.write_batch(gamepads.iter().map(|gamepad| GamepadRumbleRequest::Add {
        duration: LANDING_RUMBLE,
        intensity: GamepadRumbleIntensity {
            strong_motor: strength,
            weak_motor: strength,
        },
        gamepad,
    }));
}

/// Eases the camera's widening toward the player's sprint widening, every frame.
fn widen_while_sprinting(
    time: Res<Time>,
    player: Single<&Momentum, With<Player>>,
    mut cameras: Query<&mut OrbitCamera>,
) {
    let goal = sprint_widening(player.speed);
    for mut camera in &mut cameras {
        camera
            .fov_widening
            .smooth_nudge(&goal, WIDENING_RATE, time.delta_secs());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_jumps_do_not_shake() {
        assert_eq!(landing_trauma(5.7), 0.0);
    }

    #[test]
    fn long_drops_shake_up_to_the_cap() {
        let ledge = landing_trauma(8.0);

        assert!(ledge > 0.0 && ledge < 0.2, "{ledge}");
        assert_eq!(landing_trauma(30.0), MAX_LANDING_TRAUMA);
    }

    #[test]
    fn only_sprinting_widens_the_view() {
        assert_eq!(sprint_widening(Gait::Jog.speed()), 0.0);
        assert!((sprint_widening(Gait::Sprint.speed()) - SPRINT_WIDENING).abs() < 1e-5);
    }
}
