//! Foot placement: rays under the heel, ankle and ball of each foot find what the sole rests
//! on. A sole across a step edge slides a few centimetres along its length until it fits on one
//! tread; a foot with nothing under it slides in toward the body until it finds support.
//! Two-bone IK puts the foot there and the pelvis lowers so the legs reach.

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy_ik::prelude::*;
use bevy_skeleton::world_transform;

use crate::rig::{AnimationRig, Skeleton};
use motion_math::{blend_towards, smoothing};

const SMOOTHING: f32 = 15.0;
const ALIGN_FADE: f32 = 0.2;
const RAY_MARGIN: f32 = 0.05;
const OFFSET_RATE: f32 = 3.0;
const PELVIS_SMOOTHING: f32 = 10.0;
const TOE_CLEARANCE: f32 = 0.01;
const MAX_TOE_PITCH: f32 = 0.8;
const HEEL_LENGTH: f32 = 0.06;
const BALL_REACH: f32 = 0.12;
const EVEN_TOLERANCE: f32 = 0.03;
const MIN_NORMAL_Y: f32 = 0.2;
const DEPTH_TOLERANCE: f32 = 0.1;
const SLIDE_STEPS: usize = 6;
const FIT_STEP: f32 = 0.02;
const FIT_STEPS: usize = 6;
const MAX_SLIDE: f32 = 0.3;
const SLIDE_RATE: f32 = 1.5;

/// Places feet on uneven ground with two-bone IK and lowers the pelvis to reach.
#[derive(Debug, Clone, PartialEq)]
pub struct FootPlacement {
    /// Pelvis bone name.
    pub pelvis: String,
    /// Foot bone names.
    pub feet: Vec<String>,
    /// Toe bone names, matching the feet; they are pitched to the ground.
    pub toes: Vec<String>,
    /// Height of the ankle above the sole, in metres.
    pub ankle_height: f32,
    /// Highest step a foot reaches up or down, in metres.
    pub max_step: f32,
    /// Layers that count as ground.
    pub ground_layers: LayerMask,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Foot {
    pub bone: Entity,
    pub toe: Option<Entity>,
    pub offset: f32,
    pub normal: Vec3,
    pub shift: Vec3,
}

#[derive(Debug, Clone)]
pub(crate) struct FootRig {
    pub pelvis: Entity,
    pub feet: Vec<Foot>,
    pub ankle_height: f32,
    pub max_step: f32,
    pub ground_layers: LayerMask,
    pub pelvis_offset: f32,
}

impl FootRig {
    pub fn new(
        pelvis: Entity,
        feet: Vec<(Entity, Option<Entity>)>,
        settings: &FootPlacement,
    ) -> Self {
        Self {
            pelvis,
            feet: feet
                .into_iter()
                .map(|(bone, toe)| Foot {
                    bone,
                    toe,
                    offset: 0.0,
                    normal: Vec3::Y,
                    shift: Vec3::ZERO,
                })
                .collect(),
            ankle_height: settings.ankle_height,
            max_step: settings.max_step,
            ground_layers: settings.ground_layers,
            pelvis_offset: 0.0,
        }
    }
}

/// A floor hit under one point of a sole: where, how high relative to the ground, and facing.
#[derive(Debug, Clone, Copy, PartialEq)]
struct SoleHit {
    at: Vec2,
    offset: f32,
    normal: Vec3,
}

/// What a sole rests on: the floor height at the ankle relative to the ground, and its normal.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Support {
    offset: f32,
    normal: Vec3,
}

/// The height at `point` of the plane through `hit`.
fn plane_height(hit: &SoleHit, point: Vec2) -> f32 {
    let normal_y = hit.normal.y.max(MIN_NORMAL_Y);
    let run = point - hit.at;
    hit.offset - (hit.normal.x * run.x + hit.normal.z * run.y) / normal_y
}

