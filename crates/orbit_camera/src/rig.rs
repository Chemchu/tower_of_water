//! The orbit rig: yaw and pitch turned by input, a pivot that trails the target, and the
//! camera placed behind the pivot at the profile's distance.

use std::f32::consts::FRAC_PI_2;

use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;

use crate::OrbitStep;

const STICK_CURVE: f32 = 2.0;

/// Turns, follows and places every [`OrbitCamera`].
pub(crate) fn plugin(app: &mut App) {
    app.add_systems(
        PostUpdate,
        (
            turn.in_set(OrbitStep::Turn),
            (follow, reach_out).chain().in_set(OrbitStep::Follow),
            place.in_set(OrbitStep::Place),
            fit_fov.in_set(OrbitStep::Place).after(place),
        ),
    );
}

/// The entity the camera orbits.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct OrbitTarget;

/// How far the camera sits and how it frames the target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraProfile {
    /// Distance from the pivot, in metres.
    pub distance: f32,
    /// Height of the pivot above the target's origin, in metres.
    pub pivot_height: f32,
    /// Vertical field of view, in radians.
    pub fov: f32,
}

impl CameraProfile {
    /// The profile `t` of the way from this one to `other`.
    pub fn lerp(&self, other: &Self, t: f32) -> Self {
        Self {
            distance: self.distance.lerp(other.distance, t),
            pivot_height: self.pivot_height.lerp(other.pivot_height, t),
            fov: self.fov.lerp(other.fov, t),
        }
    }
}

impl Default for CameraProfile {
    fn default() -> Self {
        Self {
            distance: 5.5,
            pivot_height: 0.6,
            fov: 55f32.to_radians(),
        }
    }
}

/// How input turns the camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LookSettings {
    /// Radians turned per pixel of mouse motion.
    pub mouse_sensitivity: f32,
    /// Radians per second at full stick deflection, sideways.
    pub stick_yaw_speed: f32,
    /// Radians per second at full stick deflection, up and down.
    pub stick_pitch_speed: f32,
    /// Lowest pitch (looking up from below the pivot), in radians.
    pub min_pitch: f32,
    /// Highest pitch (looking down from above), in radians.
    pub max_pitch: f32,
}

impl Default for LookSettings {
    fn default() -> Self {
        Self {
            mouse_sensitivity: 0.0025,
            stick_yaw_speed: 3.2,
            stick_pitch_speed: 2.0,
            min_pitch: -60f32.to_radians(),
            max_pitch: 70f32.to_radians(),
        }
    }
}

/// This frame's camera input; the game writes it before [`OrbitStep::Turn`].
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct OrbitInput {
    /// Mouse motion in pixels, `+x` right and `+y` down.
    pub mouse: Vec2,
    /// Stick deflection, `+x` right and `+y` up, up to length 1.
    pub stick: Vec2,
    /// Whether a swing behind the target was asked for this frame.
    pub recenter: bool,
}

/// A camera orbiting the [`OrbitTarget`].
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[require(Camera3d, OrbitInput)]
pub struct OrbitCamera {
    /// Turn around the vertical axis, in radians; 0 looks along `-z`.
    pub yaw: f32,
    /// Angle above the pivot looking down, in radians.
    pub pitch: f32,
    /// How input turns it.
    pub look: LookSettings,
    /// The framing in use.
    pub profile: CameraProfile,
    /// How fast the pivot catches up sideways, per second.
    pub horizontal_follow: f32,
    /// How fast the pivot catches up vertically, per second; slower, so jumps barely move it.
    pub vertical_follow: f32,
    /// Where the camera looks from; trails the target.
    pub pivot: Vec3,
    /// How far behind the pivot the camera sits this frame, after walls.
    pub distance: f32,
    /// Extra field of view on top of the profile's, in radians; for speed effects.
    pub fov_widening: f32,
    /// How the pivot leads a moving target.
    pub look_ahead: LookAhead,
    /// How far the pivot leads the target now, horizontally.
    pub lead: Vec3,
}

/// How far ahead of a moving target the pivot sits, so more of the way ahead is in view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LookAhead {
    /// Seconds of the target's horizontal velocity to lead by.
    pub time: f32,
    /// Longest lead, in metres.
    pub max: f32,
    /// How fast the lead follows changes of velocity, per second.
    pub rate: f32,
}

