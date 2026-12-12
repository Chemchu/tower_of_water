use bevy::gltf::{Gltf, GltfNode};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use crate::rig::AnimationRig;

/// Plays clips made for another skeleton: only the listed bones take translation from the
/// clip, scaled by the ratio of the two rigs' heights.
#[derive(Debug, Clone, PartialEq)]
pub struct Retarget {
    /// Bones whose translation comes from the clip (the hips).
    pub moving_bones: Vec<String>,
    /// Bone whose height sets the scale between the two rigs.
    pub height_bone: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum BoneTranslation {
    Rest(Vec3),
    FromClip { into_target: Quat, scale: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RetargetBone {
    entity: Entity,
    before: Quat,
    after: Quat,
    translation: BoneTranslation,
    scale: Vec3,
}

impl RetargetBone {
    fn apply(&self, transform: &mut Transform) {
        transform.rotation = (self.before * transform.rotation * self.after).normalize();
        transform.translation = match self.translation {
            BoneTranslation::Rest(rest) => rest,
            BoneTranslation::FromClip { into_target, scale } => {
                into_target * transform.translation * scale
            }
        };
        transform.scale = self.scale;
    }
}

#[derive(Debug, Clone)]
pub(crate) struct RetargetRig {
    bones: Vec<RetargetBone>,
    primed: bool,
}

pub(crate) struct TargetSkeleton<'a> {
    pub root: Entity,
    pub bones: Vec<(Entity, &'a str, Option<Entity>, Transform)>,
}

struct TargetRest<'a> {
    skeleton: &'a TargetSkeleton<'a>,
    local: HashMap<Entity, (Option<Entity>, Transform)>,
}

impl<'a> TargetRest<'a> {
    fn new(skeleton: &'a TargetSkeleton<'a>) -> Self {
        let local = skeleton
            .bones
            .iter()
            .map(|(entity, _, parent, transform)| (*entity, (*parent, *transform)))
            .collect();
        Self { skeleton, local }
    }

    fn name_of(&self, wanted: Entity) -> Option<&'a str> {
        self.skeleton
            .bones
            .iter()
            .find(|(entity, ..)| *entity == wanted)
            .map(|(_, name, ..)| *name)
    }

    fn entity_named(&self, wanted: &str) -> Option<Entity> {
        self.skeleton
            .bones
            .iter()
            .find(|(_, name, ..)| *name == wanted)
            .map(|(entity, ..)| *entity)
    }

    fn world_of(&self, entity: Entity) -> Transform {
        let mut chain = Vec::new();
        let mut current = Some(entity);
        while let Some(bone) = current {
            if bone == self.skeleton.root {
                break;
            }
            let Some((parent, transform)) = self.local.get(&bone) else {
                break;
            };
            chain.push(*transform);
            current = *parent;
        }
        chain
            .iter()
            .rev()
            .fold(Transform::IDENTITY, |world, local| {
                world.mul_transform(*local)
            })
    }
}

struct Mapping<'a> {
    source: SourceSkeleton<'a>,
    target: TargetRest<'a>,
    root_name: &'a str,
}

impl Mapping<'_> {
    fn offset(&self, name: &str, entity: Entity) -> Option<Quat> {
        self.source
            .world(name, self.root_name)
            .map(|source| source.rotation.inverse() * self.target.world_of(entity).rotation)
    }

    fn height_scale(&self, bone: &str) -> Result<f32, String> {
        let entity = self
            .target
            .entity_named(bone)
            .ok_or_else(|| format!("the model has no bone named `{bone}`"))?;
        let target = self.target.world_of(entity);
        Ok(self
            .source
            .world(bone, self.root_name)
            .map(|source| source.translation.y)
            .filter(|height| height.abs() > f32::EPSILON)
            .map_or(1.0, |height| target.translation.y / height))
    }

    fn parent_offset(&self, parent: Option<Entity>) -> Option<Quat> {
        match parent {
            Some(parent) if parent != self.target.skeleton.root => {
                self.offset(self.target.name_of(parent)?, parent)
            }
            _ => Some(Quat::IDENTITY),
        }
    }

    fn retarget_bone(
        &self,
        settings: &Retarget,
        scale: f32,
        (entity, name, parent, rest): &(Entity, &str, Option<Entity>, Transform),
    ) -> Option<RetargetBone> {
        let after = self.offset(name, *entity)?;
        let before = self.parent_offset(*parent)?.inverse();
        let translation = if settings.moving_bones.iter().any(|bone| bone == name) {
            BoneTranslation::FromClip {
                into_target: before,
                scale,
            }
        } else {
            BoneTranslation::Rest(rest.translation)
        };
        Some(RetargetBone {
            entity: *entity,
            before,
            after,
            translation,
            scale: rest.scale,
        })
    }
}

pub(crate) fn build_retarget(
    settings: &Retarget,
    gltf: &Gltf,
    nodes: &Assets<GltfNode>,
    target: &TargetSkeleton,
) -> Result<RetargetRig, String> {
    let rest = TargetRest::new(target);
    let root_name = rest
        .name_of(target.root)
        .ok_or("the animation root has no name")?;
    let mapping = Mapping {
        source: SourceSkeleton::new(gltf, nodes),
        target: rest,
        root_name,
    };
    let scale = mapping.height_scale(&settings.height_bone)?;
    let bones = target
        .bones
        .iter()
        .filter(|(entity, ..)| *entity != target.root)
        .filter_map(|bone| mapping.retarget_bone(settings, scale, bone))
        .collect();
    Ok(RetargetRig {
        bones,
        primed: false,
    })
}

