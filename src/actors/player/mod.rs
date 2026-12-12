//! The player: spawned at the start as the humanoid, moved relative to the camera.

mod steer;

use bevy::prelude::*;
use character_controller::prelude::*;
use orbit_camera::prelude::OrbitTarget;

use crate::base::roles::Player;
use crate::humanoid::character::{MANNEQUIN, STANDING_HEIGHT, character, mannequin_animations};

/// Where the player stands when the game starts.
pub const PLAYER_START: Vec3 = Vec3::new(0.0, 0.0, 4.0);
const RUN_SPEED: f32 = 4.5;
const TURN_RATE: f32 = 10.0;

/// Spawns the player and steers it from the controls.
pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_player)
            .add_plugins(steer::plugin);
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
            mannequin_animations(&asset_server),
        ),
        CharacterMovement {
            speed: RUN_SPEED,
            ..default()
        },
        FaceMovement {
            turn_rate: TURN_RATE,
        },
        Transform::from_translation(PLAYER_START + Vec3::Y * STANDING_HEIGHT),
    ));
}