impl Default for LookAhead {
    fn default() -> Self {
        Self {
            time: 0.25,
            max: 1.2,
            rate: 3.0,
        }
    }
}

impl LookAhead {
    /// The lead wanted for a target moving at `velocity`: horizontal only, capped.
    pub fn lead(&self, velocity: Vec3) -> Vec3 {
        let horizontal = Vec3::new(velocity.x, 0.0, velocity.z);
        (horizontal * self.time).clamp_length_max(self.max)
    }
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 15f32.to_radians(),
            look: LookSettings::default(),
            profile: CameraProfile::default(),
            horizontal_follow: 14.0,
            vertical_follow: 5.0,
            pivot: Vec3::ZERO,
            distance: CameraProfile::default().distance,
            fov_widening: 0.0,
            look_ahead: LookAhead::default(),
            lead: Vec3::ZERO,
        }
    }
}

impl OrbitCamera {
    /// A camera already settled behind `target`, looking along `yaw`.
    pub fn behind(target: Vec3, yaw: f32) -> Self {
        let camera = Self { yaw, ..default() };
        Self {
            pivot: target + Vec3::Y * camera.profile.pivot_height,
            ..camera
        }
    }

    /// The camera's rotation.
    pub fn rotation(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.yaw, -self.pitch, 0.0)
    }

    /// The direction from the pivot to the camera.
    pub fn backward(&self) -> Vec3 {
        self.rotation() * Vec3::Z
    }

    /// The camera's transform at `distance` from the pivot.
    pub fn transform_at(&self, distance: f32) -> Transform {
        Transform {
            translation: self.pivot + self.backward() * distance,
            rotation: self.rotation(),
            ..default()
        }
    }

    /// The flat forward direction on the ground, `x` and `z`.
    pub fn ground_forward(&self) -> Vec2 {
        Vec2::new(-self.yaw.sin(), -self.yaw.cos())
    }

    /// Yaw and pitch after one frame of `input` over `delta` seconds.
    pub fn turned(&self, input: OrbitInput, delta: f32) -> (f32, f32) {
        let stick = shaped_stick(input.stick);
        let yaw = self.yaw
            - input.mouse.x * self.look.mouse_sensitivity
            - stick.x * self.look.stick_yaw_speed * delta;
        let pitch = self.pitch + input.mouse.y * self.look.mouse_sensitivity
            - stick.y * self.look.stick_pitch_speed * delta;
        let max = self.look.max_pitch.min(FRAC_PI_2 - 0.01);
        let min = self.look.min_pitch.max(-FRAC_PI_2 + 0.01);
        (yaw, pitch.clamp(min, max))
    }
}

/// A stick deflection with a response curve: fine control near the centre, full speed at the
/// rim.
fn shaped_stick(stick: Vec2) -> Vec2 {
    let length = stick.length().min(1.0);
    if length <= f32::EPSILON {
        return Vec2::ZERO;
    }
    stick / stick.length() * length.powf(STICK_CURVE)
}

/// Applies each camera's input to its yaw and pitch.
fn turn(time: Res<Time<Real>>, mut cameras: Query<(&mut OrbitCamera, &OrbitInput)>) {
    let delta = time.delta_secs();
    for (mut camera, input) in &mut cameras {
        let (yaw, pitch) = camera.turned(*input, delta);
        camera.yaw = yaw;
        camera.pitch = pitch;
    }
}

/// The target's place and velocity.
type FollowedTarget<'a> = (&'a Transform, Option<&'a LinearVelocity>);

/// Moves each pivot toward the target, led ahead of its motion: quickly sideways, slowly up
/// and down.
fn follow(
    time: Res<Time>,
    target: Single<FollowedTarget, (With<OrbitTarget>, Without<OrbitCamera>)>,
    mut cameras: Query<&mut OrbitCamera>,
) {
    let delta = time.delta_secs();
    let (transform, velocity) = *target;
    let velocity = velocity.map_or(Vec3::ZERO, |velocity| velocity.0);
    for mut camera in &mut cameras {
        let lead = camera.look_ahead.lead(velocity);
        let rate = camera.look_ahead.rate;
        camera.lead.smooth_nudge(&lead, rate, delta);
        let wanted = transform.translation + Vec3::Y * camera.profile.pivot_height + camera.lead;
        let mut pivot = camera.pivot;
        pivot
            .x
            .smooth_nudge(&wanted.x, camera.horizontal_follow, delta);
        pivot
            .z
            .smooth_nudge(&wanted.z, camera.horizontal_follow, delta);
        pivot
            .y
            .smooth_nudge(&wanted.y, camera.vertical_follow, delta);
        camera.pivot = pivot;
    }
}

