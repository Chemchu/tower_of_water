//! Steering: the controls' movement, turned from the camera's view onto the ground, and the
//! jump button, both only while the player's state leaves it in control.

use bevy::prelude::*;
use character_controller::prelude::*;
use orbit_camera::prelude::OrbitCamera;

use super::state::{PlayerState, PlayerStateSystems};
use crate::base::controls::Controls;
use crate::base::roles::Player;

/// Writes the player's movement input before the controller runs.
pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (steer, press_jump)
            .after(PlayerStateSystems)
            .before(CharacterControllerSystems),
    );
}

/// `movement` (`+y` away from the camera) on the ground for a camera looking along `forward`.
pub fn camera_relative(movement: Vec2, forward: Vec2) -> Vec2 {
    let right = Vec2::new(-forward.y, forward.x);
    right * movement.x + forward * movement.y
}

/// Turns the controls' movement into the player's ground direction; how far the stick is
/// pushed only picks the gait, so the direction is full length. No direction while the player
/// is not in control.
fn steer(
    controls: Res<Controls>,
    camera: Single<&OrbitCamera>,
    mut players: Query<(&mut MovementInput, &PlayerState), With<Player>>,
) {
    let direction = camera_relative(controls.movement, camera.ground_forward()).normalize_or_zero();
    for (mut input, state) in &mut players {
        input.0 = if state.in_control() {
            direction
        } else {
            Vec2::ZERO
        };
    }
}

/// Asks the player to jump when the jump button is pressed while in control: triggers
/// [`JumpPressed`].
fn press_jump(
    controls: Res<Controls>,
    players: Query<(Entity, &PlayerState), With<Player>>,
    mut commands: Commands,
) {
    if !controls.jump.just_pressed {
        return;
    }
    for (entity, state) in &players {
        if state.in_control() {
            commands.trigger(JumpPressed { entity });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forward_follows_the_camera() {
        let forward = Vec2::new(1.0, 0.0);

        let direction = camera_relative(Vec2::Y, forward);

        assert!(direction.distance(forward) < 1e-6);
    }

    #[test]
    fn right_is_to_the_camera_s_right() {
        let looking_north = Vec2::new(0.0, -1.0);

        let direction = camera_relative(Vec2::X, looking_north);

        assert!(direction.distance(Vec2::X) < 1e-6);
    }
}