struct SourceSkeleton<'a> {
    nodes: &'a Assets<GltfNode>,
    by_name: HashMap<&'a str, AssetId<GltfNode>>,
    parents: HashMap<AssetId<GltfNode>, AssetId<GltfNode>>,
}

impl<'a> SourceSkeleton<'a> {
    fn new(gltf: &Gltf, nodes: &'a Assets<GltfNode>) -> Self {
        let mut by_name = HashMap::default();
        let mut parents = HashMap::default();
        for handle in &gltf.nodes {
            let Some(node) = nodes.get(handle) else {
                continue;
            };
            by_name.insert(node.name.as_str(), handle.id());
            for child in &node.children {
                parents.insert(child.id(), handle.id());
            }
        }
        Self {
            nodes,
            by_name,
            parents,
        }
    }

    fn world(&self, name: &str, root: &str) -> Option<Transform> {
        let mut chain = Vec::new();
        let mut current = *self.by_name.get(name)?;
        loop {
            let node = self.nodes.get(current)?;
            if node.name == root {
                break;
            }
            chain.push(node.transform);
            match self.parents.get(&current) {
                Some(parent) => current = *parent,
                None => break,
            }
        }
        Some(
            chain
                .iter()
                .rev()
                .fold(Transform::IDENTITY, |world, local| {
                    world.mul_transform(*local)
                }),
        )
    }
}

pub(crate) fn retarget_pose(
    mut rigs: Query<&mut AnimationRig>,
    mut transforms: Query<&mut Transform>,
) {
    for mut rig in &mut rigs {
        let Some(retarget) = rig.retarget.as_mut() else {
            continue;
        };
        if !retarget.primed {
            retarget.primed = true;
            continue;
        }
        for bone in &retarget.bones {
            if let Ok(mut transform) = transforms.get_mut(bone.entity) {
                bone.apply(&mut transform);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_rest_poses_leave_the_clip_untouched() {
        let bone = RetargetBone {
            entity: Entity::PLACEHOLDER,
            before: Quat::IDENTITY,
            after: Quat::IDENTITY,
            translation: BoneTranslation::FromClip {
                into_target: Quat::IDENTITY,
                scale: 1.0,
            },
            scale: Vec3::ONE,
        };
        let mut transform =
            Transform::from_xyz(0.1, 0.9, 0.0).with_rotation(Quat::from_rotation_x(0.4));
        let before = transform;
        bone.apply(&mut transform);
        assert!(transform.rotation.angle_between(before.rotation) < 1e-6);
        assert!(transform.translation.distance(before.translation) < 1e-6);
    }

    #[test]
    fn differing_rest_frames_reproduce_the_same_model_space_pose() {
        let source_parent_rest = Quat::from_rotation_z(0.3);
        let source_bone_rest = Quat::from_rotation_x(0.5);
        let target_parent_rest = Quat::from_rotation_y(1.2);
        let target_bone_rest = Quat::from_rotation_x(-0.8) * Quat::from_rotation_z(1.0);

        let parent_offset = source_parent_rest.inverse() * target_parent_rest;
        let bone_offset = (source_parent_rest * source_bone_rest).inverse()
            * (target_parent_rest * target_bone_rest);

        let animated_parent = Quat::from_rotation_y(0.7) * source_parent_rest;
        let animated_bone = Quat::from_rotation_x(0.2) * source_bone_rest;
        let source_world = animated_parent * animated_bone;

        let bone = RetargetBone {
            entity: Entity::PLACEHOLDER,
            before: parent_offset.inverse(),
            after: bone_offset,
            translation: BoneTranslation::Rest(Vec3::ZERO),
            scale: Vec3::ONE,
        };
        let mut transform = Transform::from_rotation(animated_bone);
        bone.apply(&mut transform);
        let target_parent_world = animated_parent * parent_offset;
        let target_world = target_parent_world * transform.rotation;

        assert!(target_world.angle_between(source_world * bone_offset) < 1e-5);
    }

    #[test]
    fn non_moving_bones_keep_their_rest_offset() {
        let bone = RetargetBone {
            entity: Entity::PLACEHOLDER,
            before: Quat::IDENTITY,
            after: Quat::IDENTITY,
            translation: BoneTranslation::Rest(Vec3::new(0.0, 0.45, 0.0)),
            scale: Vec3::ONE,
        };
        let mut transform = Transform::from_xyz(0.0, 0.5, 0.0);
        bone.apply(&mut transform);
        assert_eq!(transform.translation, Vec3::new(0.0, 0.45, 0.0));
    }

    #[test]
    fn moving_bones_follow_the_clip_scaled_into_the_target_frame() {
        let into_target = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        let bone = RetargetBone {
            entity: Entity::PLACEHOLDER,
            before: into_target,
            after: Quat::IDENTITY,
            translation: BoneTranslation::FromClip {
                into_target,
                scale: 0.5,
            },
            scale: Vec3::ONE,
        };
        let mut transform = Transform::from_xyz(0.0, 0.0, 1.0);
        bone.apply(&mut transform);
        assert!(transform.translation.distance(Vec3::new(0.0, 0.5, 0.0)) < 1e-5);
    }
}
