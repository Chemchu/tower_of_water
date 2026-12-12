//! Fitting the camera to the space around the target: rays from the pivot look for a ceiling
//! and walls, and the camera blends between an outdoor profile (far and narrow) and an indoor
//! one (close and wide). A hold time on each switch keeps doorways from flickering.

use std::f32::consts::TAU;

use avian3d::prelude::*;
use bevy::prelude::*;
use motion_math::smoothing;

use crate::OrbitStep;
use crate::rig::{CameraProfile, OrbitCamera, OrbitTarget};

const WALL_RAYS: usize = 8;

/// Senses each camera's surroundings and blends its profile.
pub(crate) fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, sense.in_set(OrbitStep::Sense));
}

/// Blends an [`OrbitCamera`]'s profile between outdoors and indoors from what is around it.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Surroundings {
    /// The profile in the open.
    pub outdoor: CameraProfile,
    /// The profile under a roof or between close walls.
    pub indoor: CameraProfile,
    /// How far above the pivot a ceiling counts, in metres.
    pub ceiling_reach: f32,
    /// How far around the pivot a wall counts, in metres.
    pub wall_reach: f32,
    /// How many of the eight wall rays must hit to count as enclosed without a ceiling.
    pub enclosing_walls: usize,
    /// Seconds enclosed before the camera moves in.
    pub enter_hold: f32,
    /// Seconds in the open before the camera moves out.
    pub leave_hold: f32,
    /// How fast the profile blends once switched, per second.
    pub blend_rate: f32,
    /// Layers that count as ceiling and walls.
    pub blocking: LayerMask,
    /// How indoor the profile is now, from 0 (outdoor) to 1 (indoor).
    pub enclosure: f32,
    switch: HeldSwitch,
}

impl Default for Surroundings {
    fn default() -> Self {
        Self {
            outdoor: CameraProfile::default(),
            indoor: CameraProfile {
                distance: 2.8,
                pivot_height: 0.5,
                fov: 65f32.to_radians(),
            },
            ceiling_reach: 4.5,
            wall_reach: 6.0,
            enclosing_walls: 6,
            enter_hold: 0.2,
            leave_hold: 0.6,
            blend_rate: 3.0,
            blocking: LayerMask::ALL,
            enclosure: 0.0,
            switch: HeldSwitch::default(),
        }
    }
}

impl Surroundings {
    /// These surroundings, with only `blocking` counting as ceiling and walls.
    pub fn blocked_by(self, blocking: impl Into<LayerMask>) -> Self {
        Self {
            blocking: blocking.into(),
            ..self
        }
    }

    /// Whether a ceiling, or enough of the `walls` rays hitting, encloses the pivot.
    pub fn encloses(&self, ceiling: bool, walls: usize) -> bool {
        ceiling || walls >= self.enclosing_walls
    }

    /// Advances the switch and the blend by one frame and returns the blended profile.
    pub fn advance(&mut self, enclosed: bool, delta: f32) -> CameraProfile {
        let indoors = self
            .switch
            .advance(enclosed, self.enter_hold, self.leave_hold, delta);
        let goal = if indoors { 1.0 } else { 0.0 };
        self.enclosure += (goal - self.enclosure) * smoothing(self.blend_rate, delta);
        self.outdoor.lerp(&self.indoor, self.enclosure)
    }
}

/// A switch that only flips once its input has held the other way for a while.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct HeldSwitch {
    on: bool,
    held: f32,
}

impl HeldSwitch {
    /// Flips on after `wanted` held for `on_hold` seconds, off after `off_hold`.
    fn advance(&mut self, wanted: bool, on_hold: f32, off_hold: f32, delta: f32) -> bool {
        if wanted == self.on {
            self.held = 0.0;
            return self.on;
        }
        self.held += delta;
        let hold = if wanted { on_hold } else { off_hold };
        if self.held >= hold {
            self.on = wanted;
            self.held = 0.0;
        }
        self.on
    }
}

/// The horizontal directions of the wall rays.
fn wall_directions() -> impl Iterator<Item = Dir3> {
    (0..WALL_RAYS).map(|index| {
        let angle = TAU * index as f32 / WALL_RAYS as f32;
        Dir3::new_unchecked(Vec3::new(angle.cos(), 0.0, angle.sin()))
    })
}

/// Casts a ceiling ray and a ring of wall rays from each camera's pivot and blends its profile.
fn sense(
    time: Res<Time>,
    spatial: SpatialQuery,
    targets: Query<Entity, With<OrbitTarget>>,
    mut cameras: Query<(&mut OrbitCamera, &mut Surroundings)>,
) {
    let excluded: Vec<Entity> = targets.iter().collect();
    for (mut camera, mut surroundings) in &mut cameras {
        let filter = SpatialQueryFilter::from_mask(surroundings.blocking)
            .with_excluded_entities(excluded.iter().copied());
        let origin = camera.pivot;
        let hits = |direction: Dir3, reach: f32| {
            spatial
                .cast_ray(origin, direction, reach, true, &filter)
                .is_some()
        };
        let ceiling = hits(Dir3::Y, surroundings.ceiling_reach);
        let walls = wall_directions()
            .filter(|direction| hits(*direction, surroundings.wall_reach))
            .count();
        let enclosed = surroundings.encloses(ceiling, walls);
        camera.profile = surroundings.advance(enclosed, time.delta_secs());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 1.0 / 60.0;

    fn run(surroundings: &mut Surroundings, enclosed: bool, seconds: f32) -> CameraProfile {
        let mut profile = surroundings.outdoor;
        for _ in 0..(seconds / STEP).round() as usize {
            profile = surroundings.advance(enclosed, STEP);
        }
        profile
    }

    #[test]
    fn a_ceiling_alone_encloses() {
        assert!(Surroundings::default().encloses(true, 0));
    }

    #[test]
    fn open_sides_do_not_enclose_without_a_ceiling() {
        let surroundings = Surroundings::default();

        assert!(!surroundings.encloses(false, 4));
        assert!(surroundings.encloses(false, 6));
    }

    #[test]
    fn a_brief_doorway_does_not_switch() {
        let mut surroundings = Surroundings::default();

        let profile = run(&mut surroundings, true, 0.1);

        assert_eq!(surroundings.enclosure, 0.0);
        assert_eq!(profile, surroundings.outdoor);
    }

    #[test]
    fn staying_inside_blends_to_the_indoor_profile() {
        let mut surroundings = Surroundings::default();

        let profile = run(&mut surroundings, true, 3.0);

        assert!((profile.distance - surroundings.indoor.distance).abs() < 0.05);
    }

    #[test]
    fn leaving_waits_longer_than_entering() {
        let mut surroundings = Surroundings::default();
        run(&mut surroundings, true, 3.0);
        let inside = surroundings.enclosure;

        run(&mut surroundings, false, 0.4);

        assert!(surroundings.enclosure >= inside);
    }

    #[test]
    fn the_switch_flips_only_after_holding() {
        let mut switch = HeldSwitch::default();

        assert!(!switch.advance(true, 0.2, 0.6, 0.1));
        assert!(switch.advance(true, 0.2, 0.6, 0.1));
        assert!(switch.advance(false, 0.2, 0.6, 0.5));
        assert!(!switch.advance(false, 0.2, 0.6, 0.1));
    }
}
