//! Riding a capsule at a fixed height over the ground: a shape cast finds the ground, and
//! the vertical velocity closes the gap, following slopes up to a maximum angle. A
//! [`GroundRelease`] lets the body leave the ground (a jump), and touching down again
//! triggers [`Landed`].

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::ControllerStep;

const SURFACE_LIFT: f32 = 0.05;
const SURFACE_INSET: f32 = 0.01;
const MIN_SUPPORT: f32 = 0.5;

/// Rides [`GroundFollow`] bodies over the ground.
pub struct GroundPlugin;

impl Plugin for GroundPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (tick_releases, follow_ground)
                .chain()
                .in_set(ControllerStep::Ground),
        );
    }
}

/// Holds the body `ride_height` above the ground below it.
///
/// # Examples
///
/// ```
/// use bevy::prelude::*;
/// use character_controller::prelude::*;
///
/// fn spawn_walker(mut commands: Commands) {
///     commands.spawn((CharacterMovement::default(), GroundFollow::new(0.9)));
/// }
/// ```
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[require(Grounded, GroundRelease, GravityScale)]
pub struct GroundFollow {
    /// Height of the body's origin above the ground, in metres.
    pub ride_height: f32,
    /// Extra distance below the ride height within which the ground still holds the body.
    pub snap_distance: f32,
    /// Radius of the shape cast that finds the ground.
    pub probe_radius: f32,
    /// Steepest walkable slope, in radians.
    pub max_slope: f32,
    /// How fast height errors are corrected, per second.
    pub response: f32,
    /// Fastest upward correction, in metres per second.
    pub max_rise_speed: f32,
    /// Fastest downward snap, in metres per second.
    pub max_snap_speed: f32,
    /// Layers that count as ground.
    pub ground_layers: LayerMask,
}

impl GroundFollow {
    /// Default settings at `ride_height`.
    pub fn new(ride_height: f32) -> Self {
        Self {
            ride_height,
            ..default()
        }
    }

    /// The vertical speed that closes a height error, clamped to the rise and snap limits.
    pub fn vertical_speed(&self, height_error: f32) -> f32 {
        (height_error * self.response).clamp(-self.max_snap_speed, self.max_rise_speed)
    }

    /// [`Self::vertical_speed`] plus the rise needed to follow a slope of `normal` while moving
    /// `horizontal`.
    pub fn vertical_speed_on_slope(
        &self,
        height_error: f32,
        normal: Vec3,
        horizontal: Vec2,
    ) -> f32 {
        let slope_rise = if normal.y > f32::EPSILON {
            -(normal.x * horizontal.x + normal.z * horizontal.y) / normal.y
        } else {
            0.0
        };
        (self.vertical_speed(height_error) + slope_rise).clamp(
            -self.max_snap_speed.max(-slope_rise),
            self.max_rise_speed.max(slope_rise),
        )
    }

    /// How far the probe sphere travels down.
    fn reach(&self) -> f32 {
        (self.ride_height + self.snap_distance - self.probe_radius).max(0.0)
    }
}

impl Default for GroundFollow {
    fn default() -> Self {
        Self {
            ride_height: 1.0,
            snap_distance: 0.3,
            probe_radius: 0.2,
            max_slope: 45f32.to_radians(),
            response: 20.0,
            max_rise_speed: 3.0,
            max_snap_speed: 8.0,
            ground_layers: LayerMask::ALL,
        }
    }
}

/// What the ground probe found this frame.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct Grounded {
    /// Whether walkable ground is within reach.
    pub on_ground: bool,
    /// Height of the ground below the body.
    pub height: f32,
    /// Normal of the ground below the body.
    pub normal: Vec3,
}

/// Lets the body leave the ground: while it lasts the ground is ignored, and it lasts at
/// least its time and for as long as the body still rises.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct GroundRelease {
    remaining: f32,
    rising: bool,
}

impl GroundRelease {
    /// Ignores the ground for at least `seconds`, and then until the body stops rising.
    pub fn release_for(&mut self, seconds: f32) {
        self.remaining = self.remaining.max(seconds);
        self.rising = true;
    }

    /// Whether the ground is ignored now, for a body moving up at `vertical_speed`.
    pub fn is_active(&self, vertical_speed: f32) -> bool {
        self.remaining > 0.0 || (self.rising && vertical_speed > 0.0)
    }

