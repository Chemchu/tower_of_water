//! Keeping the camera out of walls: a sphere cast from the pivot toward where the camera
//! wants to be; the camera snaps in front of whatever it hits and eases back out once the
//! way is clear.

use avian3d::prelude::*;
use bevy::prelude::*;
use motion_math::smoothing;

use crate::OrbitStep;
use crate::rig::{OrbitCamera, OrbitTarget};

/// Pulls cameras in front of walls before they are placed.
pub(crate) fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, avoid_walls.in_set(OrbitStep::Collide));
}

/// Keeps an [`OrbitCamera`] from passing through colliders.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CameraCollision {
    /// Radius of the sphere swept from the pivot, in metres; keeps the near plane clear.
    pub radius: f32,
    /// Gap kept between the camera and a wall, in metres.
    pub margin: f32,
    /// Closest the camera comes to the pivot, in metres.
    pub min_distance: f32,
    /// How fast the camera moves back out once clear, per second.
    pub ease_out: f32,
    /// Layers that stop the camera.
    pub blocking: LayerMask,
    /// The distance the camera sits at now, after walls.
    pub distance: f32,
}

impl Default for CameraCollision {
    fn default() -> Self {
        Self {
            radius: 0.2,
            margin: 0.05,
            min_distance: 0.4,
            ease_out: 3.0,
            blocking: LayerMask::ALL,
            distance: f32::MAX,
        }
    }
}

impl CameraCollision {
    /// The distance after one frame: in at once to `allowed` when it is closer, otherwise
    /// eased out toward it.
    pub fn next_distance(&self, allowed: f32, delta: f32) -> f32 {
        let allowed = allowed.max(self.min_distance);
        if allowed <= self.distance {
            allowed
        } else {
            self.distance + (allowed - self.distance) * smoothing(self.ease_out, delta)
        }
    }
}

/// Casts from each colliding camera's pivot and moves its distance in front of any wall.
fn avoid_walls(
    time: Res<Time>,
    spatial: SpatialQuery,
    targets: Query<Entity, With<OrbitTarget>>,
    mut cameras: Query<(&mut OrbitCamera, &mut CameraCollision)>,
) {
    let excluded: Vec<Entity> = targets.iter().collect();
    for (mut camera, mut collision) in &mut cameras {
        let wanted = camera.profile.distance;
        let filter = SpatialQueryFilter::from_mask(collision.blocking)
            .with_excluded_entities(excluded.iter().copied());
        let Ok(direction) = Dir3::new(camera.backward()) else {
            continue;
        };
        let allowed = spatial
            .cast_shape(
                &Collider::sphere(collision.radius),
                camera.pivot,
                Quat::IDENTITY,
                direction,
                &ShapeCastConfig::from_max_distance(wanted),
                &filter,
            )
            .map_or(wanted, |hit| hit.distance - collision.margin);
        let distance = collision.next_distance(allowed.min(wanted), time.delta_secs());
        collision.distance = distance;
        camera.distance = distance;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(distance: f32) -> CameraCollision {
        CameraCollision {
            distance,
            ..default()
        }
    }

    #[test]
    fn a_wall_pulls_the_camera_in_at_once() {
        assert_eq!(at(5.0).next_distance(2.0, 0.016), 2.0);
    }

    #[test]
    fn a_clear_view_eases_back_out() {
        let next = at(2.0).next_distance(5.0, 0.016);

        assert!(next > 2.0 && next < 2.5, "{next}");
    }

    #[test]
    fn the_camera_never_comes_closer_than_its_minimum() {
        let collision = at(5.0);

        assert_eq!(collision.next_distance(0.0, 0.016), collision.min_distance);
    }
}