/// Places each camera behind its pivot at its distance.
fn place(mut cameras: Query<(&OrbitCamera, &mut Transform)>) {
    for (camera, mut transform) in &mut cameras {
        *transform = camera.transform_at(camera.distance);
    }
}

/// Resets each camera's distance to its profile's, before walls pull it in.
fn reach_out(mut cameras: Query<&mut OrbitCamera>) {
    for mut camera in &mut cameras {
        camera.distance = camera.profile.distance;
    }
}

/// Keeps each camera's field of view at its profile's plus its widening.
fn fit_fov(mut cameras: Query<(&OrbitCamera, &mut Projection)>) {
    for (camera, mut projection) in &mut cameras {
        let fov = camera.profile.fov + camera.fov_widening;
        if let Projection::Perspective(perspective) = projection.as_ref()
            && (perspective.fov - fov).abs() > f32::EPSILON
            && let Projection::Perspective(perspective) = projection.as_mut()
        {
            perspective.fov = fov;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lead_ignores_vertical_motion() {
        let lead = LookAhead::default().lead(Vec3::new(0.0, 8.0, 0.0));

        assert_eq!(lead, Vec3::ZERO);
    }

    #[test]
    fn a_fast_target_is_led_no_further_than_the_cap() {
        let look_ahead = LookAhead::default();

        let lead = look_ahead.lead(Vec3::new(20.0, 0.0, 0.0));

        assert!((lead.length() - look_ahead.max).abs() < 1e-5);
    }

    fn camera() -> OrbitCamera {
        OrbitCamera::behind(Vec3::ZERO, 0.0)
    }

    #[test]
    fn the_camera_sits_behind_the_pivot_and_looks_at_it() {
        let camera = camera();

        let transform = camera.transform_at(5.0);

        assert!((transform.translation.distance(camera.pivot) - 5.0).abs() < 1e-4);
        let to_pivot = (camera.pivot - transform.translation).normalize();
        assert!(transform.forward().dot(to_pivot) > 0.9999);
    }

    #[test]
    fn ground_forward_matches_where_the_camera_looks() {
        let camera = OrbitCamera {
            yaw: 1.1,
            ..camera()
        };

        let look = (camera.rotation() * Vec3::NEG_Z).xz().normalize();

        assert!(camera.ground_forward().distance(look) < 1e-5);
    }

    #[test]
    fn moving_the_mouse_right_turns_the_view_right() {
        let camera = camera();

        let (yaw, _) = camera.turned(
            OrbitInput {
                mouse: Vec2::new(100.0, 0.0),
                ..default()
            },
            0.016,
        );
        let turned = OrbitCamera { yaw, ..camera };

        assert!(turned.ground_forward().x > 0.0);
    }

    #[test]
    fn moving_the_mouse_down_looks_further_down() {
        let camera = camera();

        let (_, pitch) = camera.turned(
            OrbitInput {
                mouse: Vec2::new(0.0, 50.0),
                ..default()
            },
            0.016,
        );

        assert!(pitch > camera.pitch);
    }

    #[test]
    fn pitch_stays_within_its_limits() {
        let camera = camera();
        let far = |mouse_y: f32| {
            camera
                .turned(
                    OrbitInput {
                        mouse: Vec2::new(0.0, mouse_y),
                        ..default()
                    },
                    0.016,
                )
                .1
        };

        assert_eq!(far(1e6), camera.look.max_pitch);
        assert_eq!(far(-1e6), camera.look.min_pitch);
    }

    #[test]
    fn the_stick_is_gentle_near_the_centre() {
        let half = shaped_stick(Vec2::new(0.5, 0.0));
        let full = shaped_stick(Vec2::new(1.0, 0.0));

        assert!((half.x - 0.25).abs() < 1e-5);
        assert!((full.x - 1.0).abs() < 1e-5);
    }
}