/// What a sole with these hits rests on at `ankle` when all of them lie on one plane (flat
/// ground or a slope); `None` when a point missed or an edge runs under the sole.
fn even_support(hits: &[SoleHit], ankle: Vec2) -> Option<Support> {
    if hits.len() < 3 {
        return None;
    }
    let highest = hits.iter().max_by(|a, b| a.offset.total_cmp(&b.offset))?;
    hits.iter()
        .all(|hit| (plane_height(highest, hit.at) - hit.offset).abs() < EVEN_TOLERANCE)
        .then(|| Support {
            offset: plane_height(highest, ankle),
            normal: highest.normal,
        })
}

/// What a sole that fits nowhere rests on: flat on its highest hit, so no part of it sinks.
fn highest_support(hits: &[SoleHit]) -> Option<Support> {
    hits.iter()
        .map(|hit| hit.offset)
        .max_by(f32::total_cmp)
        .map(|offset| Support {
            offset,
            normal: Vec3::Y,
        })
}

/// Slides along the sole to try, nearest first: none, then a step forward and back, and so on.
fn fit_slides(axis: Vec2) -> impl Iterator<Item = Vec2> {
    (0..=FIT_STEPS).flat_map(move |step| {
        let slide = axis * FIT_STEP * step as f32;
        let both = [slide, -slide];
        both.into_iter().take(if step == 0 { 1 } else { 2 })
    })
}

/// The points under a sole: heel, ankle and ball, along `forward`.
fn sole_points(ankle: Vec3, ball: Option<Vec3>, forward: Vec3) -> [Vec2; 3] {
    let ankle = ankle.xz();
    let forward = forward.xz().normalize_or(Vec2::NEG_Y);
    let ball = ball.map_or(ankle + forward * BALL_REACH, |ball| ball.xz());
    [ankle - forward * HEEL_LENGTH, ankle, ball]
}

struct GroundProbe<'a, 'w, 's> {
    spatial: &'a SpatialQuery<'w, 's>,
    filter: SpatialQueryFilter,
    ground: f32,
    start: f32,
    reach: f32,
    max_step: f32,
}

impl GroundProbe<'_, '_, '_> {
    /// The floor under `point`, relative to the ground, and its normal.
    fn offset_at(&self, point: Vec3) -> Option<(f32, Vec3)> {
        let origin = Vec3::new(point.x, self.ground + self.start, point.z);
        self.spatial
            .cast_ray(origin, Dir3::NEG_Y, self.reach, true, &self.filter)
            .filter(|hit| hit.distance > RAY_MARGIN)
            .map(|hit| (self.start - hit.distance, hit.normal))
    }

    /// The floor height under `point`, or the ground's without one.
    fn floor_at(&self, point: Vec3) -> f32 {
        self.offset_at(point)
            .map_or(self.ground, |(offset, _)| self.ground + offset)
    }

    /// The floor hits under each of these points.
    fn sole_hits(&self, points: &[Vec2; 3]) -> Vec<SoleHit> {
        points
            .iter()
            .filter_map(|at| {
                self.offset_at(Vec3::new(at.x, 0.0, at.y))
                    .map(|(offset, normal)| SoleHit {
                        at: *at,
                        offset,
                        normal,
                    })
            })
            .collect()
    }

    /// Whether a support is no deeper than a foot can step down.
    fn reachable(&self, support: &Support) -> bool {
        support.offset >= -self.max_step - DEPTH_TOLERANCE
    }

    /// Where a sole over `points` rests: slid along its length to the nearest place where it
    /// fits on one surface, or else flat on its highest hit; returns the slide and the support.
    fn fit(&self, points: [Vec2; 3]) -> Option<(Vec2, Support)> {
        let axis = (points[2] - points[0]).normalize_or_zero();
        let fitted = fit_slides(axis).find_map(|slide| {
            let moved = points.map(|point| point + slide);
            even_support(&self.sole_hits(&moved), moved[1])
                .filter(|support| self.reachable(support))
                .map(|support| (slide, support))
        });
        fitted.or_else(|| {
            highest_support(&self.sole_hits(&points))
                .filter(|support| self.reachable(support))
                .map(|support| (Vec2::ZERO, support))
        })
    }

    /// The support for a sole over `points`, sliding it toward `center` until it finds some;
    /// returns the whole slide and the support.
    fn supported(&self, points: [Vec2; 3], center: Vec2) -> Option<(Vec2, Support)> {
        let inward = (center - points[1]).clamp_length_max(MAX_SLIDE);
        (0..=SLIDE_STEPS).find_map(|step| {
            let shift = inward * step as f32 / SLIDE_STEPS as f32;
            self.fit(points.map(|point| point + shift))
                .map(|(slide, support)| (shift + slide, support))
        })
    }
}

