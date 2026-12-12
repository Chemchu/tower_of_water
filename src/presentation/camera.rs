//! The game camera: an orbit camera behind the player, turned by the controls, kept out of
//! level geometry, closer indoors and swung back behind the player, with the sky colour as
//! distance fog.

use avian3d::prelude::*;
use bevy::prelude::*;
use orbit_camera::prelude::*;

use crate::actors::player::PLAYER_START;
use crate::base::controls::Controls;
use crate::base::physics::GameLayer;
use crate::world::environment::SKY_COLOR;

const FOG_START: f32 = 60.0;
const FOG_END: f32 = 420.0;

/// Spawns the camera and feeds it the controls.
pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_camera)
            .add_systems(PostUpdate, feed_input.before(OrbitCameraSystems));
    }
}

/// Spawns the orbit camera behind the player's start, with shake and fog.
fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Name::new("Camera"),
        OrbitCamera::behind(PLAYER_START, 0.0),
        CameraShake::default(),
        CameraCollision {
            blocking: GameLayer::Default.to_bits().into(),
            ..default()
        },
        Recenter::default(),
        Surroundings::default().blocked_by(GameLayer::Default),
        DistanceFog {
            color: SKY_COLOR,
            falloff: FogFalloff::Linear {
                start: FOG_START,
                end: FOG_END,
            },
            ..default()
        },
    ));
}

/// Copies this frame's look and recentre input from the controls onto the camera.
fn feed_input(controls: Res<Controls>, mut cameras: Query<&mut OrbitInput>) {
    for mut input in &mut cameras {
        *input = OrbitInput {
            mouse: controls.look_mouse,
            stick: controls.look_stick,
            recenter: controls.recenter,
        };
    }
}
