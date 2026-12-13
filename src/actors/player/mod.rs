//! The player: spawned at the start as the humanoid, moved relative to the camera in the gait
//! the controls pick, with momentum and a jump, and a state machine deciding what it may do.

mod gait;
mod state;
mod steer;

use bevy::prelude::*;
use character_controller::prelude::*;
use orbit_camera::prelude::OrbitTarget;

use crate::base::roles::Player;
use crate::humanoid::character::{MANNEQUIN, STANDING_HEIGHT, character, mannequin_animations};
pub use gait::{Gait, WalkToggle};
pub use state::PlayerState;

/// Where the player stands when the game starts.
pub const PLAYER_START: Vec3 = Vec3::new(0.0, 0.0, 4.0);

/// Spawns the player and steers it from the controls.
pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_player).add_plugins((
            gait::plugin,
            state::plugin,
            steer::plugin,
        ));
    }
}

/// Spawns the player at [`PLAYER_START`], facing away from the camera.
fn spawn_player(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.spawn((
        Name::new("Player"),
        Player,
        OrbitTarget,
        character(
            &asset_server,
            MANNEQUIN,
            mannequin_animations(&asset_server, Gait::BAND_SPEEDS),
        ),
        Gait::default(),
        WalkToggle::default(),
        PlayerState::default(),
        CharacterMovement {
            speed: Gait::default().speed(),
            ..default()
        },
        Momentum::default(),
        Jump::default(),
        Transform::from_translation(PLAYER_START + Vec3::Y * STANDING_HEIGHT),
    ));
}