type Ankle = (Transform, Option<Vec3>);

/// Reads each animated ankle, finds what its sole rests on and eases the foot's offset, tilt
/// and slide toward it; lowers the pelvis target to the lowest foot.
fn measure_feet(
    feet: &mut FootRig,
    probe: &GroundProbe,
    center: Vec3,
    parents: &Query<&ChildOf>,
    transforms: &Query<&mut Transform>,
    delta: f32,
) -> Vec<Ankle> {
    let normal_blend = smoothing(SMOOTHING, delta);
    let pelvis_blend = smoothing(PELVIS_SMOOTHING, delta);
    let mut ankles = Vec::with_capacity(feet.feet.len());
    let mut lowest = 0.0_f32;
    for foot in &mut feet.feet {
        let ankle = world_transform(foot.bone, parents, transforms);
        let toe = foot
            .toe
            .map(|toe| world_transform(toe, parents, transforms).translation);
        let forward = toe.map_or(ankle.rotation * Vec3::Z, |toe| toe - ankle.translation);
        let points = sole_points(ankle.translation, toe, forward);
        let (shift, support) = probe.supported(points, center.xz()).unwrap_or((
            Vec2::ZERO,
            Support {
                offset: 0.0,
                normal: Vec3::Y,
            },
        ));
        foot.offset = blend_towards(foot.offset, support.offset, OFFSET_RATE * delta);
        foot.normal = foot
            .normal
            .lerp(support.normal, normal_blend)
            .normalize_or(Vec3::Y);
        foot.shift = foot
            .shift
            .move_towards(Vec3::new(shift.x, 0.0, shift.y), SLIDE_RATE * delta);
        lowest = lowest.min(foot.offset);
        ankles.push((ankle, toe));
    }
    feet.pelvis_offset += (lowest - feet.pelvis_offset) * pelvis_blend;
    ankles
}

/// Lowers the pelvis by the rig's pelvis offset so the lowest foot can reach.
fn lower_pelvis(feet: &FootRig, parents: &Query<&ChildOf>, transforms: &mut Query<&mut Transform>) {
    let Ok(child_of) = parents.get(feet.pelvis) else {
        return;
    };
    let parent = world_transform(child_of.parent(), parents, transforms);
    let shift = parent.rotation.inverse() * (Vec3::Y * feet.pelvis_offset) / parent.scale;
    if let Ok(mut pelvis) = transforms.get_mut(feet.pelvis) {
        pelvis.translation += shift;
    }
}

/// The ankle target and rotation for one foot: the animated ankle raised or lowered onto its
/// support and slid onto it, tilted to the floor near the ground, toes kept out of the floor.
fn place_foot(
    foot: &Foot,
    (ankle, toe): Ankle,
    probe: &GroundProbe,
    ankle_height: f32,
) -> (Vec3, Quat) {
    let lift = ankle.translation.y - probe.ground - ankle_height;
    let align = 1.0 - (lift / ALIGN_FADE).clamp(0.0, 1.0);
    let tilt = Quat::IDENTITY.slerp(Quat::from_rotation_arc(Vec3::Y, foot.normal), align);
    let target = ankle.translation + Vec3::Y * foot.offset + foot.shift;
    let rotation = tilt * ankle.rotation;
    let Some(toe) = toe else {
        return (target, rotation);
    };
    let toe_offset = rotation * (ankle.rotation.inverse() * (toe - ankle.translation));
    let floor = probe.floor_at(target + toe_offset) + TOE_CLEARANCE;
    (target, lift_toe(target, rotation, toe_offset, floor))
}

