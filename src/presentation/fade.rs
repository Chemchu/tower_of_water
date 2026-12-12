//! Fading the player out when the camera comes close, so walls that pull the camera in never
//! leave it staring at the inside of the mannequin. Builds on the orbit camera's distance and
//! the player's materials.

use bevy::prelude::*;
use orbit_camera::prelude::*;

use crate::base::roles::Player;

const FADE_START: f32 = 1.2;
const FADE_END: f32 = 0.6;
const MIN_ALPHA: f32 = 0.15;
const ALPHA_STEP: f32 = 0.02;

/// Fades the player's materials by camera distance.
pub struct FadePlugin;

impl Plugin for FadePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, fade_close_player.after(OrbitCameraSystems));
    }
}

/// The player's opacity with the camera `distance` from the pivot: opaque until the fade
/// starts, down to the minimum at the fade end.
fn player_alpha(distance: f32) -> f32 {
    let share = ((distance - FADE_END) / (FADE_START - FADE_END)).clamp(0.0, 1.0);
    MIN_ALPHA + (1.0 - MIN_ALPHA) * share
}

/// Sets the alpha of every material under the player to match the camera's distance, every
/// frame; blends while faded and goes back to opaque once clear.
fn fade_close_player(
    camera: Single<&OrbitCamera>,
    player: Single<Entity, With<Player>>,
    children: Query<&Children>,
    meshes: Query<&MeshMaterial3d<StandardMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let alpha = player_alpha(camera.distance);
    for descendant in children.iter_descendants(*player) {
        let Ok(material) = meshes.get(descendant) else {
            continue;
        };
        let Some(current) = materials.get(&material.0) else {
            continue;
        };
        if (current.base_color.alpha() - alpha).abs() < ALPHA_STEP && alpha < 1.0 {
            continue;
        }
        if alpha >= 1.0 && matches!(current.alpha_mode, AlphaMode::Opaque) {
            continue;
        }
        let Some(mut material) = materials.get_mut(&material.0) else {
            continue;
        };
        material.base_color.set_alpha(alpha);
        material.alpha_mode = if alpha < 1.0 {
            AlphaMode::Blend
        } else {
            AlphaMode::Opaque
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_distant_camera_sees_the_player_opaque() {
        assert_eq!(player_alpha(5.5), 1.0);
        assert_eq!(player_alpha(FADE_START), 1.0);
    }

    #[test]
    fn a_close_camera_sees_through_the_player() {
        assert_eq!(player_alpha(0.4), MIN_ALPHA);
        let halfway = player_alpha((FADE_START + FADE_END) / 2.0);
        assert!(halfway > MIN_ALPHA && halfway < 1.0);
    }
}