    /// Counts the release down and ends it once the body falls after its time is up.
    fn tick(&mut self, delta: f32, vertical_speed: f32) {
        self.remaining = (self.remaining - delta).max(0.0);
        if self.remaining <= 0.0 && vertical_speed <= 0.0 {
            self.rising = false;
        }
    }
}

/// Triggered on a [`GroundFollow`] body the frame it touches the ground again.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct Landed {
    /// The body that landed.
    pub entity: Entity,
    /// How fast it was falling, in metres per second (positive down).
    pub fall_speed: f32,
}

type GroundBody = (
    Entity,
    &'static GroundFollow,
    &'static GroundRelease,
    &'static Position,
    &'static mut LinearVelocity,
    &'static mut GravityScale,
    &'static mut Grounded,
    Option<&'static CollisionLayers>,
);

/// The ground under a sphere cast down from `position`, if it is walkable and supports the
/// body.
fn sphere_ground(
    spatial: &SpatialQuery,
    filter: &SpatialQueryFilter,
    settings: &GroundFollow,
    position: Vec3,
) -> Option<(f32, Vec3)> {
    let hit = spatial.cast_shape(
        &Collider::sphere(settings.probe_radius),
        position,
        Quat::IDENTITY,
        Dir3::NEG_Y,
        &ShapeCastConfig::from_max_distance(settings.reach()),
        filter,
    )?;
    if hit.distance <= 0.0 {
        return None;
    }
    let probe_center = position - Vec3::Y * hit.distance;
    let support = (probe_center.y - hit.point1.y) / settings.probe_radius;
    if support < MIN_SUPPORT {
        return None;
    }
    let walkable = settings.max_slope.cos();
    let normal = if hit.normal1.y >= walkable {
        hit.normal1
    } else {
        surface_normal(spatial, filter, position, hit.point1).unwrap_or(hit.normal1)
    };
    (normal.y >= walkable).then_some((hit.point1.y, normal))
}

/// The walkable ground straight below `position`, for edges the sphere slips past.
fn ray_ground(
    spatial: &SpatialQuery,
    filter: &SpatialQueryFilter,
    settings: &GroundFollow,
    position: Vec3,
) -> Option<(f32, Vec3)> {
    let reach = settings.ride_height + settings.snap_distance;
    spatial
        .cast_ray(position, Dir3::NEG_Y, reach, true, filter)
        .filter(|hit| hit.normal.y >= settings.max_slope.cos())
        .map(|hit| (position.y - hit.distance, hit.normal))
}

/// Sets the vertical speed that holds the body at its ride height, or lets it fall; on the
/// frame it walks off an edge it stops any rise from the slope it left.
fn ride(
    settings: &GroundFollow,
    grounded: &Grounded,
    was_on_ground: bool,
    position: Vec3,
    velocity: &mut LinearVelocity,
    gravity: &mut GravityScale,
) {
    if grounded.on_ground {
        gravity.0 = 0.0;
        let error = grounded.height + settings.ride_height - position.y;
        velocity.y = settings.vertical_speed_on_slope(
            error,
            grounded.normal,
            Vec2::new(velocity.x, velocity.z),
        );
    } else {
        gravity.0 = 1.0;
        if was_on_ground {
            velocity.y = velocity.y.min(0.0);
        }
    }
}

/// Counts every ground release down.
fn tick_releases(time: Res<Time>, mut bodies: Query<(&mut GroundRelease, &LinearVelocity)>) {
    for (mut release, velocity) in &mut bodies {
        if *release != GroundRelease::default() {
            release.tick(time.delta_secs(), velocity.y);
        }
    }
}