/// Places every rig's feet on the ground under them, after animation and before IK.
pub(crate) fn place_feet(
    time: Res<Time>,
    spatial: SpatialQuery,
    mut rigs: Query<(Entity, &mut AnimationRig, Option<&CollisionLayers>)>,
    parents: Query<&ChildOf>,
    mut transforms: Query<&mut Transform>,
    mut chains: Query<&mut IkChain>,
) {
    let delta = time.delta_secs();
    for (entity, mut rig, layers) in &mut rigs {
        let model = rig.model;
        let planted = (1.0 - rig.air.as_ref().map_or(0.0, |air| air.state.fall_weight))
            * (1.0 - rig.full_body_weight());
        let Some(feet) = rig.feet.as_mut() else {
            continue;
        };
        let (forward, center) = transforms
            .get(entity)
            .map_or((Vec3::NEG_Z, Vec3::ZERO), |root| {
                (root.rotation * Vec3::NEG_Z, root.translation)
            });
        let mask = layers.map_or(feet.ground_layers, |layers| {
            LayerMask(layers.filters.0 & feet.ground_layers.0)
        });
        let probe = GroundProbe {
            spatial: &spatial,
            filter: SpatialQueryFilter::from_excluded_entities([entity]).with_mask(mask),
            ground: world_transform(model, &parents, &transforms).translation.y,
            start: feet.max_step + RAY_MARGIN,
            reach: 2.0 * feet.max_step + RAY_MARGIN + DEPTH_TOLERANCE,
            max_step: feet.max_step,
        };
        let ankles = measure_feet(feet, &probe, center, &parents, &transforms, delta);
        lower_pelvis(feet, &parents, &mut transforms);
        let ankle_height = feet.ankle_height;
        for (foot, ankle) in feet.feet.iter().zip(ankles) {
            let (target, rotation) = place_foot(foot, ankle, &probe, ankle_height);
            if let Ok(mut chain) = chains.get_mut(foot.bone) {
                chain.target = target;
                chain.tip_rotation = TipRotation::World(rotation);
                chain.bend_hint = Some(forward);
                chain.weight = planted;
            }
        }
    }
}

/// Pitches the foot up just enough to keep the toe at or above `floor`.
fn lift_toe(ankle: Vec3, rotation: Quat, toe_offset: Vec3, floor: f32) -> Quat {
    let toe = ankle + toe_offset;
    if toe.y >= floor {
        return rotation;
    }
    let length = toe_offset.length();
    let Some(axis) = toe_offset.with_y(0.0).cross(Vec3::Y).try_normalize() else {
        return rotation;
    };
    if length <= f32::EPSILON {
        return rotation;
    }
    let pitch = (toe_offset.y / length).clamp(-1.0, 1.0).asin();
    let wanted = ((floor - ankle.y) / length).clamp(-1.0, 1.0).asin();
    let raise = (wanted - pitch).clamp(0.0, MAX_TOE_PITCH);
    Quat::from_axis_angle(axis, raise) * rotation
}

