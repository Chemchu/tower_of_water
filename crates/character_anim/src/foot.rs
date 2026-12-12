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
                })
                .collect(),
            ankle_height: settings.ankle_height,
            max_step: settings.max_step,
            ground_layers: settings.ground_layers,
            pelvis_offset: 0.0,
        }
    }
}

struct GroundProbe<'a, 'w, 's> {
    spatial: &'a SpatialQuery<'w, 's>,
    filter: SpatialQueryFilter,
    ground: f32,
    start: f32,
    reach: f32,
}

impl GroundProbe<'_, '_, '_> {
    fn offset_at(&self, point: Vec3) -> Option<(f32, Vec3)> {
        let origin = Vec3::new(point.x, self.ground + self.start, point.z);
        self.spatial
            .cast_ray(origin, Dir3::NEG_Y, self.reach, true, &self.filter)
            .filter(|hit| hit.distance > RAY_MARGIN)
            .map(|hit| (self.start - hit.distance, hit.normal))
    }

    fn floor_at(&self, point: Vec3) -> f32 {
        self.offset_at(point)
            .map_or(self.ground, |(offset, _)| self.ground + offset)
    }
}

type Ankle = (Transform, Option<Vec3>);

fn measure_feet(
    feet: &mut FootRig,
    probe: &GroundProbe,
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
        let (offset, normal) = probe.offset_at(ankle.translation).unwrap_or((0.0, Vec3::Y));
        foot.offset = blend_towards(foot.offset, offset, OFFSET_RATE * delta);
        foot.normal = foot.normal.lerp(normal, normal_blend).normalize_or(Vec3::Y);
        lowest = lowest.min(foot.offset);
        ankles.push((ankle, toe));
    }
    feet.pelvis_offset += (lowest - feet.pelvis_offset) * pelvis_blend;
    ankles
}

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

fn place_foot(
    foot: &Foot,
    (ankle, toe): Ankle,
    probe: &GroundProbe,
    ankle_height: f32,
) -> (Vec3, Quat) {
    let lift = ankle.translation.y - probe.ground - ankle_height;
    let align = 1.0 - (lift / ALIGN_FADE).clamp(0.0, 1.0);
    let tilt = Quat::IDENTITY.slerp(Quat::from_rotation_arc(Vec3::Y, foot.normal), align);
    let target = ankle.translation + Vec3::Y * foot.offset;
    let rotation = tilt * ankle.rotation;
    let Some(toe) = toe else {
        return (target, rotation);
    };
    let toe_offset = rotation * (ankle.rotation.inverse() * (toe - ankle.translation));
    let floor = probe.floor_at(target + toe_offset) + TOE_CLEARANCE;
    (target, lift_toe(target, rotation, toe_offset, floor))
}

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
        let forward = transforms
            .get(entity)
            .map_or(Vec3::NEG_Z, |root| root.rotation * Vec3::NEG_Z);
        let mask = layers.map_or(feet.ground_layers, |layers| {
            LayerMask(layers.filters.0 & feet.ground_layers.0)
        });
        let probe = GroundProbe {
            spatial: &spatial,
            filter: SpatialQueryFilter::from_excluded_entities([entity]).with_mask(mask),
            ground: world_transform(model, &parents, &transforms).translation.y,
            start: feet.max_step + RAY_MARGIN,
            reach: 2.0 * feet.max_step + RAY_MARGIN,
        };
        let ankles = measure_feet(feet, &probe, &parents, &transforms, delta);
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