/// Probes the ground under each body, rides it at its height and triggers [`Landed`] on
/// touchdown.
fn follow_ground(spatial: SpatialQuery, mut bodies: Query<GroundBody>, mut commands: Commands) {
    for (entity, settings, release, position, mut velocity, mut gravity, mut grounded, layers) in
        &mut bodies
    {
        let was_on_ground = grounded.on_ground;
        let mask = layers.map_or(settings.ground_layers, |layers| {
            LayerMask(layers.filters.0 & settings.ground_layers.0)
        });
        let filter = SpatialQueryFilter::from_excluded_entities([entity]).with_mask(mask);
        let ground = if release.is_active(velocity.y) {
            None
        } else {
            sphere_ground(&spatial, &filter, settings, position.0)
                .or_else(|| ray_ground(&spatial, &filter, settings, position.0))
        };
        *grounded = match ground {
            Some((height, normal)) => Grounded {
                on_ground: true,
                height,
                normal,
            },
            None => Grounded {
                on_ground: false,
                height: grounded.height,
                normal: Vec3::Y,
            },
        };
        if grounded.on_ground && !was_on_ground {
            commands.trigger(Landed {
                entity,
                fall_speed: (-velocity.y).max(0.0),
            });
        }
        ride(
            settings,
            &grounded,
            was_on_ground,
            position.0,
            &mut velocity,
            &mut gravity,
        );
    }
}

/// The normal of the surface just beside a contact, to tell a step's top from its edge.
fn surface_normal(
    spatial: &SpatialQuery,
    filter: &SpatialQueryFilter,
    center: Vec3,
    contact: Vec3,
) -> Option<Vec3> {
    let away = (contact - center).xz().normalize_or_zero() * SURFACE_INSET;
    let origin = contact + Vec3::new(away.x, SURFACE_LIFT, away.y);
    spatial
        .cast_ray(origin, Dir3::NEG_Y, SURFACE_LIFT * 2.0, true, filter)
        .filter(|hit| hit.distance > 0.0)
        .map(|hit| hit.normal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_errors_are_corrected_proportionally() {
        let follow = GroundFollow::default();
        assert!((follow.vertical_speed(0.05) - 1.0).abs() < 1e-5);
        assert!((follow.vertical_speed(-0.05) + 1.0).abs() < 1e-5);
        assert_eq!(follow.vertical_speed(0.0), 0.0);
    }

    #[test]
    fn rising_onto_a_step_is_speed_limited() {
        let follow = GroundFollow::default();
        assert_eq!(follow.vertical_speed(0.25), follow.max_rise_speed);
    }

    #[test]
    fn snapping_down_is_speed_limited() {
        let follow = GroundFollow::default();
        assert_eq!(follow.vertical_speed(-1.0), -follow.max_snap_speed);
    }

    #[test]
    fn slopes_add_the_rise_of_the_ground_under_the_movement() {
        let follow = GroundFollow::default();
        let angle = 12f32.to_radians();
        let uphill_normal = Vec3::new(-angle.sin(), angle.cos(), 0.0);
        let rise = follow.vertical_speed_on_slope(0.0, uphill_normal, Vec2::new(6.0, 0.0));
        assert!((rise - 6.0 * angle.tan()).abs() < 1e-4);
        let fall = follow.vertical_speed_on_slope(0.0, uphill_normal, Vec2::new(-6.0, 0.0));
        assert!((fall + 6.0 * angle.tan()).abs() < 1e-4);
        let across = follow.vertical_speed_on_slope(0.0, uphill_normal, Vec2::new(0.0, 6.0));
        assert!(across.abs() < 1e-5);
    }

    #[test]
    fn flat_ground_adds_nothing() {
        let follow = GroundFollow::default();
        assert_eq!(
            follow.vertical_speed_on_slope(0.05, Vec3::Y, Vec2::new(6.0, 0.0)),
            follow.vertical_speed(0.05)
        );
    }

    #[test]
    fn a_release_lasts_its_time_then_until_the_body_falls() {
        let mut release = GroundRelease::default();
        release.release_for(0.1);

        release.tick(0.2, 3.0);
        let still_rising = release.is_active(3.0);
        release.tick(0.016, -0.1);
        let falling = release.is_active(-0.1);

        assert!(still_rising);
        assert!(!falling);
    }

    #[test]
    fn a_release_holds_its_minimum_time_even_without_rising() {
        let mut release = GroundRelease::default();
        release.release_for(0.1);

        release.tick(0.05, -1.0);

        assert!(release.is_active(-1.0));
    }

    #[test]
    fn the_probe_reaches_ride_height_plus_snap() {
        let follow = GroundFollow::new(1.0);
        assert!((follow.reach() + follow.probe_radius - 1.3).abs() < 1e-5);
    }
}