/// Looks up the pelvis, feet and toes of a foot placement in the skeleton.
pub(crate) fn build_feet(feet: &FootPlacement, skeleton: &Skeleton) -> Result<FootRig, String> {
    let pelvis = skeleton.bone(&feet.pelvis)?;
    let bones = feet
        .feet
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let toe = feet
                .toes
                .get(index)
                .map(|toe| skeleton.bone(toe))
                .transpose()?;
            Ok((skeleton.bone(name)?, toe))
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(FootRig::new(pelvis, bones, feet))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(x: f32, offset: f32, normal: Vec3) -> SoleHit {
        SoleHit {
            at: Vec2::new(x, 0.0),
            offset,
            normal,
        }
    }

    #[test]
    fn a_flat_sole_rests_on_the_floor() {
        let hits = [
            hit(-0.06, 0.0, Vec3::Y),
            hit(0.0, 0.0, Vec3::Y),
            hit(0.12, 0.0, Vec3::Y),
        ];

        let support = even_support(&hits, Vec2::ZERO).unwrap();

        assert!(support.offset.abs() < 1e-5);
        assert_eq!(support.normal, Vec3::Y);
    }

    #[test]
    fn a_sole_on_a_ramp_follows_the_ramp() {
        let normal = Vec3::new(-0.5, 1.0, 0.0).normalize();
        let hits = [
            hit(-0.06, -0.03, normal),
            hit(0.0, 0.0, normal),
            hit(0.12, 0.06, normal),
        ];

        let support = even_support(&hits, Vec2::ZERO).unwrap();

        assert!(support.offset.abs() < 1e-4, "{support:?}");
        assert_eq!(support.normal, normal);
    }

    #[test]
    fn a_sole_across_a_step_does_not_fit() {
        let hits = [
            hit(-0.06, 0.0, Vec3::Y),
            hit(0.0, -0.25, Vec3::Y),
            hit(0.12, -0.25, Vec3::Y),
        ];

        assert_eq!(even_support(&hits, Vec2::ZERO), None);
    }

    #[test]
    fn a_sole_that_fits_nowhere_rests_flat_on_its_highest_point() {
        let hits = [hit(-0.06, 0.0, Vec3::Y), hit(0.0, -0.25, Vec3::Y)];

        let support = highest_support(&hits).unwrap();

        assert!(support.offset.abs() < 1e-5);
        assert_eq!(support.normal, Vec3::Y);
    }

    #[test]
    fn a_sole_with_a_missing_point_does_not_fit() {
        let hits = [hit(0.0, 0.0, Vec3::Y), hit(0.12, 0.0, Vec3::Y)];

        assert_eq!(even_support(&hits, Vec2::ZERO), None);
    }

    #[test]
    fn slides_are_tried_nearest_first_both_ways() {
        let slides: Vec<Vec2> = fit_slides(Vec2::X).take(3).collect();

        assert_eq!(slides[0], Vec2::ZERO);
        assert!((slides[1].x - FIT_STEP).abs() < 1e-6);
        assert!((slides[2].x + FIT_STEP).abs() < 1e-6);
    }

    #[test]
    fn the_heel_trails_and_the_ball_leads_the_ankle() {
        let points = sole_points(Vec3::new(1.0, 0.1, 0.0), None, Vec3::Z);

        assert!(points[0].y < points[1].y && points[2].y > points[1].y);
        assert!((points[1] - Vec2::new(1.0, 0.0)).length() < 1e-6);
    }

    #[test]
    fn a_toe_below_the_floor_is_pitched_up_onto_it() {
        let ankle = Vec3::new(0.0, 0.1, 0.0);
        let toe = Vec3::new(0.15, -0.15, 0.0);
        let rotation = lift_toe(ankle, Quat::IDENTITY, toe, 0.01);
        let lifted = ankle + rotation * toe;
        assert!((lifted.y - 0.01).abs() < 1e-4, "{lifted}");
        assert!((lifted.distance(ankle) - toe.length()).abs() < 1e-5);
    }

    #[test]
    fn a_toe_above_the_floor_is_left_alone() {
        let rotation = Quat::from_rotation_y(0.3);
        let lifted = lift_toe(
            Vec3::new(0.0, 0.1, 0.0),
            rotation,
            Vec3::new(0.15, -0.05, 0.0),
            0.0,
        );
        assert_eq!(lifted, rotation);
    }
}
