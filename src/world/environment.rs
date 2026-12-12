//! The open-air look: sky colour, a low warm sun with shadows and soft ambient light. The
//! camera adds distance fog in the same sky colour.

use bevy::light::{CascadeShadowConfigBuilder, GlobalAmbientLight, light_consts};
use bevy::prelude::*;

/// The sky behind everything, and the colour distant land fades into.
pub const SKY_COLOR: Color = Color::srgb(0.68, 0.76, 0.84);
const SUN_COLOR: Color = Color::srgb(1.0, 0.92, 0.8);
const AMBIENT_BRIGHTNESS: f32 = 500.0;
const SUN_FROM: Vec3 = Vec3::new(-6.0, 7.0, 4.0);

/// Sets the sky and ambient light and spawns the sun.
pub struct EnvironmentPlugin;

impl Plugin for EnvironmentPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(SKY_COLOR))
            .insert_resource(GlobalAmbientLight {
                brightness: AMBIENT_BRIGHTNESS,
                ..default()
            })
            .add_systems(Startup, spawn_sun);
    }
}

/// Spawns the sun with shadow cascades reaching across the near landscape.
fn spawn_sun(mut commands: Commands) {
    commands.spawn((
        Name::new("Sun"),
        DirectionalLight {
            color: SUN_COLOR,
            illuminance: light_consts::lux::AMBIENT_DAYLIGHT,
            shadow_maps_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 3,
            first_cascade_far_bound: 12.0,
            maximum_distance: 120.0,
            ..default()
        }
        .build(),
        Transform::from_translation(SUN_FROM).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}
